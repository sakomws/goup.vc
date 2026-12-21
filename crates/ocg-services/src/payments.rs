//! Payments service management and provider integrations.
//!
//! OCG uses a provider-agnostic payments domain model while running with a
//! single configured payments provider at a time. Provider-specific behavior
//! should stay isolated inside provider modules, while shared checkout,
//! refund, and webhook flows stay generic.

mod manager;
mod notification_composer;
mod provider;
mod refund_recorder;
mod webhook_reconciler;
mod workers;

pub use manager::{
    ApproveRefundRequestInput, CompleteRefundRecoveryInput, DynPaymentsManager, HandleWebhookError,
    PgPaymentsManager, RejectRefundRequestInput, RequestRefundInput,
};
pub use provider::{
    CheckoutSession, CreateCheckoutSessionInput, DynPaymentsProvider, FindRefundInput,
    PaymentsWebhookEvent, RefundPaymentInput, RefundPaymentResult, RefundPaymentStatus,
    build_payments_provider,
};
/// Starts all durable payment workers.
pub fn start_payment_workers(
    db: &ocg_db::DynDB,
    notifications_manager: crate::notifications::DynNotificationsManager,
    payments_provider: Option<&DynPaymentsProvider>,
    server_cfg: ocg_core::config::HttpServerConfig,
    background_tasks: &crate::workers::BackgroundTasks,
) {
    workers::payment_job::start(
        db,
        notifications_manager,
        payments_provider,
        server_cfg,
        background_tasks,
    );
    workers::recovery::start(db, background_tasks);
}

#[cfg(any(test, feature = "test-utils"))]
pub use manager::MockPaymentsManager;
#[cfg(any(test, feature = "test-utils"))]
pub use provider::{MockPaymentsProvider, PaymentsProvider};
