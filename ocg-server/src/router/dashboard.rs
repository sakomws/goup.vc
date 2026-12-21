//! Dashboard router setup for the OCG server.
//!
//! This module configures the alliance, group, and user dashboard sub-routers
//! with their respective permission-based middleware layers.

use axum::{
    Router, middleware,
    routing::{delete, get, post, put},
};

use crate::{
    handlers::{auth, dashboard, dashboard::common},
    types::permissions::{AlliancePermission, GroupPermission},
};

use super::State;

/// Sets up the alliance dashboard router and its routes.
#[allow(clippy::too_many_lines)]
pub(super) fn setup_alliance_dashboard_router(state: &State) -> Router<State> {
    // Setup authorization middleware helpers
    let check_path_alliance_permission = |permission| {
        middleware::from_fn_with_state(
            (state.db.clone(), permission),
            auth::user_has_path_alliance_permission,
        )
    };
    let check_selected_alliance_permission = |permission| {
        middleware::from_fn_with_state(
            (state.db.clone(), permission),
            auth::user_has_selected_alliance_permission,
        )
    };
    let check_alliance_dashboard_permission = || {
        middleware::from_fn_with_state(
            state.db.clone(),
            auth::user_has_alliance_dashboard_permission,
        )
    };

    // Read-only alliance dashboard endpoints
    let dashboard_read = Router::new()
        .route("/analytics", get(dashboard::alliance::analytics::page))
        .route("/contact", get(dashboard::alliance::contact::page))
        .route(
            "/contact/recipients",
            post(dashboard::alliance::contact::recipients),
        )
        .route("/create", get(dashboard::alliance::create::page))
        .route(
            "/email-templates",
            get(dashboard::alliance::email_templates::page),
        )
        .route(
            "/event-categories",
            get(dashboard::alliance::event_categories::list_page),
        )
        .route(
            "/event-categories/add",
            get(dashboard::alliance::event_categories::add_page),
        )
        .route(
            "/event-categories/{event_category_id}/update",
            get(dashboard::alliance::event_categories::update_page),
        )
        .route(
            "/group-categories",
            get(dashboard::alliance::group_categories::list_page),
        )
        .route(
            "/group-categories/add",
            get(dashboard::alliance::group_categories::add_page),
        )
        .route(
            "/group-categories/{group_category_id}/update",
            get(dashboard::alliance::group_categories::update_page),
        )
        .route("/groups", get(dashboard::alliance::groups::list_page))
        .route("/groups/add", get(dashboard::alliance::groups::add_page))
        .route("/members", get(dashboard::alliance::members::list_page))
        .route(
            "/groups/{group_id}/update",
            get(dashboard::alliance::groups::update_page),
        )
        .route("/gtm", get(dashboard::alliance::gtm::list_page))
        .route("/gtm/{lead_id}", get(dashboard::alliance::gtm::detail_page))
        .route("/landscape", get(dashboard::alliance::landscape::list_page))
        .route("/logs", get(dashboard::alliance::logs::list_page))
        .route(
            "/settings/update",
            get(dashboard::alliance::settings::update_page),
        )
        .route("/team", get(dashboard::alliance::team::list_page))
        .route("/regions", get(dashboard::alliance::regions::list_page))
        .route("/regions/add", get(dashboard::alliance::regions::add_page))
        .route(
            "/regions/{region_id}/update",
            get(dashboard::alliance::regions::update_page),
        )
        .route_layer(check_selected_alliance_permission(AlliancePermission::Read));

    // Platform-level alliance management endpoints
    let platform_management =
        Router::new().route("/create", post(dashboard::alliance::create::add));

    // Alliance groups management endpoints
    let groups_management = Router::new()
        .route(
            "/members.csv",
            get(dashboard::alliance::members::download_csv),
        )
        .route("/groups/add", post(dashboard::alliance::groups::add))
        .route(
            "/notifications",
            post(dashboard::alliance::contact::send_alliance_custom_notification),
        )
        .route(
            "/groups/{group_id}/activate",
            put(dashboard::alliance::groups::activate),
        )
        .route(
            "/groups/{group_id}/deactivate",
            put(dashboard::alliance::groups::deactivate),
        )
        .route(
            "/groups/{group_id}/delete",
            delete(dashboard::alliance::groups::delete),
        )
        .route(
            "/groups/{group_id}/update",
            put(dashboard::alliance::groups::update),
        )
        .route_layer(check_selected_alliance_permission(
            AlliancePermission::GroupsWrite,
        ));

    // Alliance GTM management endpoints
    let gtm_management = Router::new()
        .route("/gtm/add", post(dashboard::alliance::gtm::add))
        .route("/gtm/packages", post(dashboard::alliance::gtm::add_package))
        .route("/gtm/agents/run", post(dashboard::alliance::gtm::run_agent))
        .route(
            "/gtm/{lead_id}",
            put(dashboard::alliance::gtm::update).delete(dashboard::alliance::gtm::delete),
        )
        .route(
            "/gtm/{lead_id}/transition",
            post(dashboard::alliance::gtm::transition),
        )
        .route(
            "/gtm/{lead_id}/agents/run",
            post(dashboard::alliance::gtm::run_lead_agent),
        )
        .route(
            "/gtm/drafts/{draft_id}/review",
            post(dashboard::alliance::gtm::review_draft),
        )
        .route(
            "/gtm/{lead_id}/contacts",
            post(dashboard::alliance::gtm::add_contact),
        )
        .route(
            "/gtm/{lead_id}/proposals",
            post(dashboard::alliance::gtm::add_proposal),
        )
        .route(
            "/gtm/{lead_id}/tasks",
            post(dashboard::alliance::gtm::add_task),
        )
        .route(
            "/gtm/{lead_id}/deliverables",
            post(dashboard::alliance::gtm::add_deliverable),
        )
        .route(
            "/gtm/{lead_id}/activities",
            post(dashboard::alliance::gtm::add_activity),
        )
        .route(
            "/gtm/tasks/{task_id}/state",
            post(dashboard::alliance::gtm::set_task_state),
        )
        .route(
            "/gtm/proposals/{proposal_id}/state",
            post(dashboard::alliance::gtm::set_proposal_state),
        )
        .route(
            "/gtm/deliverables/{deliverable_id}/state",
            post(dashboard::alliance::gtm::set_deliverable_state),
        )
        .route_layer(check_selected_alliance_permission(
            AlliancePermission::GtmWrite,
        ));

    // Alliance landscape management endpoints
    let landscape_management = Router::new()
        .route(
            "/landscape.csv",
            get(dashboard::alliance::landscape::download_csv),
        )
        .route("/landscape/add", post(dashboard::alliance::landscape::add))
        .route(
            "/landscape/{entry_id}/delete",
            delete(dashboard::alliance::landscape::delete),
        )
        .route(
            "/landscape/{entry_id}/publish",
            put(dashboard::alliance::landscape::publish),
        )
        .route(
            "/landscape/{entry_id}/unpublish",
            put(dashboard::alliance::landscape::unpublish),
        )
        .route(
            "/landscape/{entry_id}/update",
            put(dashboard::alliance::landscape::update),
        )
        .route_layer(check_selected_alliance_permission(
            AlliancePermission::GroupsWrite,
        ));

    // Alliance settings management endpoints
    let settings_management = Router::new()
        .route(
            "/analytics/report/public",
            put(dashboard::alliance::analytics::publish_report)
                .delete(dashboard::alliance::analytics::unpublish_report),
        )
        .route(
            "/email-templates",
            put(dashboard::alliance::email_templates::update),
        )
        .route(
            "/book-exchange",
            get(dashboard::alliance::book_exchange::list_page),
        )
        .route(
            "/intentional-dating",
            get(dashboard::alliance::intentional_dating::list_page),
        )
        .route(
            "/intentional-dating/introductions",
            post(dashboard::alliance::intentional_dating::add_intro),
        )
        .route(
            "/partner-integrations",
            get(dashboard::alliance::partner_integrations::page)
                .post(dashboard::alliance::partner_integrations::add),
        )
        .route(
            "/partner-integrations/{partner_integration_id}",
            put(dashboard::alliance::partner_integrations::update)
                .delete(dashboard::alliance::partner_integrations::delete),
        )
        .route(
            "/settings/update",
            put(dashboard::alliance::settings::update),
        )
        .route_layer(check_selected_alliance_permission(
            AlliancePermission::SettingsWrite,
        ));

    // Alliance taxonomy management endpoints
    let taxonomy_management = Router::new()
        .route(
            "/event-categories/add",
            post(dashboard::alliance::event_categories::add),
        )
        .route(
            "/event-categories/{event_category_id}/delete",
            delete(dashboard::alliance::event_categories::delete),
        )
        .route(
            "/event-categories/{event_category_id}/update",
            put(dashboard::alliance::event_categories::update),
        )
        .route(
            "/group-categories/add",
            post(dashboard::alliance::group_categories::add),
        )
        .route(
            "/group-categories/{group_category_id}/delete",
            delete(dashboard::alliance::group_categories::delete),
        )
        .route(
            "/group-categories/{group_category_id}/update",
            put(dashboard::alliance::group_categories::update),
        )
        .route("/regions/add", post(dashboard::alliance::regions::add))
        .route(
            "/regions/{region_id}/delete",
            delete(dashboard::alliance::regions::delete),
        )
        .route(
            "/regions/{region_id}/update",
            put(dashboard::alliance::regions::update),
        )
        .route_layer(check_selected_alliance_permission(
            AlliancePermission::TaxonomyWrite,
        ));

    // Alliance team management endpoints
    let team_management = Router::new()
        .route("/team/add", post(dashboard::alliance::team::add))
        .route(
            "/team/{user_id}/delete",
            delete(dashboard::alliance::team::delete),
        )
        .route(
            "/team/{user_id}/role",
            put(dashboard::alliance::team::update_role),
        )
        .route("/users/search", get(common::search_user))
        .route_layer(check_selected_alliance_permission(
            AlliancePermission::TeamWrite,
        ));

    // Setup router
    Router::new()
        .route(
            "/",
            get(dashboard::alliance::home::page).route_layer(check_alliance_dashboard_permission()),
        )
        .merge(dashboard_read)
        .merge(platform_management)
        .merge(groups_management)
        .merge(gtm_management)
        .merge(landscape_management)
        .merge(settings_management)
        .merge(taxonomy_management)
        .merge(team_management)
        .route(
            "/{alliance_id}/select",
            put(dashboard::alliance::select_alliance)
                .route_layer(check_path_alliance_permission(AlliancePermission::Read)),
        )
}

/// Sets up the group dashboard router and its routes.
#[allow(clippy::too_many_lines)]
pub(super) fn setup_group_dashboard_router(state: &State) -> Router<State> {
    // Setup authorization middleware helpers
    let check_selected_alliance_permission = |permission| {
        middleware::from_fn_with_state(
            (state.db.clone(), permission),
            auth::user_has_selected_alliance_permission,
        )
    };
    let check_path_group_permission = |permission| {
        middleware::from_fn_with_state(
            (state.db.clone(), permission),
            auth::user_has_path_group_permission,
        )
    };
    let check_selected_group_permission = |permission| {
        middleware::from_fn_with_state(
            (state.db.clone(), permission),
            auth::user_has_selected_group_permission,
        )
    };

    // Setup permission-bucket subrouters

    // Read-only group dashboard endpoints
    let dashboard_read = Router::new()
        .route("/", get(dashboard::group::home::page))
        .route("/accelerator", get(dashboard::group::accelerator::page))
        .route("/analytics", get(dashboard::group::analytics::page))
        .route(
            "/coffee-meet",
            get(dashboard::group::coffee_meet::list_page),
        )
        .route("/cohosts", get(dashboard::group::cohosts::list_page))
        .route(
            "/check-in/{event_id}/qr-code",
            get(dashboard::group::attendees::generate_check_in_qr_code),
        )
        .route("/events", get(dashboard::group::events::list_page))
        .route("/distribution", get(dashboard::group::distribution::page))
        .route(
            "/distribution.csv",
            get(dashboard::group::distribution::download_csv),
        )
        .route("/rolling-cfs", get(dashboard::group::rolling_cfs::page))
        .route("/integrations", get(dashboard::group::integrations::page))
        .route("/events/add", get(dashboard::group::events::add_page))
        .route(
            "/events/{event_id}/analytics",
            get(dashboard::group::event_analytics::page),
        )
        .route(
            "/events/{event_id}/attendees",
            get(dashboard::group::attendees::list_page),
        )
        .route(
            "/events/{event_id}/attendees.csv",
            get(dashboard::group::attendees::download_csv),
        )
        .route(
            "/events/{event_id}/attendees-with-answers.csv",
            get(dashboard::group::attendees::download_csv_with_answers),
        )
        .route(
            "/events/{event_id}/invitation-requests",
            get(dashboard::group::invitation_requests::list_page),
        )
        .route(
            "/events/{event_id}/details",
            get(dashboard::group::events::details),
        )
        .route(
            "/events/{event_id}/growth",
            get(dashboard::group::events::growth_page),
        )
        .route(
            "/events/{event_id}/growth.csv",
            get(dashboard::group::events::download_growth_csv),
        )
        .route(
            "/events/{event_id}/surveys",
            get(dashboard::group::events::surveys_page),
        )
        .route(
            "/events/{event_id}/surveys.csv",
            get(dashboard::group::events::download_surveys_csv),
        )
        .route(
            "/events/{event_id}/sponsor-report",
            get(dashboard::group::events::sponsor_report_preview),
        )
        .route(
            "/events/{event_id}/submissions",
            get(dashboard::group::submissions::list_page),
        )
        .route(
            "/events/{event_id}/submissions.csv",
            get(dashboard::group::submissions::download_csv),
        )
        .route(
            "/events/{event_id}",
            get(dashboard::group::events::event_page),
        )
        .route(
            "/events/{event_id}/update",
            get(dashboard::group::events::update_page),
        )
        .route(
            "/events/{event_id}/waitlist",
            get(dashboard::group::waitlist::list_page),
        )
        .route("/logs", get(dashboard::group::logs::list_page))
        .route("/members", get(dashboard::group::members::list_page))
        .route("/refunds", get(dashboard::group::refunds::list_page))
        .route(
            "/book-exchange",
            get(dashboard::group::book_exchange::list_page),
        )
        .route("/spotlights", get(dashboard::group::spotlights::list_page))
        .route(
            "/settings/update",
            get(dashboard::group::settings::update_page),
        )
        .route("/gtm", get(dashboard::group::gtm::list_page))
        .route("/gtm/{lead_id}", get(dashboard::group::gtm::detail_page))
        .route("/sponsors", get(dashboard::group::sponsors::list_page))
        .route("/sponsors/add", get(dashboard::group::sponsors::add_page))
        .route(
            "/sponsors/{group_sponsor_id}/update",
            get(dashboard::group::sponsors::update_page),
        )
        .route("/store", get(dashboard::group::store::list_page))
        .route("/team", get(dashboard::group::team::list_page))
        .route_layer(check_selected_group_permission(GroupPermission::Read));

    // Group check-in management endpoints
    let check_ins_management = Router::new()
        .route("/check-in", get(dashboard::group::check_in::list_page))
        .route(
            "/events/{event_id}/attendees/{user_id}/check-in",
            post(dashboard::group::attendees::manual_check_in),
        )
        .route(
            "/events/{event_id}/check-ins/scan",
            post(dashboard::group::check_in::scan),
        )
        .route_layer(check_selected_group_permission(
            GroupPermission::CheckInsWrite,
        ));

    // Group events management endpoints
    let events_management = Router::new()
        .route("/integrations", put(dashboard::group::integrations::update))
        .route(
            "/integrations/run",
            post(dashboard::group::integrations::run),
        )
        .route(
            "/integrations/items/{item_id}/approve",
            post(dashboard::group::integrations::approve_item),
        )
        .route(
            "/integrations/items/{item_id}/reject",
            post(dashboard::group::integrations::reject_item),
        )
        .route(
            "/integrations/sources",
            post(dashboard::group::integrations::add_source),
        )
        .route(
            "/integrations/sources/import",
            post(dashboard::group::integrations::add_sources),
        )
        .route(
            "/integrations/sources/{source_id}",
            delete(dashboard::group::integrations::delete_source),
        )
        .route(
            "/accelerator/applications/{application_id}",
            put(dashboard::group::accelerator::review_application),
        )
        .route(
            "/accelerator/applications/{application_id}/accept",
            post(dashboard::group::accelerator::accept_application),
        )
        .route(
            "/accelerator/cohorts",
            post(dashboard::group::accelerator::add_cohort),
        )
        .route(
            "/accelerator/programs",
            post(dashboard::group::accelerator::add_program),
        )
        .route(
            "/accelerator/weekly-updates/{weekly_update_id}",
            put(dashboard::group::accelerator::review_weekly_update),
        )
        .route(
            "/accelerator/weeks",
            post(dashboard::group::accelerator::add_week),
        )
        .route("/events/add", post(dashboard::group::events::add))
        .route(
            "/rolling-cfs",
            put(dashboard::group::rolling_cfs::update_config),
        )
        .route(
            "/rolling-cfs/submissions/{submission_id}",
            put(dashboard::group::rolling_cfs::update_submission),
        )
        .route(
            "/rolling-cfs/submissions/{submission_id}/assignments",
            post(dashboard::group::rolling_cfs::assign_submission),
        )
        .route("/events/preview", post(dashboard::group::events::preview))
        .route(
            "/events/{event_id}/cohosts",
            get(dashboard::group::cohosts::event_page).post(dashboard::group::cohosts::request),
        )
        .route(
            "/events/{event_id}/cohosts/{event_cohost_id}/revoke",
            put(dashboard::group::cohosts::revoke),
        )
        .route(
            "/cohosts/{event_cohost_id}/accept",
            put(dashboard::group::cohosts::accept),
        )
        .route(
            "/cohosts/{event_cohost_id}/reject",
            put(dashboard::group::cohosts::reject),
        )
        .route(
            "/events/{event_id}/attendees/invite",
            post(dashboard::group::attendees::invite_event_attendee),
        )
        .route(
            "/events/{event_id}/attendees/{user_id}/attendance",
            delete(dashboard::group::attendees::cancel_event_attendee_attendance),
        )
        .route(
            "/events/{event_id}/attendees/{user_id}/external-payment/confirm",
            put(dashboard::group::attendees::confirm_external_event_purchase),
        )
        .route(
            "/events/{event_id}/attendees/{user_id}/invitation/cancel",
            put(dashboard::group::attendees::cancel_event_attendee_invitation),
        )
        .route(
            "/events/{event_id}/attendees/{user_id}/invitation-request/accept",
            put(dashboard::group::attendees::accept_invitation_request),
        )
        .route(
            "/events/{event_id}/attendees/{user_id}/invitation-request/reject",
            put(dashboard::group::attendees::reject_invitation_request),
        )
        .route(
            "/events/{event_id}/attendees/{user_id}/refund/approve",
            put(dashboard::group::attendees::approve_refund_request),
        )
        .route(
            "/events/{event_id}/attendees/{user_id}/refund/reject",
            put(dashboard::group::attendees::reject_refund_request),
        )
        .route(
            "/refunds/{event_purchase_id}/approve",
            put(dashboard::group::attendees::approve_refund_by_purchase),
        )
        .route(
            "/refunds/{event_purchase_id}/reject",
            put(dashboard::group::attendees::reject_refund_by_purchase),
        )
        .route(
            "/refunds/{event_purchase_id}/retry",
            put(dashboard::group::attendees::retry_refund),
        )
        .route(
            "/refunds/recovery",
            put(dashboard::group::refunds::complete_refund_recovery),
        )
        .route(
            "/events/{event_id}/cancel",
            put(dashboard::group::events::cancel),
        )
        .route(
            "/events/{event_id}/delete",
            delete(dashboard::group::events::delete),
        )
        .route(
            "/events/{event_id}/meeting/retry",
            put(dashboard::group::events::retry_meeting_sync),
        )
        .route(
            "/events/{event_id}/sessions/{session_id}/meeting/retry",
            put(dashboard::group::events::retry_session_meeting_sync),
        )
        .route(
            "/events/{event_id}/publish",
            put(dashboard::group::events::publish),
        )
        .route(
            "/events/{event_id}/defaults",
            put(dashboard::group::events::set_group_defaults),
        )
        .route(
            "/events/{event_id}/finance-entries",
            post(dashboard::group::events::add_finance_entry),
        )
        .route(
            "/events/{event_id}/finance-entries/{entry_id}",
            delete(dashboard::group::events::delete_finance_entry),
        )
        .route(
            "/events/{event_id}/sponsors/{group_sponsor_id}/engagement",
            put(dashboard::group::events::update_sponsor_engagement),
        )
        .route(
            "/events/{event_id}/sponsor-report/share",
            post(dashboard::group::events::create_sponsor_report_share)
                .delete(dashboard::group::events::revoke_sponsor_report_share),
        )
        .route(
            "/events/{event_id}/submissions/email",
            post(dashboard::group::submissions::send_email),
        )
        .route(
            "/events/{event_id}/submissions/{cfs_submission_id}/prep-email",
            post(dashboard::group::submissions::send_prep_email),
        )
        .route(
            "/events/{event_id}/submissions/{cfs_submission_id}",
            put(dashboard::group::submissions::update),
        )
        .route(
            "/events/{event_id}/speakers/sync",
            post(dashboard::group::events::sync_approved_speakers),
        )
        .route(
            "/events/{event_id}/unpublish",
            put(dashboard::group::events::unpublish),
        )
        .route(
            "/events/{event_id}/update",
            put(dashboard::group::events::update),
        )
        .route(
            "/events/{event_id}/custom-domain",
            get(dashboard::group::custom_domains::event_card)
                .post(dashboard::group::custom_domains::set_event)
                .delete(dashboard::group::custom_domains::remove_event),
        )
        .route(
            "/events/{event_id}/custom-domain/verify",
            post(dashboard::group::custom_domains::verify_event),
        )
        .route(
            "/notifications/{event_id}",
            post(dashboard::group::attendees::send_event_custom_notification),
        )
        .route(
            "/notifications/{event_id}/scheduled",
            post(dashboard::group::attendees::schedule_event_custom_notification),
        )
        .route(
            "/notifications/{event_id}/scheduled/{scheduled_email_id}",
            put(dashboard::group::attendees::update_scheduled_event_custom_notification)
                .delete(dashboard::group::attendees::cancel_scheduled_event_custom_notification),
        )
        .route("/users/search", get(common::search_user))
        .route_layer(check_selected_group_permission(
            GroupPermission::EventsWrite,
        ));

    // Moving an event changes ownership between alliance groups and therefore
    // requires alliance-level group management, not group-local event access.
    let event_move_management = Router::new()
        .route(
            "/events/{event_id}/move-targets",
            get(dashboard::group::events::move_targets),
        )
        .route(
            "/events/{event_id}/move",
            put(dashboard::group::events::move_to_group),
        )
        .route_layer(check_selected_group_permission(
            GroupPermission::EventsWrite,
        ))
        .route_layer(check_selected_alliance_permission(
            AlliancePermission::GroupsWrite,
        ));

    // Group inbox endpoints
    let inbox_management = Router::new()
        .route("/inbox", get(dashboard::group::inbox::list_page))
        .route(
            "/inbox/{inbox_conversation_id}",
            get(dashboard::group::inbox::conversation_page),
        )
        .route(
            "/inbox/{inbox_conversation_id}/close",
            put(dashboard::group::inbox::close),
        )
        .route(
            "/inbox/{inbox_conversation_id}/mark-spam",
            put(dashboard::group::inbox::mark_spam),
        )
        .route(
            "/inbox/{inbox_conversation_id}/replies",
            post(dashboard::group::inbox::reply),
        )
        .route(
            "/inbox/{inbox_conversation_id}/unmark-spam",
            put(dashboard::group::inbox::unmark_spam),
        )
        .route_layer(check_selected_group_permission(GroupPermission::InboxWrite));

    // Group member management endpoints
    let members_management = Router::new()
        .route("/members.csv", get(dashboard::group::members::download_csv))
        .route(
            "/members/requests/{user_id}/approve",
            post(dashboard::group::members::approve_join_request),
        )
        .route(
            "/members/requests/{user_id}/reject",
            post(dashboard::group::members::reject_join_request),
        )
        .route(
            "/members/phone-requests/{user_id}/approve",
            post(dashboard::group::members::approve_phone_request),
        )
        .route(
            "/members/{user_id}/delete",
            delete(dashboard::group::members::delete),
        )
        .route(
            "/members/{user_id}/phone-requests",
            post(dashboard::group::members::request_phone),
        )
        .route(
            "/members/{user_id}/linkedin-blocklist",
            post(dashboard::group::members::block_linkedin),
        )
        .route(
            "/notifications",
            post(dashboard::group::members::send_group_custom_notification),
        )
        .route("/spotlights", post(dashboard::group::spotlights::add))
        .route(
            "/spotlights/{spotlight_id}",
            put(dashboard::group::spotlights::update).delete(dashboard::group::spotlights::delete),
        )
        .route_layer(check_selected_group_permission(
            GroupPermission::MembersWrite,
        ));

    // Group project management endpoints
    let projects_management = Router::new()
        .route(
            "/projects",
            get(dashboard::group::projects::page).post(dashboard::group::projects::create),
        )
        .route(
            "/projects/{project_id}/members",
            post(dashboard::group::projects::invite_member),
        )
        .route_layer(check_selected_group_permission(
            GroupPermission::ProjectsWrite,
        ));

    // Group settings management endpoints
    let settings_management = Router::new()
        .route(
            "/analytics/report/public",
            put(dashboard::group::analytics::publish_report)
                .delete(dashboard::group::analytics::unpublish_report),
        )
        .route(
            "/intentional-dating",
            get(dashboard::group::intentional_dating::list_page),
        )
        .route(
            "/intentional-dating/introductions",
            post(dashboard::group::intentional_dating::add_intro),
        )
        .route("/settings/update", put(dashboard::group::settings::update))
        .route(
            "/custom-domain",
            get(dashboard::group::custom_domains::group_card)
                .post(dashboard::group::custom_domains::set_group)
                .delete(dashboard::group::custom_domains::remove_group),
        )
        .route(
            "/custom-domain/verify",
            post(dashboard::group::custom_domains::verify_group),
        )
        .route_layer(check_selected_group_permission(
            GroupPermission::SettingsWrite,
        ));

    // Group GTM management endpoints
    let gtm_management = Router::new()
        .route("/gtm/add", post(dashboard::group::gtm::add))
        .route("/gtm/packages", post(dashboard::group::gtm::add_package))
        .route("/gtm/agents/run", post(dashboard::group::gtm::run_agent))
        .route(
            "/gtm/{lead_id}",
            put(dashboard::group::gtm::update).delete(dashboard::group::gtm::delete),
        )
        .route(
            "/gtm/{lead_id}/transition",
            post(dashboard::group::gtm::transition),
        )
        .route(
            "/gtm/{lead_id}/agents/run",
            post(dashboard::group::gtm::run_lead_agent),
        )
        .route(
            "/gtm/drafts/{draft_id}/review",
            post(dashboard::group::gtm::review_draft),
        )
        .route(
            "/gtm/{lead_id}/contacts",
            post(dashboard::group::gtm::add_contact),
        )
        .route(
            "/gtm/{lead_id}/proposals",
            post(dashboard::group::gtm::add_proposal),
        )
        .route(
            "/gtm/{lead_id}/tasks",
            post(dashboard::group::gtm::add_task),
        )
        .route(
            "/gtm/{lead_id}/deliverables",
            post(dashboard::group::gtm::add_deliverable),
        )
        .route(
            "/gtm/{lead_id}/activities",
            post(dashboard::group::gtm::add_activity),
        )
        .route(
            "/gtm/tasks/{task_id}/state",
            post(dashboard::group::gtm::set_task_state),
        )
        .route(
            "/gtm/proposals/{proposal_id}/state",
            post(dashboard::group::gtm::set_proposal_state),
        )
        .route(
            "/gtm/deliverables/{deliverable_id}/state",
            post(dashboard::group::gtm::set_deliverable_state),
        )
        .route_layer(check_selected_group_permission(GroupPermission::GtmWrite));

    // Planning and manual execution only; no social provider APIs are called.
    let distribution_management = Router::new()
        .route(
            "/distribution/campaigns",
            post(dashboard::group::distribution::add_campaign),
        )
        .route(
            "/distribution/partners",
            post(dashboard::group::distribution::add_partner),
        )
        .route(
            "/distribution/links",
            post(dashboard::group::distribution::add_link),
        )
        .route(
            "/distribution/content",
            post(dashboard::group::distribution::add_content),
        )
        .route(
            "/distribution/content/{content_id}/state",
            put(dashboard::group::distribution::update_content_state),
        )
        .route(
            "/distribution/library",
            post(dashboard::group::distribution::add_library_item),
        )
        .route_layer(check_selected_group_permission(
            GroupPermission::DistributionWrite,
        ));

    // Group sponsor management endpoints
    let sponsors_management = Router::new()
        .route("/sponsors/add", post(dashboard::group::sponsors::add))
        .route(
            "/sponsors/{group_sponsor_id}/delete",
            delete(dashboard::group::sponsors::delete),
        )
        .route(
            "/sponsors/{group_sponsor_id}/featured",
            put(dashboard::group::sponsors::update_featured),
        )
        .route(
            "/sponsors/{group_sponsor_id}/update",
            put(dashboard::group::sponsors::update),
        )
        .route("/store", post(dashboard::group::store::add))
        .route(
            "/store/{group_store_item_id}",
            put(dashboard::group::store::update).delete(dashboard::group::store::delete),
        )
        .route_layer(check_selected_group_permission(
            GroupPermission::SponsorsWrite,
        ));

    // Group team management endpoints
    let team_management = Router::new()
        .route("/team/add", post(dashboard::group::team::add))
        .route(
            "/team/{user_id}/delete",
            delete(dashboard::group::team::delete),
        )
        .route(
            "/team/{user_id}/role",
            put(dashboard::group::team::update_role),
        )
        .route_layer(check_selected_group_permission(GroupPermission::TeamWrite));

    // Setup router
    Router::new()
        .merge(dashboard_read)
        .merge(check_ins_management)
        .merge(events_management)
        .merge(event_move_management)
        .merge(inbox_management)
        .merge(members_management)
        .merge(projects_management)
        .merge(gtm_management)
        .merge(distribution_management)
        .merge(settings_management)
        .merge(sponsors_management)
        .merge(team_management)
        .route(
            "/{group_id}/select",
            put(dashboard::group::select_group)
                .route_layer(check_path_group_permission(GroupPermission::Read)),
        )
        .route(
            "/alliance/{alliance_id}/select",
            put(dashboard::group::select_alliance),
        )
}

/// Sets up the user dashboard router and its routes.
pub(super) fn setup_user_dashboard_router() -> Router<State> {
    // Setup router
    Router::new()
        .route("/", get(dashboard::user::home::page))
        .route(
            "/affiliations",
            get(dashboard::user::affiliations::list_page).post(dashboard::user::affiliations::add),
        )
        .route(
            "/affiliations/{user_affiliation_id}",
            delete(dashboard::user::affiliations::delete),
        )
        .route(
            "/coffee-meet",
            get(dashboard::user::coffee_meet::list_page)
                .put(dashboard::user::coffee_meet::subscribe)
                .delete(dashboard::user::coffee_meet::unsubscribe),
        )
        .route("/check-in", get(dashboard::user::check_in::list_page))
        .route(
            "/check-in/{event_id}/qr-code",
            get(dashboard::user::check_in::qr_code),
        )
        .route("/events", get(dashboard::user::events::list_page))
        .route(
            "/events/{alliance_name}/{event_id}/attendance",
            delete(dashboard::user::events::cancel_attendance),
        )
        .route(
            "/events/{alliance_name}/{event_id}/registration-answers",
            put(dashboard::user::events::submit_registration_answers),
        )
        .route("/inbox", get(dashboard::user::inbox::list_page))
        .route(
            "/inbox/{inbox_conversation_id}",
            get(dashboard::user::inbox::conversation_page),
        )
        .route(
            "/inbox/{inbox_conversation_id}/messages",
            post(dashboard::user::inbox::send_message),
        )
        .route("/notifications", get(dashboard::user::notifications::page))
        .route(
            "/notifications/group-options",
            get(dashboard::user::notifications::group_options),
        )
        .route(
            "/notifications/muted-groups",
            get(dashboard::user::notifications::muted_groups),
        )
        .route(
            "/notifications/muted-groups/{group_id}",
            put(dashboard::user::notifications::mute_group)
                .delete(dashboard::user::notifications::unmute_group),
        )
        .route(
            "/notifications/preferences",
            put(dashboard::user::notifications::update_preferences),
        )
        .route("/invitations", get(dashboard::user::invitations::list_page))
        .route("/mentorship", get(dashboard::user::mentorship::list_page))
        .route(
            "/mock-interviews",
            get(dashboard::user::mock_interviews::list_page),
        )
        .route(
            "/mock-interviews/{match_id}/feedback",
            post(dashboard::user::mock_interviews::update_feedback),
        )
        .route(
            "/mock-interviews/{match_id}/schedule",
            post(dashboard::user::mock_interviews::update_schedule),
        )
        .route(
            "/invitations/alliance/{alliance_id}/accept",
            put(dashboard::user::invitations::accept_alliance_team_invitation),
        )
        .route(
            "/invitations/alliance/{alliance_id}/reject",
            put(dashboard::user::invitations::reject_alliance_team_invitation),
        )
        .route(
            "/invitations/event/{event_id}/accept",
            put(dashboard::user::invitations::accept_event_attendee_invitation),
        )
        .route(
            "/invitations/event/{event_id}/reject",
            put(dashboard::user::invitations::reject_event_attendee_invitation),
        )
        .route(
            "/invitations/cohost/{event_cohost_id}/accept",
            put(dashboard::user::invitations::accept_event_cohost_invitation),
        )
        .route(
            "/invitations/cohost/{event_cohost_id}/reject",
            put(dashboard::user::invitations::reject_event_cohost_invitation),
        )
        .route(
            "/invitations/group/{group_id}/accept",
            put(dashboard::user::invitations::accept_group_team_invitation),
        )
        .route(
            "/invitations/group/{group_id}/reject",
            put(dashboard::user::invitations::reject_group_team_invitation),
        )
        .route("/logs", get(dashboard::user::logs::list_page))
        .route(
            "/session-proposals",
            get(dashboard::user::session_proposals::list_page)
                .post(dashboard::user::session_proposals::add),
        )
        .route(
            "/session-proposals/{session_proposal_id}",
            put(dashboard::user::session_proposals::update)
                .delete(dashboard::user::session_proposals::delete),
        )
        .route(
            "/session-proposals/{session_proposal_id}/co-speaker-invitation/accept",
            put(dashboard::user::session_proposals::accept_co_speaker_invitation),
        )
        .route(
            "/session-proposals/{session_proposal_id}/co-speaker-invitation/reject",
            put(dashboard::user::session_proposals::reject_co_speaker_invitation),
        )
        .route("/submissions", get(dashboard::user::submissions::list_page))
        .route(
            "/submissions/{cfs_submission_id}/resubmit",
            put(dashboard::user::submissions::resubmit),
        )
        .route(
            "/submissions/{cfs_submission_id}/withdraw",
            put(dashboard::user::submissions::withdraw),
        )
        .route("/users/search", get(common::search_user))
}
