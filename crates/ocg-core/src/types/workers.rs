//! Background worker health types.

use serde::{Deserialize, Serialize};

/// Backlog signals for enrollment reconciliation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnrollmentQueueHealth {
    pub overdue_admission_offers: i64,
    pub overdue_checkout_holds: i64,
}

/// Backlog signals for meeting workers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeetingsQueueHealth {
    pub auto_end_pending: i64,
    pub auto_end_processing: i64,
    pub out_of_sync_pending: i64,
    pub out_of_sync_processing: i64,
}

/// Backlog signals for one durable queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueHealth {
    pub failed: i64,
    pub pending: i64,
    pub processing: i64,
    pub unknown: i64,
    pub oldest_pending_age_secs: Option<i64>,
}

/// Backlog signals for all durable and reconciliation queues.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerQueueHealth {
    pub badge_award_jobs: QueueHealth,
    pub enrollment: EnrollmentQueueHealth,
    pub meetings: MeetingsQueueHealth,
    pub notifications: QueueHealth,
    pub payment_jobs: QueueHealth,
}
