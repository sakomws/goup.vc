//! Shared helpers for background worker services.

use std::{
    any::Any,
    collections::{BTreeMap, VecDeque},
    future::Future,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use tokio::{
    task::{AbortHandle, JoinError, JoinHandle},
    time::{Instant, sleep, timeout},
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::{error, warn};

pub mod claim_loop;

#[cfg(test)]
mod tests;

const MAX_RETAINED_UNEXPECTED_EXITS: usize = 32;
const WORKER_RESTART_BASE_BACKOFF: Duration = Duration::from_secs(1);
const WORKER_RESTART_MAX_RESTARTS: usize = 6;
const WORKER_RESTART_MAX_BACKOFF: Duration = Duration::from_secs(30);
const WORKER_RESTART_STABLE_WINDOW: Duration = Duration::from_mins(5);

/// Directs the shared worker driver after one iteration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerIteration {
    /// Starts the next iteration immediately.
    Continue,
    /// Waits for the specified duration before the next iteration.
    Pause(Duration),
}

/// Runs cancellation-aware worker iterations until graceful shutdown.
///
/// Cancellation waits for an in-flight iteration to finish, prevents another
/// iteration from starting, and interrupts any pause between iterations.
pub async fn run_worker<Iterate, IterateFuture>(
    cancellation_token: &CancellationToken,
    mut iterate: Iterate,
) where
    Iterate: FnMut() -> IterateFuture + Send,
    IterateFuture: Future<Output = WorkerIteration> + Send,
{
    loop {
        // Stop before starting another unit after cancellation
        if cancellation_token.is_cancelled() {
            break;
        }

        // Finish the current unit before honoring graceful shutdown
        let iteration = iterate().await;

        // Avoid starting a pause or another unit after completed work observes shutdown
        if cancellation_token.is_cancelled() {
            break;
        }

        // Apply the iteration's selected cadence without delaying shutdown
        if let WorkerIteration::Pause(duration) = iteration {
            tokio::select! {
                biased;
                () = cancellation_token.cancelled() => break,
                () = sleep(duration) => {}
            }
        }
    }
}

/// Coordinates named background workers, bounded panic restarts, and graceful shutdown.
///
/// Workers are created from factories so a panicked instance can be rebuilt
/// after cancellation-aware exponential backoff. Restart budgets reset after a
/// sustained healthy run; exhausted instances remain stopped and are exposed
/// through [`WorkerRegistry`].
pub struct BackgroundTasks {
    cancellation_token: CancellationToken,
    registry: WorkerRegistry,
    restart_policy: RestartPolicy,
    shutdown_grace_period: Duration,
    task_tracker: TaskTracker,
    workers: Mutex<Vec<WorkerHandle>>,
}

impl BackgroundTasks {
    pub fn new(shutdown_grace_period: Duration) -> Self {
        Self::with_components(shutdown_grace_period, RestartPolicy::default(), None)
    }

    pub fn new_with_observer(
        shutdown_grace_period: Duration,
        observer: Arc<dyn WorkerObserver>,
    ) -> Self {
        Self::with_components(
            shutdown_grace_period,
            RestartPolicy::default(),
            Some(observer),
        )
    }

    #[cfg(test)]
    fn with_restart_policy(shutdown_grace_period: Duration, restart_policy: RestartPolicy) -> Self {
        Self::with_components(shutdown_grace_period, restart_policy, None)
    }

    fn with_components(
        shutdown_grace_period: Duration,
        restart_policy: RestartPolicy,
        observer: Option<Arc<dyn WorkerObserver>>,
    ) -> Self {
        Self {
            cancellation_token: CancellationToken::new(),
            registry: WorkerRegistry::with_observer(observer),
            restart_policy,
            shutdown_grace_period,
            task_tracker: TaskTracker::new(),
            workers: Mutex::new(Vec::new()),
        }
    }

    pub fn cancellation_token(&self) -> CancellationToken {
        self.cancellation_token.clone()
    }

    pub fn registry(&self) -> WorkerRegistry {
        self.registry.clone()
    }

    pub async fn shutdown(self) {
        self.task_tracker.close();
        self.cancellation_token.cancel();
        if timeout(self.shutdown_grace_period, self.task_tracker.wait())
            .await
            .is_ok()
        {
            return;
        }
        let workers =
            std::mem::take(&mut *self.workers.lock().unwrap_or_else(PoisonError::into_inner));
        let stalled_workers = workers.iter().filter(|worker| !worker.monitor.is_finished()).count();
        warn!(
            stalled_workers,
            grace_period_secs = self.shutdown_grace_period.as_secs(),
            "background workers did not stop within the grace period; aborting them"
        );
        for worker in &workers {
            if let Some(task) = worker
                .active_task
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
            {
                task.abort();
            }
        }
        self.task_tracker.wait().await;
    }

    /// Spawns and supervises a named worker produced by `make_task`.
    pub fn spawn<MakeTask, Task>(&self, name: &'static str, mut make_task: MakeTask)
    where
        MakeTask: FnMut() -> Task + Send + 'static,
        Task: Future<Output = ()> + Send + 'static,
    {
        self.registry.register(name);
        let (initial_task, initial_started) = spawn_worker_task(&mut make_task);
        let active_task = Arc::new(Mutex::new(Some(initial_task.abort_handle())));
        let monitor = self.task_tracker.spawn(supervise_worker(
            name,
            initial_task,
            initial_started,
            make_task,
            active_task.clone(),
            self.cancellation_token.clone(),
            self.registry.clone(),
            self.restart_policy,
        ));
        self.workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(WorkerHandle {
                active_task,
                monitor,
            });
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RestartPolicy {
    base_backoff: Duration,
    max_backoff: Duration,
    max_restarts: usize,
    stable_window: Duration,
}

impl RestartPolicy {
    fn backoff_for_attempt(&self, attempt: usize) -> Duration {
        let shift = u32::try_from(attempt).unwrap_or(u32::MAX);
        let factor = 1u32.checked_shl(shift).unwrap_or(u32::MAX);
        self.base_backoff.saturating_mul(factor).min(self.max_backoff)
    }
}

impl Default for RestartPolicy {
    fn default() -> Self {
        Self {
            base_backoff: WORKER_RESTART_BASE_BACKOFF,
            max_backoff: WORKER_RESTART_MAX_BACKOFF,
            max_restarts: WORKER_RESTART_MAX_RESTARTS,
            stable_window: WORKER_RESTART_STABLE_WINDOW,
        }
    }
}

#[derive(Clone, Default)]
pub struct WorkerRegistry {
    workers: Arc<Mutex<BTreeMap<&'static str, WorkerState>>>,
    observer: Option<Arc<dyn WorkerObserver>>,
}

impl WorkerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_observer(observer: Option<Arc<dyn WorkerObserver>>) -> Self {
        Self {
            workers: Arc::default(),
            observer,
        }
    }

    pub fn snapshot(&self) -> BTreeMap<&'static str, WorkerStatus> {
        self.workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(name, state)| {
                (
                    *name,
                    WorkerStatus {
                        exhausted: state.exhausted,
                        running: state.running,
                        unexpected_exits: state.unexpected_exits.iter().cloned().collect(),
                        unexpected_exits_total: state.unexpected_exits_total,
                    },
                )
            })
            .collect()
    }

    fn record_exhausted(&self, name: &'static str) {
        let status = {
            let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
            let state = workers.entry(name).or_default();
            state.exhausted += 1;
            state.status()
        };
        self.record_status(name, &status);
    }

    fn register(&self, name: &'static str) {
        let status = {
            let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
            let state = workers.entry(name).or_default();
            state.running += 1;
            state.status()
        };
        self.record_status(name, &status);
    }

    fn record_exit(&self, name: &'static str, exit: WorkerExit) {
        match &exit {
            WorkerExit::Panicked(message) => {
                error!(worker = name, panic = %message, "background worker panicked");
            }
            WorkerExit::ReturnedEarly => warn!(worker = name, "background worker stopped early"),
            WorkerExit::Stopped => {}
        }
        let status = {
            let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
            let state = workers.entry(name).or_default();
            state.running = state.running.saturating_sub(1);
            if exit != WorkerExit::Stopped {
                state.unexpected_exits_total += 1;
                if state.unexpected_exits.len() >= MAX_RETAINED_UNEXPECTED_EXITS {
                    state.unexpected_exits.pop_front();
                }
                state.unexpected_exits.push_back(exit.clone());
            }
            state.status()
        };
        if let Some(observer) = &self.observer {
            observer.record_exit(name, &exit);
        }
        self.record_status(name, &status);
    }

    fn record_restart(&self, name: &'static str) {
        let status = {
            let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
            let state = workers.entry(name).or_default();
            state.running += 1;
            state.status()
        };
        self.record_status(name, &status);
    }

    fn record_status(&self, name: &'static str, status: &WorkerStatus) {
        if let Some(observer) = &self.observer {
            observer.record_status(name, status);
        }
    }
}

/// Receives worker lifecycle transitions without coupling services to a metrics backend.
pub trait WorkerObserver: Send + Sync {
    fn record_exit(&self, name: &'static str, exit: &WorkerExit);
    fn record_status(&self, name: &'static str, status: &WorkerStatus);
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkerExit {
    Panicked(String),
    ReturnedEarly,
    Stopped,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkerStatus {
    pub exhausted: usize,
    pub running: usize,
    pub unexpected_exits: Vec<WorkerExit>,
    pub unexpected_exits_total: usize,
}

#[derive(Debug, Default)]
struct WorkerState {
    exhausted: usize,
    running: usize,
    unexpected_exits: VecDeque<WorkerExit>,
    unexpected_exits_total: usize,
}

impl WorkerState {
    fn status(&self) -> WorkerStatus {
        WorkerStatus {
            exhausted: self.exhausted,
            running: self.running,
            unexpected_exits: self.unexpected_exits.iter().cloned().collect(),
            unexpected_exits_total: self.unexpected_exits_total,
        }
    }
}

struct WorkerHandle {
    active_task: Arc<Mutex<Option<AbortHandle>>>,
    monitor: JoinHandle<()>,
}

async fn await_worker_exit(
    task: JoinHandle<()>,
    cancellation_token: &CancellationToken,
) -> WorkerExit {
    match task.await {
        Ok(()) if cancellation_token.is_cancelled() => WorkerExit::Stopped,
        Ok(()) => WorkerExit::ReturnedEarly,
        Err(err) if err.is_panic() => WorkerExit::Panicked(panic_message(err)),
        Err(_) => WorkerExit::Stopped,
    }
}

fn panic_message(err: JoinError) -> String {
    let payload: Box<dyn Any + Send> = err.into_panic();
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic payload".to_string()
    }
}

fn spawn_worker_task<MakeTask, Task>(make_task: &mut MakeTask) -> (JoinHandle<()>, bool)
where
    MakeTask: FnMut() -> Task + Send + 'static,
    Task: Future<Output = ()> + Send + 'static,
{
    match catch_unwind(AssertUnwindSafe(make_task)) {
        Ok(future) => (tokio::spawn(future), true),
        Err(payload) => (
            tokio::spawn(async move {
                std::panic::resume_unwind(payload);
            }),
            false,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
async fn supervise_worker<MakeTask, Task>(
    name: &'static str,
    initial_task: JoinHandle<()>,
    initial_started: bool,
    mut make_task: MakeTask,
    active_task: Arc<Mutex<Option<AbortHandle>>>,
    cancellation_token: CancellationToken,
    registry: WorkerRegistry,
    restart_policy: RestartPolicy,
) where
    MakeTask: FnMut() -> Task + Send + 'static,
    Task: Future<Output = ()> + Send + 'static,
{
    let mut consecutive_restarts = 0usize;
    let mut started_at = Instant::now();
    let mut task = initial_task;
    let mut task_started = initial_started;

    loop {
        let exit = await_worker_exit(task, &cancellation_token).await;
        let runtime = started_at.elapsed();
        *active_task.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let panicked = matches!(exit, WorkerExit::Panicked(_));
        registry.record_exit(name, exit);

        if !panicked || cancellation_token.is_cancelled() {
            break;
        }
        if task_started && runtime >= restart_policy.stable_window {
            consecutive_restarts = 0;
        }
        if consecutive_restarts >= restart_policy.max_restarts {
            registry.record_exhausted(name);
            error!(
                worker = name,
                restarts = consecutive_restarts,
                "background worker exhausted restart budget; leaving it stopped"
            );
            break;
        }

        let backoff = restart_policy.backoff_for_attempt(consecutive_restarts);
        consecutive_restarts += 1;
        warn!(
            worker = name,
            restart_attempt = consecutive_restarts,
            max_restarts = restart_policy.max_restarts,
            backoff_secs = backoff.as_secs(),
            "restarting panicked background worker after backoff"
        );
        tokio::select! {
            biased;
            () = cancellation_token.cancelled() => break,
            () = sleep(backoff) => {}
        }

        let (next_task, next_started) = match catch_unwind(AssertUnwindSafe(&mut make_task)) {
            Ok(next_future) => {
                let mut active_guard = active_task.lock().unwrap_or_else(PoisonError::into_inner);
                if cancellation_token.is_cancelled() {
                    break;
                }
                let next_task = tokio::spawn(next_future);
                *active_guard = Some(next_task.abort_handle());
                (next_task, true)
            }
            Err(payload) => {
                let next_task = tokio::spawn(async move {
                    std::panic::resume_unwind(payload);
                });
                (next_task, false)
            }
        };
        registry.record_restart(name);
        started_at = Instant::now();
        task = next_task;
        task_started = next_started;
    }
}
