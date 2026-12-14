//! HTTP handlers for the attendees section in the group dashboard.

use anyhow::Result;
use askama::Template;
use axum::{
    extract::{Path, RawQuery, State},
    http::{
        StatusCode,
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE},
    },
    response::{Html, IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use garde::Validate;
use qrcode::render::svg;
use serde::{Deserialize, Serialize};
use tracing::{instrument, warn};
use uuid::Uuid;

use crate::{
    config::HttpServerConfig,
    db::{
        DBExt, DynDB,
        notifications::{CustomNotificationTracking, NewScheduledEventAttendeeEmail},
    },
    handlers::{
        error::HandlerError,
        extractors::{
            CurrentUser, SelectedAllianceId, SelectedGroupId, ValidatedForm, ValidatedFormQs,
        },
    },
    router::serde_qs_config,
    services::{
        notifications::{
            DynNotificationsManager, NewNotification, NotificationKind,
            enqueue::{
                enqueue_event_attendance_cancellation_notifications,
                enqueue_event_welcome_notification,
            },
            payloads::build_event_invitation_notification,
        },
        payments::{ApproveRefundRequestInput, DynPaymentsManager, RejectRefundRequestInput},
    },
    templates::{
        dashboard::group::attendees::{
            self, Attendee, AttendeesListPageFilters, SearchEventAttendeesFilters,
        },
        notifications::EventCustom,
    },
    types::{
        pagination::{self, NavigationLinks},
        permissions::GroupPermission,
        questionnaire::QuestionnaireQuestion,
    },
    validation::{
        MAX_LEN_DESCRIPTION_SHORT, MAX_LEN_M, MAX_LEN_NOTIFICATION_BODY, trimmed_non_empty,
        trimmed_non_empty_opt,
    },
};

#[cfg(test)]
mod tests;

/// Status used for rows that represent confirmed event attendees.
const ATTENDEE_STATUS_CONFIRMED: &str = "confirmed";

// Pages handlers.

/// Displays the list of attendees for a specific event.
#[instrument(skip_all, err)]
pub(crate) async fn list_page(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path(event_id): Path<Uuid>,
    RawQuery(raw_query): RawQuery,
) -> Result<impl IntoResponse, HandlerError> {
    // Fetch event summary and attendees
    let page_filters: AttendeesListPageFilters =
        serde_qs_config().deserialize_str(raw_query.as_deref().unwrap_or_default())?;
    page_filters.validate()?;
    let search_filters = SearchEventAttendeesFilters {
        event_id,
        checked_in: page_filters.checked_in,
        event_ticket_type_ids: page_filters.event_ticket_type_ids.clone(),
        limit: page_filters.limit,
        offset: page_filters.offset,
        sort: page_filters.sort,
        title: page_filters.title,
        ts_query: page_filters.ts_query.clone(),
    };
    let (
        can_manage_check_ins,
        can_manage_events,
        event,
        registration_questions,
        search_attendees_results,
        scheduled_emails,
    ) = tokio::try_join!(
        db.user_has_group_permission(
            &alliance_id,
            &group_id,
            &user.user_id,
            GroupPermission::CheckInsWrite
        ),
        db.user_has_group_permission(
            &alliance_id,
            &group_id,
            &user.user_id,
            GroupPermission::EventsWrite
        ),
        db.get_event_summary(alliance_id, group_id, event_id),
        db.get_event_registration_questions(alliance_id, event_id),
        db.search_event_attendees(group_id, &search_filters),
        db.list_scheduled_event_attendee_emails(group_id, event_id)
    )?;

    // Prepare template
    let navigation_links = NavigationLinks::from_filters(
        &page_filters,
        search_attendees_results.total,
        &format!("/dashboard/group/events/{event_id}/attendees"),
        &format!("/dashboard/group/events/{event_id}/attendees"),
    )?;
    let refresh_url = pagination::build_url(
        &format!("/dashboard/group/events/{event_id}/attendees"),
        &page_filters,
    )?;
    let template = attendees::ListPage {
        all_attendees_email_recipient_total: search_attendees_results
            .all_attendees_email_recipient_total,
        attendees: search_attendees_results.attendees,
        can_manage_check_ins,
        can_manage_events,
        event,
        navigation_links,
        refresh_url,
        registration_questions,
        scheduled_emails,
        total: search_attendees_results.total,
        checked_in: page_filters.checked_in,
        event_ticket_type_ids: page_filters.event_ticket_type_ids,
        limit: page_filters.limit,
        offset: page_filters.offset,
        sort: page_filters.sort,
        title: page_filters.title,
        ts_query: page_filters.ts_query,
    };

    Ok(Html(template.render()?))
}

// Actions handlers.

/// Accepts an event invitation request.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn accept_invitation_request(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(server_cfg): State<HttpServerConfig>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, HandlerError> {
    db.as_ref()
        .transaction(|tx| {
            Box::pin(async move {
                // Accept the invitation request
                tx.accept_event_invitation_request(user.user_id, group_id, event_id, user_id)
                    .await?;

                // Enqueue the welcome notification
                enqueue_event_welcome_notification(
                    tx,
                    &server_cfg,
                    alliance_id,
                    event_id,
                    user_id,
                    true,
                )
                .await?;

                Ok(())
            })
        })
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [(
            "HX-Trigger",
            "refresh-event-attendees, refresh-event-invitation-requests",
        )],
    )
        .into_response())
}

/// Approves an attendee refund request.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn approve_refund_request(
    CurrentUser(user): CurrentUser,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(payments_manager): State<DynPaymentsManager>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
    ValidatedForm(review): ValidatedForm<RefundReviewInput>,
) -> Result<impl IntoResponse, HandlerError> {
    let event_purchase_id = db
        .get_event_purchase_id_for_refund(group_id, event_id, user_id)
        .await?;
    payments_manager
        .approve_refund_request(&ApproveRefundRequestInput {
            actor_user_id: user.user_id,
            event_purchase_id,
            group_id,

            review_note: review.review_note.clone(),
        })
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-attendees")],
    )
        .into_response())
}

/// Approves a refund selected from the managed refunds dashboard.
#[instrument(skip_all, err)]
pub(crate) async fn approve_refund_by_purchase(
    CurrentUser(user): CurrentUser,
    SelectedGroupId(group_id): SelectedGroupId,
    State(payments_manager): State<DynPaymentsManager>,
    Path(event_purchase_id): Path<Uuid>,
    ValidatedForm(review): ValidatedForm<RefundReviewInput>,
) -> Result<impl IntoResponse, HandlerError> {
    payments_manager
        .approve_refund_request(&ApproveRefundRequestInput {
            actor_user_id: user.user_id,
            event_purchase_id,
            group_id,
            review_note: review.review_note,
        })
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [(
            "HX-Trigger",
            "refresh-event-attendees, refresh-group-refunds",
        )],
    )
        .into_response())
}

/// Cancels a confirmed attendee's event attendance.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn cancel_event_attendee_attendance(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(payments_manager): State<DynPaymentsManager>,
    State(server_cfg): State<HttpServerConfig>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, HandlerError> {
    // Cancel the attendee and enqueue required notifications
    let actor_user_id = user.user_id;
    let required_notification_server_cfg = server_cfg.clone();
    let cancel_result = db
        .as_ref()
        .transaction(|tx| {
            Box::pin(async move {
                // Cancel attendance and collect any waitlist promotions
                let cancel_result = tx
                    .cancel_event_attendee_attendance(actor_user_id, group_id, event_id, user_id)
                    .await?;

                // Enqueue required attendee and promotion notifications before committing
                enqueue_event_attendance_cancellation_notifications(
                    tx,
                    &required_notification_server_cfg,
                    alliance_id,
                    event_id,
                    user_id,
                    cancel_result.promoted_user_ids.clone(),
                )
                .await?;

                Ok(cancel_result)
            })
        })
        .await?;

    if let Some(event_purchase_id) = cancel_result.refund_event_purchase_id
        && let Err(err) = payments_manager
            .approve_refund_request(&ApproveRefundRequestInput {
                actor_user_id,
                event_purchase_id,
                group_id,

                review_note: Some("Attendance canceled by organizer".to_string()),
            })
            .await
    {
        warn!(error = %err, "failed to auto-refund canceled paid attendance");
    }

    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-attendees")],
    )
        .into_response())
}

/// Confirms an off-Stripe ticket payment and marks the attendee as paid.
#[instrument(skip_all, err)]
pub(crate) async fn confirm_external_event_purchase(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(server_cfg): State<HttpServerConfig>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, HandlerError> {
    db.as_ref()
        .transaction(|tx| {
            Box::pin(async move {
                tx.complete_external_event_purchase(
                    user.user_id,
                    group_id,
                    event_id,
                    user_id,
                    None,
                )
                .await?;

                enqueue_event_welcome_notification(
                    tx,
                    &server_cfg,
                    alliance_id,
                    event_id,
                    user_id,
                    true,
                )
                .await?;

                Ok(())
            })
        })
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-attendees")],
    )
        .into_response())
}

/// Cancels a pending organizer-created event invitation.
#[instrument(skip_all, err)]
pub(crate) async fn cancel_event_attendee_invitation(
    CurrentUser(user): CurrentUser,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, HandlerError> {
    db.cancel_event_attendee_invitation(user.user_id, group_id, event_id, user_id)
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-attendees")],
    )
        .into_response())
}

/// Generates a QR code for event check-in.
#[instrument(skip_all, err)]
pub(crate) async fn generate_check_in_qr_code(
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(server_cfg): State<HttpServerConfig>,
    Path(event_id): Path<Uuid>,
) -> Result<impl IntoResponse, HandlerError> {
    // Get alliance name (cached) and ensure event belongs to selected group
    let (alliance_name, _) = tokio::try_join!(
        db.get_alliance_name_by_id(alliance_id),
        db.get_event_summary(alliance_id, group_id, event_id)
    )?;
    let Some(alliance_name) = alliance_name else {
        return Err(anyhow::anyhow!("alliance not found").into());
    };

    // Get base URL from configuration
    let base_url = server_cfg.base_url.strip_suffix('/').unwrap_or(&server_cfg.base_url);

    // Construct check-in URL
    let check_in_url = format!("{base_url}/{alliance_name}/check-in/{event_id}");

    // Generate QR code
    let code = qrcode::QrCode::new(check_in_url.as_bytes())
        .map_err(|e| anyhow::anyhow!("Failed to generate QR code: {e}"))?;
    let svg = code
        .render()
        .min_dimensions(500, 500)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();

    // Prepare response headers
    let headers = [
        (CACHE_CONTROL, "private, max-age=3600"),
        (CONTENT_TYPE, "image/svg+xml"),
    ];

    // Return SVG response
    Ok((StatusCode::OK, headers, svg))
}

/// Invites a user to attend an event.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn invite_event_attendee(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(notifications_manager): State<DynNotificationsManager>,
    State(server_cfg): State<HttpServerConfig>,
    Path(event_id): Path<Uuid>,
    ValidatedForm(invitation): ValidatedForm<EventAttendeeInvitation>,
) -> Result<impl IntoResponse, HandlerError> {
    // Validate target shape
    if (invitation.user_id.is_none() && invitation.email.is_none())
        || (invitation.user_id.is_some() && invitation.email.is_some())
    {
        return Ok((StatusCode::BAD_REQUEST, "provide exactly one invite target").into_response());
    }

    // Create the pending invitation
    let invited_user_id = db
        .invite_event_attendee(
            user.user_id,
            group_id,
            event_id,
            invitation.user_id,
            invitation.email,
        )
        .await?;

    // Load context and enqueue the invitation notification
    let (site_settings, event) = match tokio::try_join!(
        db.get_site_settings(),
        db.get_event_summary_by_id(alliance_id, event_id)
    ) {
        Ok(context) => context,
        Err(err) => {
            warn!(error = %err, "failed to load event invitation notification context");
            return Ok((
                StatusCode::CREATED,
                [(
                    "HX-Trigger",
                    "refresh-event-attendees, refresh-event-waitlist",
                )],
            )
                .into_response());
        }
    };
    match build_event_invitation_notification(&event, invited_user_id, &server_cfg, &site_settings)
    {
        Ok(notification) => {
            if let Err(err) = notifications_manager.enqueue(&notification).await {
                warn!(error = %err, "failed to enqueue event invitation notification");
            }
        }
        Err(err) => {
            warn!(error = %err, "failed to build event invitation notification");
        }
    }

    Ok((
        StatusCode::CREATED,
        [(
            "HX-Trigger",
            "refresh-event-attendees, refresh-event-waitlist",
        )],
    )
        .into_response())
}

/// Manually checks in a user for an event, bypassing the check-in window validation.
#[instrument(skip_all, err)]
pub(crate) async fn manual_check_in(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, HandlerError> {
    // Validate event belongs to the selected group
    db.get_event_summary(alliance_id, group_id, event_id).await?;

    // Check-in with dashboard-specific auditing
    db.manual_check_in_event(user.user_id, alliance_id, event_id, user_id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Rejects an event invitation request.
#[instrument(skip_all, err)]
pub(crate) async fn reject_invitation_request(
    CurrentUser(user): CurrentUser,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, HandlerError> {
    db.reject_event_invitation_request(user.user_id, group_id, event_id, user_id)
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-invitation-requests")],
    )
        .into_response())
}

/// Rejects an attendee refund request.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn reject_refund_request(
    CurrentUser(user): CurrentUser,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(payments_manager): State<DynPaymentsManager>,
    Path((event_id, user_id)): Path<(Uuid, Uuid)>,
    ValidatedForm(review): ValidatedForm<RefundReviewInput>,
) -> Result<impl IntoResponse, HandlerError> {
    let event_purchase_id = db
        .get_event_purchase_id_for_refund(group_id, event_id, user_id)
        .await?;
    payments_manager
        .reject_refund_request(&RejectRefundRequestInput {
            actor_user_id: user.user_id,
            event_purchase_id,
            group_id,

            review_note: review.review_note.clone(),
        })
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-attendees")],
    )
        .into_response())
}

/// Rejects a refund selected from the managed refunds dashboard.
#[instrument(skip_all, err)]
pub(crate) async fn reject_refund_by_purchase(
    CurrentUser(user): CurrentUser,
    SelectedGroupId(group_id): SelectedGroupId,
    State(payments_manager): State<DynPaymentsManager>,
    Path(event_purchase_id): Path<Uuid>,
    ValidatedForm(review): ValidatedForm<RefundReviewInput>,
) -> Result<impl IntoResponse, HandlerError> {
    payments_manager
        .reject_refund_request(&RejectRefundRequestInput {
            actor_user_id: user.user_id,
            event_purchase_id,
            group_id,
            review_note: review.review_note,
        })
        .await?;

    Ok((
        StatusCode::NO_CONTENT,
        [(
            "HX-Trigger",
            "refresh-event-attendees, refresh-group-refunds",
        )],
    )
        .into_response())
}

/// Requeues an exhausted retryable attendee refund.
#[instrument(skip_all, err)]
pub(crate) async fn retry_refund(
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path(event_purchase_id): Path<Uuid>,
) -> Result<impl IntoResponse, HandlerError> {
    db.requeue_event_purchase_refund(group_id, event_purchase_id).await?;

    Ok((
        StatusCode::NO_CONTENT,
        [(
            "HX-Trigger",
            "refresh-event-attendees, refresh-group-refunds",
        )],
    )
        .into_response())
}

/// Sends a custom notification to event attendees.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn send_event_custom_notification(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(server_cfg): State<HttpServerConfig>,
    Path(event_id): Path<Uuid>,
    ValidatedFormQs(notification): ValidatedFormQs<EventCustomNotification>,
) -> Result<impl IntoResponse, HandlerError> {
    // Normalize recipient scope input before resolving eligible recipients
    let requested_user_ids = match notification.recipient_scope {
        EventCustomNotificationRecipientScope::All => None,
        EventCustomNotificationRecipientScope::Selected => {
            if notification.recipient_user_ids.is_empty() {
                return Ok(
                    (StatusCode::BAD_REQUEST, "Select at least one attendee.").into_response()
                );
            }
            Some(notification.recipient_user_ids.clone())
        }
    };

    // Get event data and site settings
    let (site_settings, event, event_attendees_ids) = tokio::try_join!(
        db.get_site_settings(),
        db.get_event_summary_by_id(alliance_id, event_id),
        db.resolve_event_custom_notification_recipient_ids(
            group_id,
            event_id,
            notification.recipient_scope.as_ref(),
            requested_user_ids
        ),
    )?;

    // Reject empty recipient sets so stale pages cannot report a false success
    if event_attendees_ids.is_empty() {
        let message = match notification.recipient_scope {
            EventCustomNotificationRecipientScope::All => {
                "No attendees with verified email addresses who accept messages from event organizers."
            }
            EventCustomNotificationRecipientScope::Selected => {
                "No selected attendees can receive this email."
            }
        };
        return Ok((StatusCode::BAD_REQUEST, message).into_response());
    }

    // Build and enqueue the custom notification with its audit entry
    let base_url = server_cfg.base_url.strip_suffix('/').unwrap_or(&server_cfg.base_url);
    let link = format!(
        "{}/{}/group/{}/event/{}",
        base_url,
        event.alliance_name,
        event.public_group_slug(),
        event.slug
    );
    let template_data = EventCustom {
        body: notification.body.clone(),
        event,
        link,
        subject: notification.subject.clone(),
        theme: site_settings.theme,
    };
    let new_notification = NewNotification {
        attachments: vec![],
        group_ids: vec![group_id],
        kind: NotificationKind::EventCustom,
        recipients: event_attendees_ids,
        template_data: Some(serde_json::to_value(&template_data)?),
    };
    db.enqueue_tracked_custom_notification(
        &new_notification,
        CustomNotificationTracking {
            alliance_id: Some(alliance_id),
            body: notification.body.clone(),
            created_by: user.user_id,
            event_id: Some(event_id),
            group_id: Some(group_id),
            recipient_count: new_notification.recipients.len(),
            subject: notification.subject.clone(),
        },
    )
    .await?;

    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Schedules an attendee email for a future time.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn schedule_event_custom_notification(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(server_cfg): State<HttpServerConfig>,
    Path(event_id): Path<Uuid>,
    ValidatedFormQs(notification): ValidatedFormQs<EventCustomNotification>,
) -> Result<impl IntoResponse, HandlerError> {
    save_scheduled_event_custom_notification(
        db,
        &server_cfg,
        alliance_id,
        group_id,
        event_id,
        user.user_id,
        None,
        notification,
    )
    .await
}

/// Updates an attendee email that has not yet been sent.
#[instrument(skip_all, err)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn update_scheduled_event_custom_notification(
    CurrentUser(user): CurrentUser,
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    State(server_cfg): State<HttpServerConfig>,
    Path((event_id, scheduled_email_id)): Path<(Uuid, Uuid)>,
    ValidatedFormQs(notification): ValidatedFormQs<EventCustomNotification>,
) -> Result<impl IntoResponse, HandlerError> {
    save_scheduled_event_custom_notification(
        db,
        &server_cfg,
        alliance_id,
        group_id,
        event_id,
        user.user_id,
        Some(scheduled_email_id),
        notification,
    )
    .await
}

/// Cancels an attendee email that has not yet been sent.
#[instrument(skip_all, err)]
pub(crate) async fn cancel_scheduled_event_custom_notification(
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path((event_id, scheduled_email_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, HandlerError> {
    db.cancel_scheduled_event_attendee_email(scheduled_email_id, group_id, event_id)
        .await?;
    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-attendees")],
    )
        .into_response())
}

// Download handlers.

/// Downloads a CSV file with all attendees for a specific event.
#[instrument(skip_all, err)]
pub(crate) async fn download_csv(
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path(event_id): Path<Uuid>,
) -> Result<impl IntoResponse, HandlerError> {
    // Fetch event summary and all attendee rows
    let search_filters = SearchEventAttendeesFilters {
        event_id,
        checked_in: None,
        event_ticket_type_ids: None,
        limit: None,
        offset: None,
        sort: None,
        title: None,
        ts_query: None,
    };
    let (event, search_attendees_results) = tokio::try_join!(
        db.get_event_summary(alliance_id, group_id, event_id),
        db.search_event_attendees(group_id, &search_filters)
    )?;

    // Build CSV payload without registration question answers
    let csv = build_attendees_csv(&search_attendees_results.attendees, None)?;
    let file_name = format!("event-{}-attendees.csv", event.slug);

    Ok((
        [
            (CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file_name}\""),
            ),
        ],
        csv,
    ))
}

/// Downloads a CSV file with attendees and their registration question answers.
#[instrument(skip_all, err)]
pub(crate) async fn download_csv_with_answers(
    SelectedAllianceId(alliance_id): SelectedAllianceId,
    SelectedGroupId(group_id): SelectedGroupId,
    State(db): State<DynDB>,
    Path(event_id): Path<Uuid>,
) -> Result<impl IntoResponse, HandlerError> {
    // Fetch event summary, registration questions, and all attendee rows
    let search_filters = SearchEventAttendeesFilters {
        event_id,
        checked_in: None,
        event_ticket_type_ids: None,
        limit: None,
        offset: None,
        sort: None,
        title: None,
        ts_query: None,
    };
    let (event, registration_questions, search_attendees_results) = tokio::try_join!(
        db.get_event_summary(alliance_id, group_id, event_id),
        db.get_event_registration_questions(alliance_id, event_id),
        db.search_event_attendees(group_id, &search_filters)
    )?;

    // Build CSV payload that also includes registration question answers
    let csv = build_attendees_csv(
        &search_attendees_results.attendees,
        Some(&registration_questions),
    )?;
    let file_name = format!("event-{}-attendees-with-answers.csv", event.slug);

    Ok((
        [
            (CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file_name}\""),
            ),
        ],
        csv,
    ))
}

// Types.

/// Form data for organizer-created event invitations.
#[derive(Debug, Deserialize, Serialize, Validate)]
pub(crate) struct EventAttendeeInvitation {
    /// Email address for an unregistered invitee.
    #[garde(email, length(max = MAX_LEN_M))]
    pub email: Option<String>,
    /// Existing registered user identifier.
    #[garde(skip)]
    pub user_id: Option<Uuid>,
}

/// Form data for custom event notifications.
#[derive(Debug, Deserialize, Serialize, Validate)]
pub(crate) struct EventCustomNotification {
    /// Body text for the notification.
    #[garde(custom(trimmed_non_empty), length(max = MAX_LEN_NOTIFICATION_BODY))]
    pub body: String,
    /// Recipient scope for the notification.
    #[serde(default)]
    #[garde(skip)]
    pub recipient_scope: EventCustomNotificationRecipientScope,
    /// Selected recipient user identifiers.
    #[serde(default)]
    #[garde(skip)]
    pub recipient_user_ids: Vec<Uuid>,
    /// RFC3339 UTC time for a future delivery.
    #[serde(default)]
    #[garde(skip)]
    pub scheduled_at: Option<String>,
    /// Subject line for the notification email.
    #[serde(alias = "title")]
    #[garde(custom(trimmed_non_empty), length(max = MAX_LEN_M))]
    pub subject: String,
}

/// Recipient scope for custom event notifications.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Serialize, strum::AsRefStr)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum EventCustomNotificationRecipientScope {
    /// Send to all attendees eligible for email.
    #[default]
    #[strum(serialize = "all-attendees")]
    All,
    /// Send only to selected attendees eligible for email.
    #[strum(serialize = "selected-attendees")]
    Selected,
}

/// Form data for refund reviews.
#[derive(Debug, Deserialize, Serialize, Validate)]
pub(crate) struct RefundReviewInput {
    /// Optional note captured when reviewing a request.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_DESCRIPTION_SHORT))]
    pub review_note: Option<String>,
}

// Helpers.

/// Validates, renders, and persists a future attendee email.
#[allow(clippy::too_many_arguments)]
async fn save_scheduled_event_custom_notification(
    db: DynDB,
    server_cfg: &HttpServerConfig,
    alliance_id: Uuid,
    group_id: Uuid,
    event_id: Uuid,
    created_by: Uuid,
    scheduled_email_id: Option<Uuid>,
    notification: EventCustomNotification,
) -> Result<Response, HandlerError> {
    let scheduled_at = notification
        .scheduled_at
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("Select a future send time."))?
        .parse::<DateTime<chrono::FixedOffset>>()
        .map_err(|_| anyhow::anyhow!("Send time must be a valid UTC timestamp."))?
        .with_timezone(&Utc);
    if scheduled_at <= Utc::now() {
        return Ok((StatusCode::BAD_REQUEST, "Send time must be in the future.").into_response());
    }

    let requested_user_ids = match notification.recipient_scope {
        EventCustomNotificationRecipientScope::All => None,
        EventCustomNotificationRecipientScope::Selected => {
            if notification.recipient_user_ids.is_empty() {
                return Ok(
                    (StatusCode::BAD_REQUEST, "Select at least one attendee.").into_response()
                );
            }
            Some(notification.recipient_user_ids.clone())
        }
    };
    let (site_settings, event, recipient_user_ids) = tokio::try_join!(
        db.get_site_settings(),
        db.get_event_summary_by_id(alliance_id, event_id),
        db.resolve_event_custom_notification_recipient_ids(
            group_id,
            event_id,
            notification.recipient_scope.as_ref(),
            requested_user_ids
        ),
    )?;
    if recipient_user_ids.is_empty() {
        return Ok((
            StatusCode::BAD_REQUEST,
            "No selected attendees can receive this email.",
        )
            .into_response());
    }

    let base_url = server_cfg.base_url.strip_suffix('/').unwrap_or(&server_cfg.base_url);
    let template_data = EventCustom {
        body: notification.body.clone(),
        link: format!(
            "{}/{}/group/{}/event/{}",
            base_url,
            event.alliance_name,
            event.public_group_slug(),
            event.slug
        ),
        subject: notification.subject.clone(),
        event,
        theme: site_settings.theme,
    };
    let scheduled_email = NewScheduledEventAttendeeEmail {
        body: notification.body,
        created_by,
        event_id,
        group_id,
        recipient_count: recipient_user_ids.len(),
        recipient_scope: notification.recipient_scope.as_ref().to_string(),
        recipient_user_ids: if notification.recipient_scope
            == EventCustomNotificationRecipientScope::All
        {
            None
        } else {
            Some(recipient_user_ids)
        },
        scheduled_at,
        subject: notification.subject,
        template_data: serde_json::to_value(template_data)?,
    };
    if let Some(scheduled_email_id) = scheduled_email_id {
        db.update_scheduled_event_attendee_email(scheduled_email_id, &scheduled_email)
            .await?;
    } else {
        db.schedule_event_attendee_email(&scheduled_email).await?;
    }

    Ok((
        StatusCode::NO_CONTENT,
        [("HX-Trigger", "refresh-event-attendees")],
    )
        .into_response())
}

/// Builds the CSV payload for confirmed attendees, optionally appending one
/// column per registration question with the attendee's answer.
fn build_attendees_csv(
    attendees: &[Attendee],
    registration_questions: Option<&[QuestionnaireQuestion]>,
) -> Result<Vec<u8>, HandlerError> {
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(vec![]);

    // Write header row
    let mut headers = vec![
        "Name".to_string(),
        "Company".to_string(),
        "Title".to_string(),
        "Invited".to_string(),
    ];
    if let Some(questions) = registration_questions {
        headers.extend(questions.iter().map(|question| question.prompt.clone()));
    }
    writer.write_record(headers).map_err(anyhow::Error::from)?;

    // Write one row per confirmed attendee
    for attendee in attendees
        .iter()
        .filter(|attendee| attendee.status == ATTENDEE_STATUS_CONFIRMED)
    {
        let mut row = vec![
            attendee
                .user
                .name
                .as_deref()
                .unwrap_or(&attendee.user.username)
                .to_string(),
            attendee.user.company.clone().unwrap_or_default(),
            attendee.user.title.clone().unwrap_or_default(),
            if attendee.manually_invited {
                "Yes"
            } else {
                "No"
            }
            .to_string(),
        ];
        if let Some(questions) = registration_questions {
            row.extend(
                questions
                    .iter()
                    .map(|question| question.format_answer(attendee.registration_answers.as_ref())),
            );
        }
        writer.write_record(row).map_err(anyhow::Error::from)?;
    }

    writer.into_inner().map_err(|err| anyhow::Error::from(err).into())
}
