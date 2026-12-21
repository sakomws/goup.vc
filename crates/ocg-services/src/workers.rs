//! Shared helpers for background worker services.

use std::{
    any::Any,
    collections::BTreeMap,
    future::Future,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use tokio::{
    task::{AbortHandle, JoinError, JoinHandle},
    time::{sleep, timeout},
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::{error, warn};

pub mod claim_loop;

#[cfg(test)]
mod tests;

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

/// Coordinates named background workers and bounded graceful shutdown.
pub struct BackgroundTasks {
    cancellation_token: CancellationToken,
    registry: WorkerRegistry,
    shutdown_grace_period: Duration,
    task_tracker: TaskTracker,
    workers: Mutex<Vec<WorkerHandle>>,
}

impl BackgroundTasks {
    pub fn new(shutdown_grace_period: Duration) -> Self {
        Self {
            cancellation_token: CancellationToken::new(),
            registry: WorkerRegistry::new(),
            shutdown_grace_period,
            task_tracker: TaskTracker::new(),
            workers: Mutex::new(Vec::new()),
        }
    }

    pub fn cancellation_token(&self) -> CancellationToken {
        self.cancellation_token.clone()
    }

    pub fn cancellation_token_ref(&self) -> &CancellationToken {
        &self.cancellation_token
    }

    pub fn task_tracker(&self) -> &TaskTracker {
        &self.task_tracker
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
            worker.task.abort();
        }
        self.task_tracker.wait().await;
    }

    pub fn spawn<Task>(&self, name: &'static str, task: Task)
    where
        Task: Future<Output = ()> + Send + 'static,
    {
        self.registry.register(name);
        let cancellation_token = self.cancellation_token.clone();
        let registry = self.registry.clone();
        let task = tokio::spawn(task);
        let abort_handle = task.abort_handle();
        let monitor = self.task_tracker.spawn(async move {
            let exit = match task.await {
                Ok(()) if cancellation_token.is_cancelled() => WorkerExit::Stopped,
                Ok(()) => WorkerExit::ReturnedEarly,
                Err(err) if err.is_panic() => WorkerExit::Panicked(panic_message(err)),
                Err(_) => WorkerExit::Stopped,
            };
            registry.record_exit(name, exit);
        });
        self.workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(WorkerHandle {
                monitor,
                task: abort_handle,
            });
    }
}

#[derive(Clone, Default)]
pub struct WorkerRegistry {
    workers: Arc<Mutex<BTreeMap<&'static str, WorkerState>>>,
}

impl WorkerRegistry {
    pub fn new() -> Self {
        Self::default()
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
                        running: state.running,
                        unexpected_exits: state.unexpected_exits.clone(),
                    },
                )
            })
            .collect()
    }

    fn register(&self, name: &'static str) {
        self.workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(name)
            .or_default()
            .running += 1;
    }

    fn record_exit(&self, name: &'static str, exit: WorkerExit) {
        match &exit {
            WorkerExit::Panicked(message) => {
                error!(worker = name, panic = %message, "background worker panicked");
            }
            WorkerExit::ReturnedEarly => warn!(worker = name, "background worker stopped early"),
            WorkerExit::Stopped => {}
        }
        let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
        let state = workers.entry(name).or_default();
        state.running = state.running.saturating_sub(1);
        if exit != WorkerExit::Stopped {
            state.unexpected_exits.push(exit);
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkerExit {
    Panicked(String),
    ReturnedEarly,
    Stopped,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkerStatus {
    pub running: usize,
    pub unexpected_exits: Vec<WorkerExit>,
}

#[derive(Debug, Default)]
struct WorkerState {
    running: usize,
    unexpected_exits: Vec<WorkerExit>,
}

struct WorkerHandle {
    monitor: JoinHandle<()>,
    task: AbortHandle,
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
