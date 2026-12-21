//! This module contains types and functionality used to track activities.
//!
//! It provides an asynchronous, batched mechanism for aggregating and
//! persisting tracked activities to the database.

use std::{collections::HashMap, sync::Arc, sync::LazyLock, time::Duration};

use anyhow::Result;
use async_trait::async_trait;
#[cfg(any(test, feature = "test-utils"))]
use mockall::automock;
use time::{
    OffsetDateTime,
    format_description::{self, FormatItem},
};
use tokio::{
    sync::{Mutex, mpsc},
    time::{Instant, MissedTickBehavior},
};
use tokio_util::sync::CancellationToken;
use tracing::error;
use uuid::Uuid;

use crate::workers::BackgroundTasks;
use ocg_core::types::utm::UtmParams;
use ocg_db::activity_tracker::DynDBActivityTracker;

/// Format used to represent the date in the tracker.
static DATE_FORMAT: LazyLock<Vec<FormatItem<'static>>> = LazyLock::new(|| {
    format_description::parse_borrowed::<1>("[year]-[month]-[day]").expect("format to be valid")
});

/// How often activities will be written to the database.
#[cfg(not(test))]
const FLUSH_FREQUENCY: Duration = Duration::from_mins(5);
#[cfg(test)]
const FLUSH_FREQUENCY: Duration = Duration::from_millis(100);

/// Entity identifier tracked by the activity tracker.
type EntityId = Uuid;

/// Date string in `YYYY-MM-DD` format.
type Day = String;

/// Aggregated count for a day.
type Total = u32;

/// Trackable activities currently supported by the tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum Activity {
    /// A single alliance view.
    AllianceView { alliance_id: Uuid },
    /// A single event view.
    EventView { event_id: Uuid },
    /// A single event view with accepted UTM attribution.
    EventViewUtm { event_id: Uuid, utm: UtmParams },
    /// A single group view.
    GroupView { group_id: Uuid },
}

/// Shared activity tracker handle.
pub type DynActivityTracker = Arc<dyn ActivityTracker + Send + Sync>;

/// Interface for queuing analytics activities.
#[async_trait]
#[cfg_attr(any(test, feature = "test-utils"), automock)]
pub trait ActivityTracker {
    /// Enqueues an activity for later persistence.
    async fn track(&self, activity: Activity) -> Result<()>;
}

/// Database-backed activity tracker.
pub struct ActivityTrackerDB {
    /// Channel used to queue tracked activities.
    activities_tx: mpsc::Sender<Activity>,
}

impl ActivityTrackerDB {
    /// Create a new `ActivityTrackerDB` instance.
    pub fn new(db: DynDBActivityTracker, background_tasks: &BackgroundTasks) -> Self {
        // Setup channels.
        let (activities_tx, activities_rx) = mpsc::channel(100);
        let (batches_tx, batches_rx) = mpsc::channel(5);

        // Setup and run the worker to aggregate tracked activities
        let aggregator = Arc::new(Aggregator {
            activities_rx: Mutex::new(activities_rx),
            batches_tx,
            cancellation_token: background_tasks.cancellation_token(),
        });
        background_tasks.spawn("activity-aggregator", move || {
            let aggregator = aggregator.clone();
            async move { aggregator.run().await }
        });

        // Setup and run the worker to flush activity batches
        let flusher = Arc::new(Flusher {
            batches_rx: Mutex::new(batches_rx),
            db,
        });
        background_tasks.spawn("activity-flusher", move || {
            let flusher = flusher.clone();
            async move { flusher.run().await }
        });

        Self { activities_tx }
    }
}

#[async_trait]
impl ActivityTracker for ActivityTrackerDB {
    async fn track(&self, activity: Activity) -> Result<()> {
        self.activities_tx.send(activity).await.map_err(Into::into)
    }
}

/// Worker responsible for aggregating queued activities into batches.
struct Aggregator {
    activities_rx: Mutex<mpsc::Receiver<Activity>>,
    /// Channel used to hand aggregated batches to the flusher.
    batches_tx: mpsc::Sender<Batches>,
    /// Token used to signal worker shutdown.
    cancellation_token: CancellationToken,
}

impl Aggregator {
    /// Main worker loop: aggregates tracked activities until cancelled.
    async fn run(&self) {
        let mut activities_rx = self.activities_rx.lock().await;
        let first_flush = Instant::now() + FLUSH_FREQUENCY;
        let mut flush_interval = tokio::time::interval_at(first_flush, FLUSH_FREQUENCY);
        flush_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

        let mut batches = Batches::new();
        loop {
            tokio::select! {
                biased;

                // Send the current batch to the flusher on every interval tick
                _ = flush_interval.tick() => {
                    if !batches.is_empty() && self.batches_tx.send(batches.clone()).await.is_ok() {
                        batches.clear();
                    }
                }

                // Aggregate the next queued activity under the current day
                Some(activity) = activities_rx.recv() => {
                    batches.aggregate_activity(activity);
                }

                // Flush any pending activity before stopping the worker
                () = self.cancellation_token.cancelled() => {
                    batches.drain_queued_activities(&mut activities_rx);

                    if !batches.is_empty() {
                        _ = self.batches_tx.send(batches).await;
                    }
                    break;
                }
            }
        }
    }
}

/// Worker responsible for flushing batches into the database.
struct Flusher {
    batches_rx: Mutex<mpsc::Receiver<Batches>>,
    /// Database handle used for activity tracker writes.
    db: DynDBActivityTracker,
}

impl Flusher {
    /// Main worker loop: flushes aggregated batches until the channel closes.
    async fn run(&self) {
        let mut batches_rx = self.batches_rx.lock().await;
        while let Some(batches) = batches_rx.recv().await {
            // Process alliance views
            if !batches.alliance_views.is_empty() {
                let data = prepare_batch_data(&batches.alliance_views);
                if let Err(err) = self.db.update_alliance_views(data).await {
                    error!(?err, "error writing alliance views to database");
                }
            }

            // Process event views
            if !batches.event_views.is_empty() {
                let data = prepare_batch_data(&batches.event_views);
                if let Err(err) = self.db.update_event_views(data).await {
                    error!(?err, "error writing event views to database");
                }
            }

            // Process event views attributed to UTM parameters
            if !batches.event_views_utm.is_empty() {
                let data = prepare_utm_batch_data(&batches.event_views_utm);
                if let Err(err) = self.db.update_event_views_utm(data).await {
                    error!(?err, "error writing event UTM views to database");
                }
            }

            // Process group views
            if !batches.group_views.is_empty() {
                let data = prepare_batch_data(&batches.group_views);
                if let Err(err) = self.db.update_group_views(data).await {
                    error!(?err, "error writing group views to database");
                }
            }
        }
    }
}

/// Converts aggregated counters into sorted database-ready rows.
fn prepare_batch_data(data: &HashMap<(EntityId, Day), Total>) -> Vec<(EntityId, Day, Total)> {
    let mut db_ready_data: Vec<(EntityId, Day, Total)> = data
        .iter()
        .map(|((entity_id, day), total)| (*entity_id, day.clone(), *total))
        .collect();
    db_ready_data.sort();
    db_ready_data
}

/// Converts UTM counters into sorted database-ready rows.
fn prepare_utm_batch_data(
    data: &HashMap<(EntityId, Day, UtmParams), Total>,
) -> Vec<(EntityId, Day, String, String, String, Total)> {
    let mut rows: Vec<_> = data
        .iter()
        .map(|((event_id, day, utm), total)| {
            (
                *event_id,
                day.clone(),
                utm.campaign().unwrap_or_default().to_string(),
                utm.medium().unwrap_or_default().to_string(),
                utm.source().unwrap_or_default().to_string(),
                *total,
            )
        })
        .collect();
    rows.sort();
    rows
}

/// Aggregated in-memory batches.
#[derive(Debug, Clone, Default)]
struct Batches {
    alliance_views: HashMap<(EntityId, Day), Total>,
    event_views: HashMap<(EntityId, Day), Total>,
    event_views_utm: HashMap<(EntityId, Day, UtmParams), Total>,
    group_views: HashMap<(EntityId, Day), Total>,
}

impl Batches {
    /// Creates a new empty batches container.
    fn new() -> Self {
        Self::default()
    }

    /// Aggregates a single activity under the current day.
    fn aggregate_activity(&mut self, activity: Activity) {
        let day = OffsetDateTime::now_utc()
            .format(&DATE_FORMAT)
            .expect("format to succeed");

        match activity {
            Activity::AllianceView { alliance_id } => {
                *self.alliance_views.entry((alliance_id, day)).or_default() += 1;
            }
            Activity::EventView { event_id } => {
                *self.event_views.entry((event_id, day)).or_default() += 1;
            }
            Activity::EventViewUtm { event_id, utm } => {
                *self.event_views.entry((event_id, day.clone())).or_default() += 1;
                *self.event_views_utm.entry((event_id, day, utm)).or_default() += 1;
            }
            Activity::GroupView { group_id } => {
                *self.group_views.entry((group_id, day)).or_default() += 1;
            }
        }
    }

    /// Clears all pending data.
    fn clear(&mut self) {
        self.alliance_views.clear();
        self.event_views.clear();
        self.event_views_utm.clear();
        self.group_views.clear();
    }

    /// Drains queued activities into the in-memory batches.
    fn drain_queued_activities(&mut self, activities_rx: &mut mpsc::Receiver<Activity>) {
        while let Ok(activity) = activities_rx.try_recv() {
            self.aggregate_activity(activity);
        }
    }

    /// Returns whether there is no pending data.
    fn is_empty(&self) -> bool {
        self.alliance_views.is_empty()
            && self.event_views.is_empty()
            && self.event_views_utm.is_empty()
            && self.group_views.is_empty()
    }
}

#[cfg(test)]
mod tests {
    //! Tests for the activity tracking module.
    //!
    //! These tests verify that activities are flushed both periodically and on
    //! shutdown, and that no flush occurs if no activities are tracked.

    use mockall::predicate::eq;
    use tokio::time::sleep;

    use ocg_db::mock::MockDB;

    use super::*;

    /// Static entity IDs used for testing.
    static ALLIANCE1_ID: LazyLock<Uuid> =
        LazyLock::new(|| Uuid::parse_str("00000000-0000-0000-0000-000000000201").unwrap());
    static ALLIANCE2_ID: LazyLock<Uuid> =
        LazyLock::new(|| Uuid::parse_str("00000000-0000-0000-0000-000000000202").unwrap());
    static EVENT1_ID: LazyLock<Uuid> =
        LazyLock::new(|| Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap());
    static EVENT2_ID: LazyLock<Uuid> =
        LazyLock::new(|| Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap());
    static GROUP1_ID: LazyLock<Uuid> =
        LazyLock::new(|| Uuid::parse_str("00000000-0000-0000-0000-000000000101").unwrap());
    static GROUP2_ID: LazyLock<Uuid> =
        LazyLock::new(|| Uuid::parse_str("00000000-0000-0000-0000-000000000102").unwrap());

    /// Test that activities are flushed when the tracker is stopped.
    #[tokio::test]
    async fn test_flushes_activities_on_stop() {
        // Setup mock database
        let day = OffsetDateTime::now_utc().format(&DATE_FORMAT).unwrap();
        let mut mock_db = MockDB::new();
        mock_db
            .expect_update_alliance_views()
            .with(eq(vec![
                (*ALLIANCE1_ID, day.clone(), 2),
                (*ALLIANCE2_ID, day.clone(), 1),
            ]))
            .times(1)
            .returning(|_| Ok(()));
        mock_db
            .expect_update_event_views()
            .with(eq(vec![
                (*EVENT1_ID, day.clone(), 2),
                (*EVENT2_ID, day.clone(), 1),
            ]))
            .times(1)
            .returning(|_| Ok(()));
        mock_db
            .expect_update_group_views()
            .with(eq(vec![(*GROUP1_ID, day.clone(), 2), (*GROUP2_ID, day, 1)]))
            .times(1)
            .returning(|_| Ok(()));
        let mock_db = Arc::new(mock_db);

        // Setup tracker and track some activities
        let background_tasks = BackgroundTasks::new(Duration::from_secs(5));
        let tracker = ActivityTrackerDB::new(mock_db, &background_tasks);
        tracker
            .track(Activity::AllianceView {
                alliance_id: *ALLIANCE1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::AllianceView {
                alliance_id: *ALLIANCE1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::AllianceView {
                alliance_id: *ALLIANCE2_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::EventView {
                event_id: *EVENT1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::EventView {
                event_id: *EVENT1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::EventView {
                event_id: *EVENT2_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::GroupView {
                group_id: *GROUP1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::GroupView {
                group_id: *GROUP1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::GroupView {
                group_id: *GROUP2_ID,
            })
            .await
            .unwrap();

        // Stop the tracker and wait for the workers to complete
        background_tasks.shutdown().await;
    }

    /// Test that activities are flushed periodically.
    #[tokio::test]
    async fn test_flushes_activities_periodically() {
        // Setup mock database
        let day = OffsetDateTime::now_utc().format(&DATE_FORMAT).unwrap();
        let mut mock_db = MockDB::new();
        mock_db
            .expect_update_alliance_views()
            .with(eq(vec![(*ALLIANCE1_ID, day.clone(), 1)]))
            .times(1)
            .returning(|_| Ok(()));
        mock_db
            .expect_update_event_views()
            .with(eq(vec![(*EVENT1_ID, day.clone(), 1)]))
            .times(1)
            .returning(|_| Ok(()));
        mock_db
            .expect_update_group_views()
            .with(eq(vec![(*GROUP1_ID, day, 1)]))
            .times(1)
            .returning(|_| Ok(()));
        let mock_db = Arc::new(mock_db);

        // Setup tracker and track some activities
        let background_tasks = BackgroundTasks::new(Duration::from_secs(5));
        let tracker = ActivityTrackerDB::new(mock_db, &background_tasks);
        tracker
            .track(Activity::AllianceView {
                alliance_id: *ALLIANCE1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::EventView {
                event_id: *EVENT1_ID,
            })
            .await
            .unwrap();
        tracker
            .track(Activity::GroupView {
                group_id: *GROUP1_ID,
            })
            .await
            .unwrap();

        // Wait for the periodic flush to complete
        sleep(FLUSH_FREQUENCY * 2).await;

        // Stop the tracker and wait for the workers to complete
        background_tasks.shutdown().await;
    }

    /// Test that nothing is flushed if no activities are tracked.
    #[tokio::test]
    async fn test_skips_flush_when_no_activities_are_tracked() {
        // Setup tracker with no activities tracked
        let mock_db = Arc::new(MockDB::new());

        let background_tasks = BackgroundTasks::new(Duration::from_secs(5));
        let _tracker = ActivityTrackerDB::new(mock_db, &background_tasks);

        // Wait long enough for a periodic flush attempt
        sleep(FLUSH_FREQUENCY * 2).await;

        // Stop the tracker and wait for the workers to complete
        background_tasks.shutdown().await;
    }

    /// Test that queued activities are drained into the final shutdown batch.
    #[tokio::test]
    async fn test_drains_queued_activities_on_stop() {
        // Setup channels and cancellation state
        let day = OffsetDateTime::now_utc().format(&DATE_FORMAT).unwrap();
        let (activities_tx, activities_rx) = mpsc::channel(10);
        let (batches_tx, mut batches_rx) = mpsc::channel(1);
        let cancellation_token = CancellationToken::new();

        // Queue activities before the aggregator starts listening
        activities_tx
            .send(Activity::AllianceView {
                alliance_id: *ALLIANCE1_ID,
            })
            .await
            .unwrap();
        activities_tx
            .send(Activity::EventView {
                event_id: *EVENT1_ID,
            })
            .await
            .unwrap();
        activities_tx
            .send(Activity::GroupView {
                group_id: *GROUP1_ID,
            })
            .await
            .unwrap();

        // Start the aggregator and stop it immediately to force a drain
        let aggregator = Aggregator {
            activities_rx: Mutex::new(activities_rx),
            batches_tx,
            cancellation_token: cancellation_token.clone(),
        };
        let aggregator_handle = tokio::spawn(async move {
            aggregator.run().await;
        });
        cancellation_token.cancel();
        aggregator_handle.await.unwrap();

        // Verify all queued activities were included in the final batch
        let batches = batches_rx.recv().await.unwrap();
        assert_eq!(
            prepare_batch_data(&batches.alliance_views),
            vec![(*ALLIANCE1_ID, day.clone(), 1)]
        );
        assert_eq!(
            prepare_batch_data(&batches.event_views),
            vec![(*EVENT1_ID, day.clone(), 1)]
        );
        assert_eq!(
            prepare_batch_data(&batches.group_views),
            vec![(*GROUP1_ID, day, 1)]
        );
    }
}
