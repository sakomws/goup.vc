//! DB trait mock implementation for testing.

use std::collections::HashMap;

use anyhow::Result;
use async_trait::async_trait;
use mockall::mock;
use uuid::Uuid;

mock! {
    /// Mock `DB` struct for testing purposes, implementing the DB traits.
    pub DB {}

    #[async_trait]
    impl crate::DB for DB {
        async fn begin(&self) -> Result<crate::DynDBUnitOfWork>;
    }

    #[async_trait]
    impl crate::DBUnitOfWork for DB {
        async fn commit(self: Box<Self>) -> Result<()>;
        async fn rollback(self: Box<Self>) -> Result<()>;
    }

    #[async_trait]
    impl crate::accelerator::DBAccelerator for DB {
        async fn get_group_accelerator_dashboard(
            &self,
            group_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorDashboard>;
        async fn add_group_accelerator_program(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorProgramInput,
        ) -> Result<Uuid>;
        async fn add_group_accelerator_cohort(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorCohortInput,
        ) -> Result<Uuid>;
        async fn add_group_accelerator_week(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorWeekInput,
        ) -> Result<Uuid>;
        async fn submit_group_accelerator_application(
            &self,
            user_id: Uuid,
            group_id: Uuid,
            cohort_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorApplicationInput,
        ) -> Result<Uuid>;
        async fn review_group_accelerator_application(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            application_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorApplicationReviewInput,
        ) -> Result<()>;
        async fn accept_group_accelerator_application(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            application_id: Uuid,
        ) -> Result<Uuid>;
        async fn submit_group_accelerator_weekly_update(
            &self,
            user_id: Uuid,
            group_id: Uuid,
            week_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorWeeklyUpdateInput,
        ) -> Result<Uuid>;
        async fn review_group_accelerator_weekly_update(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            weekly_update_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::accelerator::AcceleratorWeeklyUpdateReviewInput,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::collaboration::DBCollaboration for DB {
        async fn get_group_collaboration_dashboard(
            &self,
            group_id: Uuid,
            actor_user_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::projects::CollaborationDashboard>;
        async fn create_collaboration_project(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::projects::CollaborationProjectInput,
        ) -> Result<Uuid>;
        async fn get_public_collaboration_project(
            &self,
            alliance_id: Uuid,
            group_slug: &str,
            project_slug: &str,
        ) -> Result<Option<ocg_templates_dashboard::dashboard::group::projects::PublicCollaborationProject>>;
        async fn invite_collaboration_project_member(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            project_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::projects::CollaborationInvitationInput,
        ) -> Result<Uuid>;
        async fn submit_collaboration_update(
            &self,
            user_id: Uuid,
            project_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::projects::CollaborationUpdateInput,
        ) -> Result<Uuid>;
        async fn book_collaboration_office_hour(
            &self,
            user_id: Uuid,
            session_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::projects::CollaborationBookingInput,
        ) -> Result<Uuid>;
    }

    #[async_trait]
    impl crate::auth::DBAuth for DB {
        async fn activate_pre_registered_user_email_password(
            &self,
            user_summary: &ocg_core::auth::UserSummary,
            verification: &crate::auth::EmailVerificationNotification,
        ) -> Result<Option<(ocg_core::auth::User, Uuid)>>;
        async fn activate_pre_registered_user_external_provider(
            &self,
            user_id: &Uuid,
            user_summary: &ocg_core::auth::UserSummary,
        ) -> Result<ocg_core::auth::User>;
        async fn create_session(
            &self,
            record: &axum_login::tower_sessions::session::Record,
        ) -> Result<()>;
        async fn create_api_token(
            &self,
            user_id: Uuid,
            token_hash: &str,
            token_prefix: &str,
            name: Option<String>,
            scopes: &[ocg_core::shared::ApiScope],
        ) -> Result<ocg_core::shared::ApiToken>;
        async fn add_mentorship_request(
            &self,
            requester_user_id: Uuid,
            mentor_username: &str,
            input: &ocg_templates_public::site::profile::MentorshipRequestInput,
        ) -> Result<ocg_templates_public::site::profile::MentorshipRequestRecord>;
        async fn add_coffee_meet_request(
            &self,
            requester_user_id: Uuid,
            recipient_username: &str,
            input: &ocg_templates_public::site::profile::CoffeeMeetRequestInput,
        ) -> Result<ocg_templates_public::site::profile::CoffeeMeetRequestRecord>;
        async fn delete_session(
            &self,
            session_id: &axum_login::tower_sessions::session::Id,
        ) -> Result<()>;
        async fn get_session(
            &self,
            session_id: &axum_login::tower_sessions::session::Id,
        ) -> Result<Option<axum_login::tower_sessions::session::Record>>;
        async fn get_user_by_email_for_external_auth(
            &self,
            email: &str,
        ) -> Result<Option<ocg_core::auth::User>>;
        async fn get_api_token_auth(
            &self,
            token_hash: &str,
        ) -> Result<Option<ocg_core::shared::ApiUser>>;
        async fn list_api_tokens(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_core::shared::ApiToken>>;
        async fn get_user_by_id(&self, user_id: &Uuid) -> Result<Option<ocg_core::auth::User>>;
        async fn get_user_by_username(
            &self,
            username: &str,
        ) -> Result<Option<ocg_core::auth::User>>;
        async fn get_public_user_profile_by_username(
            &self,
            username: &str,
        ) -> Result<Option<ocg_core::types::user::PublicUserProfile>>;
        async fn get_user_password(&self, user_id: &Uuid) -> Result<Option<String>>;
        async fn is_linkedin_subject_blocked(&self, linkedin_subject: &str) -> Result<bool>;
        async fn group_belongs_to_alliance(
            &self,
            alliance_id: &Uuid,
            group_id: &Uuid,
        ) -> Result<bool>;
        async fn sign_up_user(
            &self,
            user_summary: &ocg_core::auth::UserSummary,
            email_verified: bool,
            verification: Option<crate::auth::EmailVerificationNotification>,
        ) -> Result<(ocg_core::auth::User, Option<Uuid>)>;
        async fn revoke_api_token(
            &self,
            user_id: Uuid,
            api_token_id: Uuid,
        ) -> Result<()>;
        async fn update_session(
            &self,
            record: &axum_login::tower_sessions::session::Record,
        ) -> Result<()>;
        async fn update_user_details(
            &self,
            actor_user_id: &Uuid,
            user: &ocg_templates_common::auth::UserDetails,
        ) -> Result<()>;
        async fn update_user_password(
            &self,
            actor_user_id: &Uuid,
            new_password: &str,
        ) -> Result<()>;
        async fn update_user_provider(
            &self,
            user_id: &Uuid,
            provider: &ocg_core::types::user::UserProvider,
        ) -> Result<()>;
        async fn update_user_external_profile(
            &self,
            user_id: &Uuid,
            user_summary: &ocg_core::auth::UserSummary,
        ) -> Result<()>;
        async fn user_has_alliance_permission(
            &self,
            alliance_id: &Uuid,
            user_id: &Uuid,
            permission: ocg_core::types::permissions::AlliancePermission,
        ) -> Result<bool>;
        async fn user_has_group_permission(
            &self,
            alliance_id: &Uuid,
            group_id: &Uuid,
            user_id: &Uuid,
            permission: ocg_core::types::permissions::GroupPermission,
        ) -> Result<bool>;
        async fn verify_email(&self, code: &Uuid) -> Result<()>;
    }

    #[async_trait]
    impl crate::common::DBCommon for DB {
        async fn get_alliance_full(
            &self,
            alliance_id: Uuid,
        ) -> Result<ocg_core::types::alliance::AllianceFull>;
        async fn get_alliance_summary(
            &self,
            alliance_id: Uuid,
        ) -> Result<ocg_core::types::alliance::AllianceSummary>;
        async fn get_event_full(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
        )
            -> Result<ocg_core::types::event::EventFull>;
        async fn get_event_summary(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
        )
            -> Result<ocg_core::types::event::EventSummary>;
        async fn list_event_cfs_labels(&self, event_id: Uuid) -> Result<Vec<ocg_core::types::event::EventCfsLabel>>;
        async fn list_group_organizers(&self, group_id: Uuid) -> Result<Vec<ocg_core::types::user::User>>;
        async fn get_group_full(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
        )
            -> Result<ocg_core::types::group::GroupFull>;
        async fn get_group_summary(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
        )
            -> Result<ocg_core::types::group::GroupSummary>;
        async fn list_timezones(&self) -> Result<Vec<String>>;
        async fn list_utm_mediums(&self) -> Result<Vec<String>>;
        async fn get_worker_queue_health(&self) -> Result<ocg_core::types::workers::WorkerQueueHealth>;
        async fn search_events(
            &self,
            filters: &ocg_core::types::search::SearchEventsFilters,
        ) -> Result<crate::common::SearchEventsOutput>;
        async fn search_groups(
            &self,
            filters: &ocg_core::types::search::SearchGroupsFilters,
        ) -> Result<crate::common::SearchGroupsOutput>;
    }

    #[async_trait]
    impl crate::custom_domains::DBCustomDomains for DB {
        async fn get_custom_domain(
            &self,
            group_id: Uuid,
            event_id: Option<Uuid>,
        ) -> Result<Option<ocg_core::types::custom_domain::CustomDomain>>;
        async fn upsert_custom_domain(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_id: Uuid,
            event_id: Option<Uuid>,
            hostname: &str,
            verification_token: &str,
        ) -> Result<ocg_core::types::custom_domain::CustomDomain>;
        async fn mark_custom_domain_verified(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Option<Uuid>,
            custom_domain_id: Uuid,
            hostname: &str,
            verification_token: &str,
        ) -> Result<ocg_core::types::custom_domain::CustomDomain>;
        async fn delete_custom_domain(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Option<Uuid>,
        ) -> Result<()>;
        async fn resolve_active_custom_domain(
            &self,
            hostname: &str,
        ) -> Result<Option<ocg_core::types::custom_domain::CustomDomainTarget>>;
    }

    #[async_trait]
    impl crate::alliance::DBAlliance for DB {
        async fn get_alliance_id_by_name(&self, name: &str) -> Result<Option<Uuid>>;
        async fn get_alliance_name_by_id(&self, alliance_id: Uuid) -> Result<Option<String>>;
        async fn get_alliance_recently_added_groups(
            &self,
            alliance_id: Uuid,
        ) -> Result<Vec<ocg_core::types::group::GroupSummary>>;
        async fn get_alliance_site_stats(
            &self,
            alliance_id: Uuid,
        ) -> Result<ocg_templates_public::alliance::Stats>;
        async fn get_alliance_upcoming_events(
            &self,
            alliance_id: Uuid,
            event_kinds: Vec<ocg_core::types::event::EventKind>,
        ) -> Result<Vec<ocg_core::types::event::EventSummary>>;
        async fn is_alliance_group_member(
            &self,
            alliance_id: Uuid,
            user_id: Uuid,
        ) -> Result<bool>;
        async fn list_alliance_members(
            &self,
            alliance_id: Uuid,
            filters: &ocg_templates_public::alliance::AllianceMembersFilters,
        ) -> Result<ocg_templates_public::alliance::AllianceMembersOutput>;
        async fn list_alliance_members_for_export(
            &self,
            alliance_id: Uuid,
            filters: &ocg_templates_public::alliance::AllianceMembersFilters,
        ) -> Result<Vec<ocg_templates_public::alliance::AllianceMemberExport>>;
        async fn list_public_partner_integrations(
            &self,
            alliance_id: Uuid,
        ) -> Result<Vec<ocg_core::types::partner_integration::PartnerIntegration>>;
    }

    impl crate::dashboard::DBDashboard for DB {}

    #[async_trait]
    impl crate::dashboard::common::DBDashboardCommon for DB {
        async fn search_user(
            &self,
            query: &str,
        ) -> Result<Vec<crate::dashboard::common::User>>;
        async fn add_intentional_dating_intro(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_id: Uuid,
            first_user_id: Uuid,
            second_user_id: Uuid,
            admin_notes: Option<String>,
        ) -> Result<Uuid>;
        async fn list_intentional_dating_opt_ins(
            &self,
            alliance_id: Uuid,
            group_id: Option<Uuid>,
        ) -> Result<Vec<crate::dashboard::common::IntentionalDatingOptIn>>;
        async fn list_book_exchange_members(
            &self,
            alliance_id: Uuid,
            group_id: Option<Uuid>,
        ) -> Result<Vec<crate::dashboard::common::BookExchangeMember>>;
        async fn update_group(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_id: Uuid,
            group: &ocg_templates_dashboard::dashboard::alliance::groups::Group,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::dashboard::alliance::DBDashboardAlliance for DB {
        async fn activate_group(&self, actor_user_id: Uuid, alliance_id: Uuid, group_id: Uuid) -> Result<()>;
        async fn add_alliance_team_member(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            user_id: Uuid,
            role: &ocg_core::types::alliance::AllianceRole,
        ) -> Result<()>;
        async fn add_alliance(
            &self,
            actor_user_id: Uuid,
            alliance: &ocg_templates_dashboard::dashboard::alliance::create::AllianceCreate,
        ) -> Result<Uuid>;
        async fn add_event_category(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            event_category: &ocg_templates_dashboard::dashboard::alliance::event_categories::EventCategoryInput,
        ) -> Result<Uuid>;
        async fn add_group(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group: &ocg_templates_dashboard::dashboard::alliance::groups::Group,
        ) -> Result<Uuid>;
        async fn add_group_category(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_category: &ocg_templates_dashboard::dashboard::alliance::group_categories::GroupCategoryInput,
        ) -> Result<Uuid>;
        async fn add_region(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            region: &ocg_templates_dashboard::dashboard::alliance::regions::RegionInput,
        ) -> Result<Uuid>;
        async fn add_partner_integration(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            partner_integration: &ocg_templates_dashboard::dashboard::alliance::partner_integrations::PartnerIntegrationInput,
        ) -> Result<Uuid>;
        async fn deactivate_group(&self, actor_user_id: Uuid, alliance_id: Uuid, group_id: Uuid)
            -> Result<()>;
        async fn delete_alliance_team_member(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn delete_event_category(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            event_category_id: Uuid,
        ) -> Result<()>;
        async fn delete_group(&self, actor_user_id: Uuid, alliance_id: Uuid, group_id: Uuid) -> Result<()>;
        async fn delete_group_category(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_category_id: Uuid,
        ) -> Result<()>;
        async fn delete_region(&self, actor_user_id: Uuid, alliance_id: Uuid, region_id: Uuid) -> Result<()>;
        async fn delete_partner_integration(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            partner_integration_id: Uuid,
        ) -> Result<()>;
        async fn get_alliance_stats(
            &self,
            alliance_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::alliance::analytics::AllianceDashboardStats>;
        async fn list_alliance_audit_logs(
            &self,
            alliance_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::audit::AuditLogFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::audit::AuditLogsOutput>;
        async fn list_alliance_team_members(
            &self,
            alliance_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::alliance::team::AllianceTeamFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::alliance::team::AllianceTeamOutput>;
        async fn list_alliance_roles(
            &self,
        ) -> Result<Vec<ocg_core::types::alliance::AllianceRoleSummary>>;
        async fn list_group_categories(
            &self,
            alliance_id: Uuid,
        ) -> Result<Vec<ocg_core::types::group::GroupCategory>>;
        async fn list_regions(
            &self,
            alliance_id: Uuid,
        ) -> Result<Vec<ocg_core::types::group::GroupRegion>>;
        async fn list_partner_integrations(
            &self,
            alliance_id: Uuid,
        ) -> Result<Vec<ocg_core::types::partner_integration::PartnerIntegration>>;
        async fn list_user_alliances(
            &self,
            user_id: &Uuid,
        ) -> Result<Vec<ocg_core::types::alliance::AllianceSummary>>;
        async fn update_alliance(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            alliance: &ocg_templates_dashboard::dashboard::alliance::settings::AllianceUpdate,
        ) -> Result<()>;
        async fn update_alliance_report_public_enabled(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            enabled: bool,
        ) -> Result<()>;
        async fn update_alliance_team_member_role(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            user_id: Uuid,
            role: &ocg_core::types::alliance::AllianceRole,
        ) -> Result<()>;
        async fn update_event_category(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            event_category_id: Uuid,
            event_category: &ocg_templates_dashboard::dashboard::alliance::event_categories::EventCategoryInput,
        ) -> Result<()>;
        async fn update_partner_integration(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            partner_integration_id: Uuid,
            partner_integration: &ocg_templates_dashboard::dashboard::alliance::partner_integrations::PartnerIntegrationInput,
        ) -> Result<()>;
        async fn update_group_category(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_category_id: Uuid,
            group_category: &ocg_templates_dashboard::dashboard::alliance::group_categories::GroupCategoryInput,
        ) -> Result<()>;
        async fn update_region(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            region_id: Uuid,
            region: &ocg_templates_dashboard::dashboard::alliance::regions::RegionInput,
        ) -> Result<()>;
        async fn get_alliance_contact_recipients_summary(
            &self,
            alliance_id: Uuid,
            filters: &ocg_core::types::dashboard::alliance::contact::AllianceContactFilters,
        ) -> Result<
            ocg_core::types::dashboard::alliance::contact::AllianceContactRecipientsSummary,
        >;
        async fn list_alliance_contact_filter_options(
            &self,
            alliance_id: Uuid,
        ) -> Result<ocg_core::types::dashboard::alliance::contact::AllianceContactFilterOptions>;
    }

    #[async_trait]
    impl crate::dashboard::group::DBDashboardGroup for DB {
        async fn assign_group_cfs_submission(
            &self,
            reviewer_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            submission_id: Uuid,
        ) -> Result<Uuid>;
        async fn get_group_cfs_dashboard(
            &self,
            group_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::rolling_cfs::Config>;
        async fn list_group_cfs_assignment_events(
            &self,
            group_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::rolling_cfs::AssignmentEvent>>;
        async fn list_group_cfs_submissions(
            &self,
            group_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::rolling_cfs::Submission>>;
        async fn update_group_cfs(
            &self,
            group_id: Uuid,
            enabled: bool,
            description: Option<String>,
            labels: &[ocg_core::types::event::EventCfsLabel],
        ) -> Result<()>;
        async fn update_group_cfs_submission(
            &self,
            reviewer_id: Uuid,
            group_id: Uuid,
            submission_id: Uuid,
            submission: &ocg_templates_dashboard::dashboard::group::rolling_cfs::SubmissionUpdate,
        ) -> Result<()>;
        async fn accept_event_invitation_request(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn add_event(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event: &serde_json::Value,
            cfg_max_participants: &HashMap<ocg_core::shared::MeetingProvider, i32>,
        ) -> Result<Uuid>;
        async fn add_event_finance_entry(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            entry: &serde_json::Value,
        ) -> Result<Uuid>;
        async fn add_event_series(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            events: &[serde_json::Value],
            recurrence: &serde_json::Value,
            cfg_max_participants: &HashMap<ocg_core::shared::MeetingProvider, i32>,
        ) -> Result<Vec<Uuid>>;
        async fn add_group_sponsor(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            sponsor: &ocg_templates_dashboard::dashboard::group::sponsors::Sponsor,
        ) -> Result<Uuid>;
        async fn add_group_member_spotlight(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::spotlights::SpotlightInput,
        ) -> Result<Uuid>;
        async fn add_group_store_item(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::store::StoreItemInput,
        ) -> Result<Uuid>;
        async fn add_group_team_member(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
            role: &ocg_core::types::group::GroupRole,
        ) -> Result<()>;
        async fn approve_group_join_request(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn approve_group_member_phone_request(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            requester_user_id: Uuid,
        ) -> Result<()>;
        async fn cancel_event(&self, actor_user_id: Uuid, group_id: Uuid, event_id: Uuid) -> Result<()>;
        async fn cancel_event_attendee_attendance(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<ocg_core::types::event::EventLeaveOutcome>;
        async fn cancel_event_attendee_invitation(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn cancel_event_series_events(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_ids: &[Uuid],
        ) -> Result<()>;
        async fn check_in_attendee_by_code(
            &self,
            actor_user_id: Uuid,
            check_in_code: Uuid,
            alliance_id: Uuid,
            event_id: Uuid,
            group_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::check_in::CheckInScanResult>;
        async fn block_group_member_linkedin(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn delete_event(&self, actor_user_id: Uuid, group_id: Uuid, event_id: Uuid) -> Result<()>;
        async fn delete_event_finance_entry(
            &self,
            group_id: Uuid,
            event_id: Uuid,
            event_finance_entry_id: Uuid,
        ) -> Result<()>;
        async fn delete_event_series_events(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_ids: &[Uuid],
        ) -> Result<()>;
        async fn delete_group_member(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn delete_group_member_spotlight(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            group_member_spotlight_id: Uuid,
        ) -> Result<()>;
        async fn delete_group_store_item(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            group_store_item_id: Uuid,
        ) -> Result<()>;
        async fn delete_group_sponsor(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            group_sponsor_id: Uuid,
        ) -> Result<()>;
        async fn delete_group_team_member(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn get_cfs_submission_prep_email_context(
            &self,
            group_id: Uuid,
            event_id: Uuid,
            cfs_submission_id: Uuid,
        ) -> Result<Option<ocg_templates_dashboard::dashboard::group::submissions::CfsSubmissionPrepEmailContext>>;
        async fn get_cfs_submission_notification_data(
            &self,
            event_id: Uuid,
            cfs_submission_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::submissions::CfsSubmissionNotificationData>;
        async fn get_event_analytics(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Option<ocg_core::types::dashboard::group::event_analytics::EventAnalytics>>;
        async fn get_group_payment_recipient(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
        ) -> Result<Option<ocg_core::types::payments::GroupPaymentRecipient>>;
        async fn get_event_growth(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<ocg_core::types::event::EventGrowth>;
        async fn get_public_event_sponsor_report(
            &self,
            token: Uuid,
        ) -> Result<Option<ocg_core::types::event::EventSponsorReport>>;
        async fn create_event_sponsor_report_share(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Uuid>;
        async fn revoke_event_sponsor_report_share(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<()>;
        async fn get_group_event_defaults(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
        ) -> Result<Option<serde_json::Value>>;
        async fn get_group_event_integration(
            &self,
            group_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::integrations::IntegrationPage>;
        async fn update_group_event_integration(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            enabled: bool,
            city: &str,
            timezone: &str,
        ) -> Result<()>;
        async fn add_group_event_integration_source(
            &self,
            group_id: Uuid,
            url: &str,
        ) -> Result<Uuid>;
        async fn add_group_event_integration_sources(
            &self,
            group_id: Uuid,
            urls: &[String],
        ) -> Result<usize>;
        async fn delete_group_event_integration_source(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            source_id: Uuid,
        ) -> Result<()>;
        async fn approve_group_event_discovery_item(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            item_id: Uuid,
        ) -> Result<()>;
        async fn reject_group_event_discovery_item(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            item_id: Uuid,
        ) -> Result<()>;
        async fn get_group_sponsor(
            &self,
            group_id: Uuid,
            group_sponsor_id: Uuid,
        ) -> Result<ocg_core::types::group::GroupSponsor>;
        async fn get_group_stats(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::analytics::GroupDashboardStats>;
        async fn get_group_utm_settings(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
        ) -> Result<ocg_core::types::utm::GroupUtmSettings>;
        async fn group_has_event(&self, group_id: Uuid, event_id: Uuid) -> Result<bool>;
        async fn update_group_report_public_enabled(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_id: Uuid,
            enabled: bool,
        ) -> Result<()>;
        async fn invite_event_attendee(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            user_id: Option<Uuid>,
            email: Option<String>,
        ) -> Result<Uuid>;
        async fn request_event_cohost(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            cohost_group_id: Uuid,
            message: Option<String>,
        ) -> Result<Uuid>;
        async fn claim_event_cohost_invitation_recipients(
            &self,
            event_cohost_id: Uuid,
        ) -> Result<Vec<Uuid>>;
        async fn get_event_cohost_notification_data(
            &self,
            event_cohost_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::cohosts::EventCohostNotificationData>;
        async fn decide_event_cohost(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_cohost_id: Uuid,
            approve: bool,
        ) -> Result<()>;
        async fn revoke_event_cohost(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_cohost_id: Uuid,
        ) -> Result<()>;
        async fn list_cfs_submission_statuses_for_review(
            &self,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::events::CfsSubmissionStatus>>;
        async fn list_group_audit_logs(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::audit::AuditLogFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::audit::AuditLogsOutput>;
        async fn list_event_attendees_ids(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<Uuid>>;
        async fn list_event_cohost_candidates(
            &self,
            actor_user_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::cohosts::EventCohostCandidate>>;
        async fn list_event_cohost_requests(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::cohosts::EventCohostRequest>>;
        async fn list_event_categories(
            &self,
            alliance_id: Uuid,
        ) -> Result<Vec<ocg_core::types::event::EventCategory>>;
        async fn list_event_approved_cfs_submissions(
            &self,
            event_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::events::ApprovedSubmissionSummary>>;
        async fn list_event_cfs_submissions(
            &self,
            event_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::submissions::CfsSubmissionsFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::submissions::CfsSubmissionsOutput>;
        async fn list_event_kinds(&self)
            -> Result<Vec<ocg_core::types::event::EventKindSummary>>;
        async fn list_event_series_event_ids(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<Uuid>>;
        async fn list_event_series_publishable_event_ids(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<Uuid>>;
        async fn list_event_waitlist_ids(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<Uuid>>;
        async fn list_group_events(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::events::EventsListFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::events::GroupEvents>;
        async fn list_group_check_in_events(
            &self,
            group_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::check_in::GroupCheckInEvent>>;
        async fn list_group_event_cohost_inbox(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::cohosts::EventCohostInvitation>>;
        async fn list_group_members(
            &self,
            group_id: Uuid,
            viewer_user_id: Uuid,
            can_manage_members: bool,
            filters: &ocg_templates_dashboard::dashboard::group::members::GroupMembersFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::members::GroupMembersOutput>;
        async fn list_group_coffee_meet_subscribers(
            &self,
            group_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::coffee_meet::CoffeeMeetSubscriber>>;
        async fn list_group_join_requests(
            &self,
            group_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::members::GroupJoinRequest>>;
        async fn list_group_member_spotlights(
            &self,
            group_id: Uuid,
            include_unpublished: bool,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::spotlights::GroupMemberSpotlight>>;
        async fn list_group_store_items(
            &self,
            group_id: Uuid,
            include_inactive: bool,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::store::GroupStoreItem>>;
        async fn list_group_members_ids(
            &self,
            group_id: Uuid,
        ) -> Result<Vec<Uuid>>;
        async fn list_group_roles(&self)
            -> Result<Vec<ocg_core::types::group::GroupRoleSummary>>;
        async fn list_group_sponsors(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::sponsors::GroupSponsorsFilters,
            full_list: bool,
        ) -> Result<ocg_templates_dashboard::dashboard::group::sponsors::GroupSponsorsOutput>;
        async fn list_group_team_members(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::team::GroupTeamFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::team::GroupTeamOutput>;
        async fn list_group_team_members_ids(
            &self,
            group_id: Uuid,
        ) -> Result<Vec<Uuid>>;
        async fn list_group_parent_options(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
        ) -> Result<Vec<ocg_core::types::group::GroupParentOption>>;
        async fn move_event(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            target_group_id: Uuid,
        ) -> Result<()>;
        async fn list_group_move_targets(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_id: Uuid,
        ) -> Result<Vec<ocg_core::types::group::GroupParentOption>>;
        async fn list_payment_currency_codes(&self) -> Result<Vec<String>>;
        async fn list_session_kinds(&self)
            -> Result<Vec<ocg_core::types::event::SessionKindSummary>>;
        async fn list_user_groups(
            &self,
            user_id: &Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::group::home::UserGroupsByAlliance>>;
        async fn manual_check_in_event(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn publish_event(
            &self,
            actor_user_id: Uuid,
            configured_provider: Option<ocg_core::types::payments::PaymentProvider>,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<()>;
        async fn publish_event_series_events(
            &self,
            actor_user_id: Uuid,
            configured_provider: Option<ocg_core::types::payments::PaymentProvider>,
            group_id: Uuid,
            event_ids: &[Uuid],
        ) -> Result<()>;
        async fn reject_event_invitation_request(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn request_group_member_phone(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            recipient_user_id: Uuid,
        ) -> Result<()>;
        async fn reject_group_join_request(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn resolve_event_cfs_email_recipient_ids(
            &self,
            group_id: Uuid,
            event_id: Uuid,
            audience: &str,
        ) -> Result<Vec<Uuid>>;
        async fn resolve_event_custom_notification_recipient_ids(
            &self,
            group_id: Uuid,
            event_id: Uuid,
            recipient_scope: &str,
            requested_user_ids: Option<Vec<Uuid>>,
        ) -> Result<Vec<Uuid>>;
        async fn retry_event_meeting_sync(
            &self,
            group_id: Uuid,
            event_id: Uuid,
            session_id: Option<Uuid>,
        ) -> Result<()>;
        async fn search_event_attendees(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::attendees::SearchEventAttendeesFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::attendees::AttendeesOutput>;
        async fn search_event_invitation_requests(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::invitation_requests::InvitationRequestsFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::invitation_requests::InvitationRequestsOutput>;
        async fn search_event_waitlist(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::waitlist::WaitlistFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::waitlist::WaitlistOutput>;
        async fn sync_event_approved_speakers(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::group::events::SyncApprovedSpeakersOutput>;
        async fn unpublish_event(&self, actor_user_id: Uuid, group_id: Uuid, event_id: Uuid)
            -> Result<()>;
        async fn unpublish_event_series_events(&self, actor_user_id: Uuid, group_id: Uuid, event_ids: &[Uuid])
            -> Result<()>;
        async fn update_event(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            event: &serde_json::Value,
            cfg_max_participants: &HashMap<ocg_core::shared::MeetingProvider, i32>,
        ) -> Result<Vec<Uuid>>;
        async fn send_cfs_submission_prep_email(
            &self,
            created_by: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            cfs_submission_id: Uuid,
            step: &str,
            template_data: &serde_json::Value,
            subject: &str,
            body: &str,
        ) -> Result<()>;
        async fn update_cfs_submission(
            &self,
            reviewer_id: Uuid,
            event_id: Uuid,
            cfs_submission_id: Uuid,
            submission: &ocg_templates_dashboard::dashboard::group::submissions::CfsSubmissionUpdate,
        ) -> Result<bool>;
        async fn update_group_sponsor(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            group_sponsor_id: Uuid,
            sponsor: &ocg_templates_dashboard::dashboard::group::sponsors::Sponsor,
        ) -> Result<()>;
        async fn update_group_member_spotlight(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            group_member_spotlight_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::spotlights::SpotlightInput,
        ) -> Result<()>;
        async fn update_group_store_item(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            group_store_item_id: Uuid,
            input: &ocg_templates_dashboard::dashboard::group::store::StoreItemInput,
        ) -> Result<()>;
        async fn update_group_event_defaults(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_defaults: Option<serde_json::Value>,
        ) -> Result<()>;
        async fn update_event_sponsor_manual_engagement(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            group_sponsor_id: Uuid,
            input: &serde_json::Value,
        ) -> Result<()>;
        async fn update_group_sponsor_featured(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            group_sponsor_id: Uuid,
            featured: bool,
        ) -> Result<()>;
        async fn update_group_team_member_role(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
            role: &ocg_core::types::group::GroupRole,
        ) -> Result<()>;
        async fn list_group_refunds(
            &self,
            group_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::group::refunds::RefundsFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::group::refunds::RefundsOutput>;
    }

    #[async_trait]
    impl crate::dashboard::user::DBDashboardUser for DB {
        async fn accept_alliance_team_invitation(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
        ) -> Result<()>;
        async fn accept_event_attendee_invitation(
            &self,
            actor_user_id: Uuid,
            event_id: Uuid,
        ) -> Result<Uuid>;
        async fn accept_group_team_invitation(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
        ) -> Result<()>;
        async fn accept_session_proposal_co_speaker_invitation(
            &self,
            actor_user_id: Uuid,
            session_proposal_id: Uuid,
        ) -> Result<()>;
        async fn decide_user_event_cohost(
            &self,
            actor_user_id: Uuid,
            event_cohost_id: Uuid,
            approve: bool,
        ) -> Result<()>;
        async fn count_user_pending_invitations(&self, user_id: Uuid) -> Result<i64>;
        async fn add_session_proposal(
            &self,
            actor_user_id: Uuid,
            session_proposal: &ocg_templates_dashboard::dashboard::user::session_proposals::SessionProposalInput,
        ) -> Result<Uuid>;
        async fn add_user_affiliation(
            &self,
            actor_user_id: Uuid,
            affiliation: &ocg_templates_dashboard::dashboard::user::affiliations::UserAffiliationForm,
        ) -> Result<()>;
        async fn delete_session_proposal(
            &self,
            actor_user_id: Uuid,
            session_proposal_id: Uuid,
        ) -> Result<()>;
        async fn delete_user_affiliation(
            &self,
            actor_user_id: Uuid,
            user_affiliation_id: Uuid,
        ) -> Result<()>;
        async fn list_landscape_entry_options(
            &self,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::user::affiliations::LandscapeEntryOption>>;
        async fn list_user_affiliations(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::user::affiliations::UserAffiliation>>;
        async fn list_user_event_cohost_invitations(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::user::invitations::EventCohostInvitation>>;
        async fn reject_alliance_team_invitation(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
        ) -> Result<()>;
        async fn reject_event_attendee_invitation(
            &self,
            actor_user_id: Uuid,
            event_id: Uuid,
        ) -> Result<()>;
        async fn reject_group_team_invitation(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
        ) -> Result<()>;
        async fn get_session_proposal_co_speaker_user_id(
            &self,
            user_id: Uuid,
            session_proposal_id: Uuid,
        ) -> Result<Option<crate::dashboard::user::SessionProposalCoSpeakerUser>>;
        async fn get_user_check_in_code(
            &self,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<Option<Uuid>>;
        async fn list_session_proposal_levels(
            &self,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::user::session_proposals::SessionProposalLevel>>;
        async fn list_user_audit_logs(
            &self,
            actor_user_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::audit::AuditLogFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::audit::AuditLogsOutput>;
        async fn list_user_cfs_submissions(
            &self,
            user_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::user::submissions::CfsSubmissionsFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::user::submissions::CfsSubmissionsOutput>;
        async fn list_user_check_in_events(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::user::check_in::UserCheckInEvent>>;
        async fn list_user_alliance_team_invitations(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<
            ocg_templates_dashboard::dashboard::user::invitations::AllianceTeamInvitation,
        >>;
        async fn list_user_event_invitations(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<
            ocg_templates_dashboard::dashboard::user::invitations::EventInvitation,
        >>;
        async fn list_user_events(
            &self,
            user_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::user::events::UserEventsFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::user::events::UserEventsOutput>;
        async fn list_user_group_team_invitations(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<
            ocg_templates_dashboard::dashboard::user::invitations::GroupTeamInvitation,
        >>;
        async fn list_user_coffee_meet_subscriptions(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_templates_dashboard::dashboard::user::coffee_meet::CoffeeMeetSubscription>>;
        async fn list_user_mentorship_requests(
            &self,
            user_id: Uuid,
        ) -> Result<ocg_templates_dashboard::dashboard::user::mentorship::ListPage>;
        async fn list_user_pending_session_proposal_co_speaker_invitations(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<
            ocg_templates_dashboard::dashboard::user::session_proposals::PendingCoSpeakerInvitation,
        >>;
        async fn list_user_session_proposals(
            &self,
            user_id: Uuid,
            filters: &ocg_templates_dashboard::dashboard::user::session_proposals::SessionProposalsFilters,
        ) -> Result<ocg_templates_dashboard::dashboard::user::session_proposals::SessionProposalsOutput>;
        async fn reject_session_proposal_co_speaker_invitation(
            &self,
            actor_user_id: Uuid,
            session_proposal_id: Uuid,
        ) -> Result<()>;
        async fn resubmit_cfs_submission(
            &self,
            actor_user_id: Uuid,
            cfs_submission_id: Uuid,
        ) -> Result<()>;
        async fn get_user_notification_preferences(
            &self,
            user_id: Uuid,
        ) -> Result<ocg_core::types::dashboard::user::notifications::NotificationPreferences>;
        async fn list_user_notification_group_options(
            &self,
            user_id: Uuid,
        ) -> Result<
            Vec<ocg_core::types::dashboard::user::notifications::NotificationGroupOption>,
        >;
        async fn mute_user_group_notifications(
            &self,
            user_id: Uuid,
            group_id: Uuid,
        ) -> Result<()>;
        async fn submit_event_registration_answers(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            event_id: Uuid,
            registration_answers: &ocg_core::types::questionnaire::QuestionnaireAnswers,
        ) -> Result<bool>;
        async fn upsert_coffee_meet_subscription(
            &self,
            actor_user_id: Uuid,
            subscription: &ocg_templates_dashboard::dashboard::user::coffee_meet::CoffeeMeetSubscriptionForm,
        ) -> Result<()>;
        async fn unsubscribe_coffee_meet(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
        ) -> Result<()>;
        async fn unmute_user_group_notifications(
            &self,
            user_id: Uuid,
            group_id: Uuid,
        ) -> Result<()>;
        async fn update_session_proposal(
            &self,
            actor_user_id: Uuid,
            session_proposal_id: Uuid,
            session_proposal: &ocg_templates_dashboard::dashboard::user::session_proposals::SessionProposalInput,
        ) -> Result<()>;
        async fn update_user_notification_preferences(
            &self,
            user_id: Uuid,
            input: &ocg_core::types::dashboard::user::notifications::NotificationPreferencesInput,
        ) -> Result<()>;
        async fn withdraw_cfs_submission(
            &self,
            actor_user_id: Uuid,
            cfs_submission_id: Uuid,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::event::DBEvent for DB {
        async fn add_cfs_submission(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
            session_proposal_id: Uuid,
            label_ids: &[Uuid],
        ) -> Result<Uuid>;
        async fn attend_event(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
            registration_answers: Option<ocg_core::types::questionnaire::QuestionnaireAnswers>,
        ) -> Result<ocg_core::types::event::EventAttendanceStatus>;
        async fn check_in_event(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
            bypass_window: bool,
        ) -> Result<()>;
        async fn capture_event_registration_attribution(
            &self,
            event_id: Uuid,
            user_id: Uuid,
            attribution: &ocg_core::types::event::EventRegistrationAttribution,
        ) -> Result<()>;
        async fn record_event_sponsor_engagement(
            &self,
            event_id: Uuid,
            group_sponsor_id: Uuid,
            metric: &str,
            session_nonce: Uuid,
        ) -> Result<bool>;
        async fn ensure_event_is_active(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
        ) -> Result<()>;
        async fn get_event_full_by_slug(
            &self,
            alliance_id: Uuid,
            group_slug: &str,
            event_slug: &str,
        ) -> Result<Option<ocg_core::types::event::EventFull>>;
        async fn get_event_registration_questions(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<ocg_core::types::questionnaire::QuestionnaireQuestion>>;
        async fn get_event_summary_by_id(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
        ) -> Result<ocg_core::types::event::EventSummary>;
        async fn get_event_utm_allowlist(
            &self,
            event_id: Uuid,
        ) -> Result<Option<ocg_core::types::utm::EventUtmAllowlist>>;
        async fn get_event_attendance(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<ocg_core::types::event::EventAttendanceInfo>;
        async fn get_event_group_id(&self, event_id: Uuid) -> Result<Option<Uuid>>;
        async fn is_event_check_in_window_open(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
        ) -> Result<bool>;
        async fn leave_event(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<ocg_core::types::event::EventLeaveOutcome>;
        async fn list_user_session_proposals_for_cfs_event(
            &self,
            user_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<ocg_templates_public::event::SessionProposal>>;
    }

    #[async_trait]
    impl crate::activity_tracker::DBActivityTracker for DB {
        async fn update_alliance_views(&self, data: Vec<(Uuid, String, u32)>) -> Result<()>;
        async fn update_event_views(&self, data: Vec<(Uuid, String, u32)>) -> Result<()>;
        async fn update_event_views_utm(
            &self,
            data: Vec<(Uuid, String, String, String, String, u32)>,
        ) -> Result<()>;
        async fn update_group_views(&self, data: Vec<(Uuid, String, u32)>) -> Result<()>;
    }

    #[async_trait]
    impl crate::group::DBGroup for DB {
        async fn add_group_cfs_submission(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
            session_proposal_id: Uuid,
            label_ids: &[Uuid],
        ) -> Result<Uuid>;
        async fn get_group_cfs(
            &self,
            alliance_id: Uuid,
            group_slug: &str,
        ) -> Result<Option<ocg_core::types::group::GroupRollingCfs>>;
        async fn list_user_session_proposals_for_group_cfs(
            &self,
            user_id: Uuid,
            group_id: Uuid,
        ) -> Result<Vec<ocg_templates_public::event::SessionProposal>>;
        async fn get_group_full_by_slug(
            &self,
            alliance_id: Uuid,
            group_slug: &str,
        ) -> Result<Option<ocg_core::types::group::GroupFull>>;
        async fn get_group_past_events(
            &self,
            alliance_id: Uuid,
            group_slug: &str,
            event_kinds: Vec<ocg_core::types::event::EventKind>,
            limit: i32,
        ) -> Result<Vec<ocg_core::types::event::EventSummary>>;
        async fn get_group_upcoming_events(
            &self,
            alliance_id: Uuid,
            group_slug: &str,
            event_kinds: Vec<ocg_core::types::event::EventKind>,
            limit: i32,
        ) -> Result<Vec<ocg_core::types::event::EventSummary>>;
        async fn is_group_member(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<bool>;
        async fn get_group_membership_status(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<Option<ocg_core::types::group::GroupMembershipStatus>>;
        async fn join_group(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<ocg_core::types::group::GroupJoinOutcome>;
        async fn leave_group(
            &self,
            alliance_id: Uuid,
            group_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::images::DBImages for DB {
        async fn get_image(
            &self,
            file_name: &str,
        ) -> Result<Option<ocg_core::shared::Image>>;
        async fn is_open_graph_image(
            &self,
            file_name: &str,
        ) -> Result<bool>;
        async fn save_image(
            &self,
            user_id: Uuid,
            file_name: &str,
            data: &[u8],
            content_type: &str,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::jobs::DBJobs for DB {
        async fn search_jobs(
            &self,
            filters: &ocg_core::types::jobs::JobsFilters,
        ) -> Result<ocg_core::types::jobs::JobsOutput>;
        async fn get_job_by_slug(
            &self,
            slug: &str,
            viewer_user_id: Option<Uuid>,
        ) -> Result<ocg_core::types::jobs::JobFull>;
        async fn list_user_jobs(
            &self,
            user_id: Uuid,
            filters: &ocg_core::types::jobs::DashboardJobsFilters,
        ) -> Result<ocg_core::types::jobs::DashboardJobsOutput>;
        async fn add_job(
            &self,
            user_id: Uuid,
            input: &ocg_core::types::jobs::JobInput,
        ) -> Result<Uuid>;
        async fn update_job(
            &self,
            user_id: Uuid,
            job_id: Uuid,
            input: &ocg_core::types::jobs::JobInput,
        ) -> Result<()>;
        async fn delete_job(
            &self,
            user_id: Uuid,
            job_id: Uuid,
        ) -> Result<()>;
        async fn update_job_published(
            &self,
            user_id: Uuid,
            job_id: Uuid,
            published: bool,
        ) -> Result<()>;
        async fn add_job_application(
            &self,
            user_id: Uuid,
            job_id: Uuid,
            input: &ocg_core::types::jobs::JobApplicationInput,
        ) -> Result<()>;
        async fn get_job_discovery(
            &self,
            user_id: Uuid,
        ) -> Result<ocg_core::types::jobs::JobDiscoveryDashboard>;
        async fn update_job_discovery(&self, user_id: Uuid, enabled: bool) -> Result<()>;
        async fn add_job_discovery_source(&self, user_id: Uuid, url: &str) -> Result<Uuid>;
        async fn add_job_discovery_sources(
            &self,
            user_id: Uuid,
            urls: &[String],
        ) -> Result<usize>;
        async fn delete_job_discovery_source(
            &self,
            user_id: Uuid,
            source_id: Uuid,
        ) -> Result<()>;
        async fn approve_job_discovery_item(&self, user_id: Uuid, item_id: Uuid) -> Result<()>;
        async fn reject_job_discovery_item(&self, user_id: Uuid, item_id: Uuid) -> Result<()>;
    }

    #[async_trait]
    impl crate::opportunities::DBOpportunities for DB {
        async fn search_opportunities(
            &self,
            filters: &ocg_core::types::opportunities::OpportunityFilters,
        ) -> Result<ocg_core::types::opportunities::OpportunitiesOutput>;
        async fn get_opportunity(
            &self,
            source_kind: &str,
            source_id: Uuid,
            include_members_only: bool,
        ) -> Result<Option<ocg_core::types::opportunities::OpportunitySummary>>;
        async fn list_user_opportunities(
            &self,
            user_id: Uuid,
            filters: &ocg_core::types::opportunities::DashboardOpportunityFilters,
        ) -> Result<ocg_core::types::opportunities::OpportunitiesOutput>;
        async fn add_opportunity(
            &self,
            user_id: Uuid,
            input: &ocg_core::types::opportunities::OpportunityInput,
        ) -> Result<Uuid>;
        async fn update_opportunity(
            &self,
            user_id: Uuid,
            opportunity_id: Uuid,
            input: &ocg_core::types::opportunities::OpportunityInput,
        ) -> Result<()>;
        async fn delete_opportunity(
            &self,
            user_id: Uuid,
            opportunity_id: Uuid,
        ) -> Result<()>;
        async fn update_opportunity_published(
            &self,
            user_id: Uuid,
            opportunity_id: Uuid,
            published: bool,
        ) -> Result<()>;
        async fn list_opportunity_saved_searches(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_core::types::opportunities::OpportunitySavedSearch>>;
        async fn upsert_opportunity_saved_search(
            &self,
            user_id: Uuid,
            saved_search_id: Option<Uuid>,
            input: &ocg_core::types::opportunities::OpportunitySavedSearchInput,
        ) -> Result<Uuid>;
        async fn activate_opportunity_saved_search(
            &self,
            user_id: Uuid,
            saved_search_id: Uuid,
        ) -> Result<()>;
        async fn delete_opportunity_saved_search(
            &self,
            user_id: Uuid,
            saved_search_id: Uuid,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::mock_interviews::DBMockInterviews for DB {
        async fn get_mock_interview_dashboard(
            &self,
            filters: &ocg_core::types::mock_interviews::MockInterviewFilters,
        ) -> Result<ocg_core::types::mock_interviews::MockInterviewDashboard>;
        async fn list_user_mock_interview_matches(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_core::types::mock_interviews::UserMockInterviewMatch>>;
        async fn list_user_mock_interview_requests(
            &self,
            user_id: Uuid,
        ) -> Result<Vec<ocg_core::types::mock_interviews::MockInterviewRequest>>;
        async fn add_mock_interview_request(
            &self,
            user_id: Uuid,
            input: &ocg_core::types::mock_interviews::MockInterviewRequestInput,
        ) -> Result<Uuid>;
        async fn request_group_mock_interviewer(
            &self,
            requester_user_id: Uuid,
            alliance_id: Uuid,
            group_id: Uuid,
            interviewer_user_id: Uuid,
        ) -> Result<Option<Uuid>>;
        async fn upsert_mock_interview_match(
            &self,
            actor_user_id: Uuid,
            request_id: Uuid,
            input: &ocg_core::types::mock_interviews::MockInterviewMatchInput,
        ) -> Result<Uuid>;
        async fn get_mock_interview_match_notification_context(
            &self,
            match_id: Uuid,
        ) -> Result<Option<ocg_core::types::mock_interviews::MockInterviewMatchNotificationContext>>;
        async fn update_mock_interview_feedback(
            &self,
            actor_user_id: Uuid,
            match_id: Uuid,
            input: &ocg_core::types::mock_interviews::MockInterviewFeedbackInput,
        ) -> Result<bool>;
        async fn update_user_mock_interview_feedback(
            &self,
            actor_user_id: Uuid,
            match_id: Uuid,
            input: &ocg_core::types::mock_interviews::MockInterviewParticipantFeedbackInput,
        ) -> Result<bool>;
        async fn update_user_mock_interview_schedule(
            &self,
            actor_user_id: Uuid,
            match_id: Uuid,
            input: &ocg_core::types::mock_interviews::MockInterviewParticipantScheduleInput,
        ) -> Result<bool>;
    }

    #[async_trait]
    impl crate::gtm::DBGtm for DB {
        async fn list_gtm_leads(
            &self,
            alliance_id: Uuid,
            filters: &ocg_core::types::gtm::GtmLeadFilters,
        ) -> Result<ocg_core::types::gtm::GtmLeadList>;
        async fn get_gtm_lead(
            &self,
            alliance_id: Uuid,
            gtm_lead_id: Uuid,
        ) -> Result<Option<ocg_core::types::gtm::GtmLead>>;
        async fn add_gtm_lead(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            input: &ocg_core::types::gtm::GtmLeadInput,
        ) -> Result<Uuid>;
        async fn update_gtm_lead(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            gtm_lead_id: Uuid,
            input: &serde_json::Value,
        ) -> Result<()>;
        async fn delete_gtm_lead(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            gtm_lead_id: Uuid,
            group_id: Option<Uuid>,
        ) -> Result<()>;
        async fn transition_gtm_lead(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            gtm_lead_id: Uuid,
            stage: &str,
            human: bool,
            details: &serde_json::Value,
        ) -> Result<()>;
        async fn add_gtm_agent_draft(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            input: &serde_json::Value,
        ) -> Result<Uuid>;
        async fn list_gtm_agent_drafts(
            &self,
            alliance_id: Uuid,
            filters: &serde_json::Value,
        ) -> Result<ocg_core::types::gtm::GtmAgentDraftList>;
        async fn review_gtm_agent_draft(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            draft_id: Uuid,
            input: &serde_json::Value,
        ) -> Result<ocg_core::types::gtm::GtmReviewDraftResult>;
        async fn suggest_gtm_lead_candidates(
            &self,
            alliance_id: Uuid,
            group_id: Option<Uuid>,
            limit: i32,
        ) -> Result<ocg_core::types::gtm::GtmLeadCandidates>;
        async fn list_gtm_sponsor_packages(
            &self,
            alliance_id: Uuid,
            group_id: Option<Uuid>,
        ) -> Result<ocg_core::types::gtm::GtmSponsorPackages>;
        async fn list_due_gtm_tasks(
            &self,
            alliance_id: Uuid,
            group_id: Option<Uuid>,
        ) -> Result<ocg_core::types::gtm::GtmDueTasks>;
        async fn add_gtm_campaign_record(
            &self,
            function: &'static str,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            lead_id: Option<Uuid>,
            input: &serde_json::Value,
        ) -> Result<Uuid>;
        async fn set_gtm_campaign_state(
            &self,
            function: &'static str,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            group_id: Option<Uuid>,
            record_id: Uuid,
            state: &str,
        ) -> Result<()>;
        async fn add_gtm_lead_activity(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            lead_id: Uuid,
            kind: &str,
            body: &str,
        ) -> Result<Uuid>;
    }

    #[async_trait]
    impl crate::landscape::DBLandscape for DB {
        async fn search_landscape_entries(
            &self,
            filters: &ocg_core::types::landscape::LandscapeFilters,
        ) -> Result<ocg_core::types::landscape::LandscapeOutput>;
        async fn list_alliance_landscape_entries(
            &self,
            alliance_id: Uuid,
            filters: &ocg_core::types::landscape::DashboardLandscapeFilters,
        ) -> Result<ocg_core::types::landscape::LandscapeOutput>;
        async fn list_alliance_landscape_entries_for_export(
            &self,
            alliance_id: Uuid,
            filters: &ocg_core::types::landscape::DashboardLandscapeFilters,
        ) -> Result<ocg_core::types::landscape::LandscapeOutput>;
        async fn add_landscape_entry(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            input: &ocg_core::types::landscape::LandscapeEntryInput,
        ) -> Result<Uuid>;
        async fn update_landscape_entry(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            entry_id: Uuid,
            input: &ocg_core::types::landscape::LandscapeEntryInput,
        ) -> Result<()>;
        async fn delete_landscape_entry(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            entry_id: Uuid,
        ) -> Result<()>;
        async fn update_landscape_entry_published(
            &self,
            actor_user_id: Uuid,
            alliance_id: Uuid,
            entry_id: Uuid,
            published: bool,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::meetings::DBMeetings for DB {
        async fn add_meeting(
            &self,
            meeting: &ocg_core::shared::Meeting,
        ) -> Result<()>;
        async fn append_meeting_recording_url(
            &self,
            provider: ocg_core::shared::MeetingProvider,
            provider_meeting_id: &str,
            recording_url: &str,
        ) -> Result<()>;
        async fn claim_google_meet_recording_for_publish(
            &self,
            publish_delay: std::time::Duration,
            retry_delay: std::time::Duration,
        ) -> Result<Option<crate::meetings::GoogleMeetRecordingPublishCandidate>>;
        async fn assign_zoom_host_user(
            &self,
            meeting: &ocg_core::shared::Meeting,
            pool_users: &[String],
            max_simultaneous_meetings_per_user: i32,
            starts_at: chrono::DateTime<chrono::Utc>,
            ends_at: chrono::DateTime<chrono::Utc>,
        ) -> Result<Option<String>>;
        async fn claim_meeting_for_auto_end(
            &self,
        ) -> Result<Option<crate::meetings::MeetingAutoEndCandidate>>;
        async fn claim_meeting_out_of_sync(
            &self,
        ) -> Result<Option<ocg_core::shared::Meeting>>;
        async fn delete_meeting(
            &self,
            meeting: &ocg_core::shared::Meeting,
        ) -> Result<()>;
        async fn mark_stale_meeting_auto_end_checks_unknown(
            &self,
            timeout: std::time::Duration,
        ) -> Result<usize>;
        async fn mark_stale_google_meet_recording_publish_claims_unknown(
            &self,
            timeout: std::time::Duration,
        ) -> Result<usize>;
        async fn mark_stale_meeting_syncs_unknown(
            &self,
            timeout: std::time::Duration,
        ) -> Result<usize>;
        async fn mark_google_meet_recording_published(
            &self,
            candidate: &crate::meetings::GoogleMeetRecordingPublishCandidate,
            drive_file_id: &str,
            youtube_url: &str,
        ) -> Result<()>;
        async fn release_meeting_auto_end_check_claim(
            &self,
            candidate: &crate::meetings::MeetingAutoEndCandidate,
        ) -> Result<()>;
        async fn release_google_meet_recording_publish_claim(
            &self,
            candidate: &crate::meetings::GoogleMeetRecordingPublishCandidate,
            error: &str,
        ) -> Result<()>;
        async fn release_meeting_sync_claim(
            &self,
            meeting: &ocg_core::shared::Meeting,
        ) -> Result<()>;
        async fn set_meeting_auto_end_check_outcome(
            &self,
            candidate: &crate::meetings::MeetingAutoEndCandidate,
            outcome: ocg_core::shared::MeetingAutoEndCheckOutcome,
        ) -> Result<()>;
        async fn set_meeting_error(
            &self,
            meeting: &ocg_core::shared::Meeting,
            error: &str,
        ) -> Result<()>;
        async fn update_meeting(
            &self,
            meeting: &ocg_core::shared::Meeting,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::notifications::DBNotifications for DB {
        async fn cancel_scheduled_event_attendee_email(
            &self,
            scheduled_email_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<()>;
        async fn enqueue_due_event_reminders(
            &self,
            base_url: &str,
        ) -> Result<usize>;
        async fn enqueue_due_event_survey_notifications(
            &self,
            base_url: &str,
        ) -> Result<usize>;
        async fn enqueue_due_coffee_meet_suggestions(
            &self,
            base_url: &str,
        ) -> Result<usize>;
        async fn enqueue_due_distribution_content_reminders(
            &self,
            base_url: &str,
        ) -> Result<usize>;
        async fn enqueue_due_opportunity_digests(
            &self,
            base_url: &str,
        ) -> Result<usize>;
        async fn enqueue_due_scheduled_event_attendee_emails(&self) -> Result<usize>;
        async fn enqueue_notification(
            &self,
            notification: &ocg_core::shared::NewNotification,
        ) -> Result<()>;
        async fn enqueue_tracked_alliance_custom_notification(
            &self,
            input: &crate::notifications::AllianceCustomNotificationEnqueue,
        ) -> Result<usize>;
        async fn enqueue_tracked_custom_notification(
            &self,
            notification: &ocg_core::shared::NewNotification,
            tracking: crate::notifications::CustomNotificationTracking,
        ) -> Result<()>;
        async fn get_notification_attachment(
            &self,
            attachment_id: Uuid
        ) -> Result<ocg_core::shared::Attachment>;
        async fn list_scheduled_event_attendee_emails(
            &self,
            group_id: Uuid,
            event_id: Uuid,
        ) -> Result<Vec<crate::notifications::ScheduledEventAttendeeEmail>>;
        async fn claim_pending_notification(
            &self,
        ) -> Result<Option<ocg_core::shared::Notification>>;
        async fn mark_stale_processing_notifications_unknown(
            &self,
            timeout: std::time::Duration,
        ) -> Result<usize>;
        async fn requeue_notification(
            &self,
            notification: &ocg_core::shared::Notification,
            error: &str,
            base_retry_after: std::time::Duration,
            max_retry_after: std::time::Duration,
            max_delivery_attempts: usize,
        ) -> Result<()>;
        async fn schedule_event_attendee_email(
            &self,
            email: &crate::notifications::NewScheduledEventAttendeeEmail,
        ) -> Result<Uuid>;
        async fn update_scheduled_event_attendee_email(
            &self,
            scheduled_email_id: Uuid,
            email: &crate::notifications::NewScheduledEventAttendeeEmail,
        ) -> Result<()>;
        async fn update_notification(
            &self,
            notification: &ocg_core::shared::Notification,
            error: Option<String>,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::inbox::DBInbox for DB {
        async fn add_inbox_group_reply(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            inbox_conversation_id: Uuid,
            body: &str,
        ) -> Result<crate::inbox::PostedInboxMessage>;
        async fn add_inbox_user_message(
            &self,
            actor_user_id: Uuid,
            inbox_conversation_id: Uuid,
            body: &str,
        ) -> Result<crate::inbox::PostedInboxMessage>;
        async fn close_inbox_conversation(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            inbox_conversation_id: Uuid,
        ) -> Result<()>;
        async fn count_group_open_inbox_conversations(&self, group_id: Uuid) -> Result<usize>;
        async fn get_group_inbox_conversation(
            &self,
            group_id: Uuid,
            inbox_conversation_id: Uuid,
        ) -> Result<Option<ocg_core::types::inbox::InboxConversation>>;
        async fn get_inbox_contact_context(
            &self,
            community_id: Uuid,
            event_id: Uuid,
            user_id: Option<Uuid>,
        ) -> Result<Option<ocg_core::types::inbox::InboxContactContext>>;
        async fn get_user_inbox_conversation(
            &self,
            user_id: Uuid,
            inbox_conversation_id: Uuid,
        ) -> Result<Option<ocg_core::types::inbox::InboxConversation>>;
        async fn list_group_inbox_conversations(
            &self,
            group_id: Uuid,
            filters: &ocg_core::types::inbox::InboxConversationsFilters,
        ) -> Result<ocg_core::types::inbox::InboxConversationsOutput>;
        async fn list_inbox_recipient_ids(&self, group_id: Uuid) -> Result<Vec<Uuid>>;
        async fn list_user_inbox_conversations(
            &self,
            user_id: Uuid,
            filters: &ocg_core::types::inbox::InboxConversationsFilters,
        ) -> Result<ocg_core::types::inbox::InboxConversationsOutput>;
        async fn mark_inbox_conversation_as_spam(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            inbox_conversation_id: Uuid,
        ) -> Result<()>;
        async fn start_inbox_conversation(
            &self,
            actor_user_id: Uuid,
            community_id: Uuid,
            event_id: Uuid,
            body: &str,
        ) -> Result<crate::inbox::StartInboxConversationResult>;
        async fn unmark_inbox_conversation_as_spam(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            inbox_conversation_id: Uuid,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::payments::DBPayments for DB {
        async fn attach_checkout_session_to_event_purchase(
            &self,
            event_purchase_id: Uuid,
            provider: ocg_core::types::payments::PaymentProvider,
            checkout_session: &ocg_core::shared::CheckoutSession,
        ) -> Result<()>;
        async fn cancel_event_checkout(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<()>;
        async fn claim_payment_job(
            &self,
            kind: ocg_core::types::payments::PaymentJobKind,
            provider: ocg_core::types::payments::PaymentProvider,
        ) -> Result<Option<crate::payments::ClaimedPaymentJob>>;
        async fn complete_event_purchase_refund_recovery(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_purchase_refund_id: Uuid,
            recovery_reference: String,
            recovery_note: String,
            notification_template_data: Option<serde_json::Value>,
        ) -> Result<()>;
        async fn complete_free_event_purchase(
            &self,
            event_purchase_id: Uuid,
        ) -> Result<crate::payments::CompletedEventPurchase>;
        async fn complete_external_event_purchase(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
            details: Option<String>,
        ) -> Result<crate::payments::CompletedEventPurchase>;
        async fn expire_event_purchase_for_checkout_session(
            &self,
            provider: ocg_core::types::payments::PaymentProvider,
            provider_session_id: &str,
        ) -> Result<()>;
        async fn finalize_event_purchase_refund(
            &self,
            event_purchase_refund_id: Uuid,
            claim_id: Uuid,
            notification_template_data: serde_json::Value,
        ) -> Result<()>;
        async fn get_event_purchase_refund(
            &self,
            event_purchase_id: Uuid,
        ) -> Result<crate::payments::EventPurchaseRefund>;
        async fn get_event_purchase_refund_recovery_context(
            &self,
            group_id: Uuid,
            event_purchase_id: Uuid,
        ) -> Result<crate::payments::EventPurchaseRefundRecoveryContext>;
        async fn get_event_purchase_id_for_refund(
            &self,
            group_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
        ) -> Result<Uuid>;
        async fn get_event_purchase_summary(
            &self,
            event_purchase_id: Uuid,
        ) -> Result<ocg_core::types::payments::EventPurchaseSummary>;
        async fn prepare_event_checkout_purchase(
            &self,
            alliance_id: Uuid,
            input: &crate::payments::PrepareEventCheckoutPurchaseInput,
        ) -> Result<ocg_core::types::payments::PreparedEventCheckout>;
        async fn queue_event_refund_request_approval(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_purchase_id: Uuid,
            review_note: Option<String>,
        ) -> Result<()>;
        async fn reconcile_event_purchase_for_checkout_session(
            &self,
            provider: ocg_core::types::payments::PaymentProvider,
            provider_session_id: &str,
            provider_payment_reference: Option<String>,
        ) -> Result<crate::payments::ReconcileEventPurchaseResult>;
        async fn record_event_purchase_refund_pending(
            &self,
            event_purchase_refund_id: Uuid,
            expected_idempotency_key: String,
            provider_refund_id: String,
            expected_claim_id: Option<Uuid>,
        ) -> Result<crate::payments::EventPurchaseRefund>;
        async fn record_payment_job_failure(
            &self,
            payment_job_id: Uuid,
            claim_id: Uuid,
            failure_message: String,
        ) -> Result<()>;
        async fn record_event_purchase_refund_succeeded(
            &self,
            event_purchase_refund_id: Uuid,
            expected_idempotency_key: String,
            provider_refund_id: String,
            expected_claim_id: Option<Uuid>,
        ) -> Result<crate::payments::EventPurchaseRefund>;
        async fn record_event_purchase_refund_terminal_failed(
            &self,
            event_purchase_refund_id: Uuid,
            expected_idempotency_key: String,
            provider_refund_id: String,
            failure_message: String,
            expected_claim_id: Option<Uuid>,
        ) -> Result<()>;
        async fn reject_event_refund_request(
            &self,
            actor_user_id: Uuid,
            group_id: Uuid,
            event_purchase_id: Uuid,
            review_note: Option<String>,
        ) -> Result<crate::payments::CompletedEventPurchase>;
        async fn request_event_refund(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            user_id: Uuid,
            requested_reason: Option<String>,
            notification_template_data: serde_json::Value,
        ) -> Result<()>;
        async fn requeue_event_purchase_refund(
            &self,
            group_id: Uuid,
            event_purchase_id: Uuid,
        ) -> Result<()>;
        async fn requeue_stale_payment_job_claims(&self) -> Result<i32>;
    }

    #[async_trait]
    impl crate::distribution::DBDistribution for DB {
        async fn get_distribution_dashboard(
            &self,
            group_id: Uuid,
        ) -> Result<ocg_core::types::distribution::DistributionDashboard>;
        async fn add_distribution_campaign(
            &self,
            actor: Uuid,
            group_id: Uuid,
            input: &ocg_core::types::distribution::CampaignInput,
        ) -> Result<Uuid>;
        async fn add_distribution_partner(
            &self,
            group_id: Uuid,
            input: &ocg_core::types::distribution::PartnerInput,
        ) -> Result<Uuid>;
        async fn add_distribution_link(
            &self,
            group_id: Uuid,
            input: &ocg_core::types::distribution::LinkInput,
        ) -> Result<Uuid>;
        async fn add_distribution_content(
            &self,
            group_id: Uuid,
            input: &ocg_core::types::distribution::ContentInput,
        ) -> Result<Uuid>;
        async fn add_distribution_library_item(
            &self,
            group_id: Uuid,
            input: &ocg_core::types::distribution::LibraryInput,
        ) -> Result<Uuid>;
        async fn update_distribution_content_state(
            &self,
            group_id: Uuid,
            content_id: Uuid,
            state: &str,
        ) -> Result<()>;
        async fn resolve_distribution_link(
            &self,
            code: &str,
            fingerprint_hash: &str,
        ) -> Result<Option<ocg_core::types::distribution::ResolvedDistributionLink>>;
    }

    #[async_trait]
    impl crate::site::DBSite for DB {
        async fn get_filters_options(
            &self,
            alliance_name: Option<String>,
            entity: Option<ocg_templates_public::site::explore::Entity>,
        ) -> Result<ocg_templates_public::site::explore::FiltersOptions>;
        async fn get_site_home_stats(&self) -> Result<ocg_core::types::site::SiteHomeStats>;
        async fn get_site_recently_added_groups(
            &self,
        ) -> Result<Vec<ocg_core::types::group::GroupSummary>>;
        async fn get_site_onboarding_email_template(
            &self,
        ) -> Result<ocg_templates_dashboard::dashboard::alliance::email_templates::SiteOnboardingEmailTemplate>;
        async fn get_site_settings(&self) -> Result<ocg_core::types::site::SiteSettings>;
        async fn get_site_stats(&self) -> Result<ocg_templates_public::site::stats::SiteStats>;
        async fn get_site_upcoming_events(
            &self,
            event_kinds: Vec<ocg_core::types::event::EventKind>,
        ) -> Result<Vec<ocg_core::types::event::EventSummary>>;
        async fn list_alliances(&self) -> Result<Vec<ocg_core::types::alliance::AllianceSummary>>;
        async fn update_site_onboarding_email_template(
            &self,
            user_id: Uuid,
            template: &ocg_templates_dashboard::dashboard::alliance::email_templates::SiteOnboardingEmailTemplate,
        ) -> Result<()>;
    }

    #[async_trait]
    impl crate::survey::DBSurvey for DB {
        async fn get_event_survey_for_user(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            audience: &str,
            user_id: Uuid,
        ) -> Result<Option<ocg_core::types::survey::EventSurvey>>;
        async fn submit_event_survey_response(
            &self,
            alliance_id: Uuid,
            event_id: Uuid,
            audience: &str,
            user_id: Uuid,
            answers: &ocg_core::types::questionnaire::QuestionnaireAnswers,
        ) -> Result<()>;
        async fn get_event_survey_dashboard(
            &self,
            group_id: Uuid,
            event_id: Uuid,
            audience: Option<String>,
        ) -> Result<ocg_core::types::survey::EventSurveyDashboard>;
    }
}
