//! Notification payload builders.

use anyhow::{Result, anyhow};
use uuid::Uuid;

use ocg_core::config::HttpServerConfig;
use ocg_core::types::{
    event::EventSummary,
    inbox::{InboxConversation, InboxMessage},
    site::SiteSettings,
};
use ocg_core::util::{
    build_event_calendar_attachment, build_event_page_link, build_user_dashboard_events_link,
};
use ocg_templates_dashboard::dashboard::group::cohosts::EventCohostNotificationData;
use ocg_templates_notifications::{
    EventAttendanceCanceled, EventCanceled, EventCohostInvitation, EventInvitation, EventPublished,
    EventRefundApproved, EventRefundRejected, EventRescheduled, EventWaitlistJoined,
    EventWaitlistLeft, EventWaitlistPromoted, EventWelcome, InboxMessageReceived,
    InboxReplyReceived, SpeakerWelcome,
};

/// Builds the notification telling group team members that a user wrote to the inbox.
pub fn build_inbox_message_received_notification(
    conversation: &InboxConversation,
    message: &InboxMessage,
    recipients: Vec<Uuid>,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let author = message
        .author
        .as_ref()
        .ok_or_else(|| anyhow!("inbox message author not found"))?;
    let template_data = InboxMessageReceived {
        body: message.body.clone(),
        community_display_name: conversation.community_display_name.clone(),
        group_name: conversation.group_name.clone(),
        link: format!(
            "/dashboard/group?tab=inbox&conversation_id={}",
            conversation.inbox_conversation_id
        ),
        sender_name: author.name.clone().unwrap_or_else(|| author.username.clone()),
        theme: site_settings.theme.clone(),
        event_name: conversation.event.as_ref().map(|event| event.name.clone()),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::InboxMessageReceived,
        recipients,
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds the notification telling a user that the group replied.
pub fn build_inbox_reply_received_notification(
    conversation: &InboxConversation,
    message: &InboxMessage,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let user = conversation
        .user
        .as_ref()
        .ok_or_else(|| anyhow!("inbox conversation user not found"))?;
    let template_data = InboxReplyReceived {
        body: message.body.clone(),
        community_display_name: conversation.community_display_name.clone(),
        group_name: conversation.group_name.clone(),
        link: format!(
            "/dashboard/user?tab=inbox&conversation_id={}",
            conversation.inbox_conversation_id
        ),
        theme: site_settings.theme.clone(),
        event_name: conversation.event.as_ref().map(|event| event.name.clone()),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::InboxReplyReceived,
        recipients: vec![user.user_id],
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

use super::{NewNotification, NotificationKind};

/// Builds a pending event co-host invitation notification.
pub fn build_event_cohost_invitation_notification(
    data: &EventCohostNotificationData,
    recipients: Vec<Uuid>,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventCohostInvitation {
        cohost_group_name: data.cohost_group_name.clone(),
        event_name: data.event_name.clone(),
        link: format!("{base_url}/dashboard/user?tab=invitations"),
        message: data.message.clone(),
        primary_group_name: data.primary_group_name.clone(),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::EventCohostInvitation,
        recipients,
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event attendance cancellation notification.
pub fn build_event_attendance_canceled_notification(
    event: &EventSummary,
    recipient_user_id: Uuid,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventAttendanceCanceled {
        dashboard_link: build_user_dashboard_events_link(base_url),
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::EventAttendanceCanceled,
        recipients: vec![recipient_user_id],
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event cancellation notification.
pub fn build_event_canceled_notification(
    event: &EventSummary,
    recipients: Vec<Uuid>,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventCanceled {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![build_event_calendar_attachment(base_url, event)],
        group_ids: vec![],
        kind: NotificationKind::EventCanceled,
        recipients,
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an organizer-created event invitation notification.
pub fn build_event_invitation_notification(
    event: &EventSummary,
    recipient_user_id: Uuid,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let link = if event.has_registration_questions {
        build_user_dashboard_events_link(base_url)
    } else {
        format!("{base_url}/dashboard/user?tab=invitations")
    };
    let template_data = EventInvitation {
        event: event.clone(),
        has_registration_questions: event.has_registration_questions,
        link,
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::EventInvitation,
        recipients: vec![recipient_user_id],
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event publication notification.
pub fn build_event_published_notification(
    event: &EventSummary,
    group_ids: Vec<Uuid>,
    recipients: Vec<Uuid>,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventPublished {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![build_event_calendar_attachment(base_url, event)],
        group_ids,
        kind: NotificationKind::EventPublished,
        recipients,
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event refund approval notification.
pub fn build_event_refund_approved_template_data(
    event: &EventSummary,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<serde_json::Value> {
    let base_url = notification_base_url(server_cfg);
    serde_json::to_value(&EventRefundApproved {
        event: event.clone(),
        external_payment: false,
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    })
    .map_err(Into::into)
}

/// Builds an event refund approval notification.
#[cfg(test)]
pub fn build_event_refund_approved_notification(
    event: &EventSummary,
    recipient_user_id: Uuid,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let template_data =
        build_event_refund_approved_template_data(event, server_cfg, site_settings)?;

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::EventRefundApproved,
        recipients: vec![recipient_user_id],
        template_data: Some(template_data),
    })
}

/// Builds an event refund rejection notification.
pub fn build_event_refund_rejected_notification(
    event: &EventSummary,
    recipient_user_id: Uuid,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventRefundRejected {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::EventRefundRejected,
        recipients: vec![recipient_user_id],
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event rescheduled notification.
pub fn build_event_rescheduled_notification(
    event: &EventSummary,
    recipients: Vec<Uuid>,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventRescheduled {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![build_event_calendar_attachment(base_url, event)],
        group_ids: vec![],
        kind: NotificationKind::EventRescheduled,
        recipients,
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event waitlist joined notification.
pub fn build_event_waitlist_joined_notification(
    event: &EventSummary,
    recipient_user_id: Uuid,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventWaitlistJoined {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::EventWaitlistJoined,
        recipients: vec![recipient_user_id],
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event waitlist left notification.
pub fn build_event_waitlist_left_notification(
    event: &EventSummary,
    recipient_user_id: Uuid,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = EventWaitlistLeft {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![],
        group_ids: vec![],
        kind: NotificationKind::EventWaitlistLeft,
        recipients: vec![recipient_user_id],
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event waitlist promotion notification.
pub fn build_event_waitlist_promoted_notification(
    event: &EventSummary,
    recipients: Vec<Uuid>,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let attachments = if event.has_registration_questions {
        vec![]
    } else {
        vec![build_event_calendar_attachment(base_url, event)]
    };
    let template_data = EventWaitlistPromoted {
        event: event.clone(),
        has_registration_questions: event.has_registration_questions,
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),

        dashboard_link: Some(build_user_dashboard_events_link(base_url)),
    };

    Ok(NewNotification {
        attachments,
        group_ids: vec![],
        kind: NotificationKind::EventWaitlistPromoted,
        recipients,
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds an event welcome notification.
pub fn build_event_welcome_notification(
    event: &EventSummary,
    recipient_user_id: Uuid,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
    include_dashboard_link: bool,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let dashboard_link = include_dashboard_link.then(|| build_user_dashboard_events_link(base_url));
    let template_data = EventWelcome {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),

        dashboard_link,
    };

    Ok(NewNotification {
        attachments: vec![build_event_calendar_attachment(base_url, event)],
        group_ids: vec![],
        kind: NotificationKind::EventWelcome,
        recipients: vec![recipient_user_id],
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

/// Builds a speaker welcome notification.
pub fn build_speaker_welcome_notification(
    event: &EventSummary,
    recipients: Vec<Uuid>,
    server_cfg: &HttpServerConfig,
    site_settings: &SiteSettings,
) -> Result<NewNotification> {
    let base_url = notification_base_url(server_cfg);
    let template_data = SpeakerWelcome {
        event: event.clone(),
        link: build_event_page_link(base_url, event),
        theme: site_settings.theme.clone(),
    };

    Ok(NewNotification {
        attachments: vec![build_event_calendar_attachment(base_url, event)],
        group_ids: vec![],
        kind: NotificationKind::SpeakerWelcome,
        recipients,
        template_data: Some(serde_json::to_value(&template_data)?),
    })
}

// Helpers.

/// Returns the configured base URL without a trailing slash.
fn notification_base_url(server_cfg: &HttpServerConfig) -> &str {
    server_cfg.base_url.strip_suffix('/').unwrap_or(&server_cfg.base_url)
}

/// Returns whether waitlist promotion notifications should be sent.
pub fn should_send_waitlist_promoted_notification(
    event: &EventSummary,
    recipients: &[Uuid],
) -> bool {
    !recipients.is_empty() && !event.test_event
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use crate::notifications::NotificationKind;
    use ocg_core::config::HttpServerConfig;
    use ocg_core::test_utils::{sample_event_summary, sample_site_settings};
    use ocg_templates_notifications::{
        EventAttendanceCanceled, EventCanceled, EventInvitation, EventPublished,
        EventRefundApproved, EventRefundRejected, EventRescheduled, EventWaitlistJoined,
        EventWaitlistLeft, EventWaitlistPromoted, EventWelcome, SpeakerWelcome,
    };

    use super::*;

    #[test]
    fn test_build_event_cohost_invitation_notification_returns_expected_payload() {
        let recipient_user_id = Uuid::new_v4();
        let data = EventCohostNotificationData {
            cohost_group_name: "Peer Group".to_string(),
            event_name: "Community Summit".to_string(),
            message: Some("Let's collaborate".to_string()),
            primary_group_name: "Primary Group".to_string(),
        };
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        let notification = build_event_cohost_invitation_notification(
            &data,
            vec![recipient_user_id],
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        assert!(notification.attachments.is_empty());
        assert!(matches!(
            notification.kind,
            NotificationKind::EventCohostInvitation
        ));
        assert_eq!(notification.recipients, vec![recipient_user_id]);
        let template: EventCohostInvitation =
            serde_json::from_value(notification.template_data.expect("template data"))
                .expect("template data to deserialize");
        assert_eq!(template.event_name, "Community Summit");
        assert_eq!(
            template.link,
            "https://example.test/dashboard/user?tab=invitations"
        );
        assert_eq!(template.message.as_deref(), Some("Let's collaborate"));
    }

    #[test]
    fn test_build_event_attendance_canceled_notification_returns_expected_payload() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let group_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let event = sample_event_summary(event_id, group_id);
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notification
        let notification = build_event_attendance_canceled_notification(
            &event,
            recipient_user_id,
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        // Check notification matches expectations
        assert!(notification.attachments.is_empty());
        assert!(matches!(
            notification.kind,
            NotificationKind::EventAttendanceCanceled
        ));
        assert_eq!(notification.recipients, vec![recipient_user_id]);
        let template: EventAttendanceCanceled =
            serde_json::from_value(notification.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(
            template.dashboard_link,
            "https://example.test/dashboard/user?tab=events"
        );
        assert_eq!(
            template.link,
            "https://example.test/test-alliance/group/def5678/event/ghi9abc"
        );
        assert_eq!(template.event.event_id, event_id);
        assert_eq!(
            template.theme.primary_color,
            site_settings.theme.primary_color
        );
    }

    #[test]
    fn test_build_event_calendar_notifications_return_expected_payload() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let group_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let event = sample_event_summary(event_id, group_id);
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notifications
        let canceled = build_event_canceled_notification(
            &event,
            vec![recipient_user_id],
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");
        let published = build_event_published_notification(
            &event,
            vec![group_id],
            vec![recipient_user_id],
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");
        let rescheduled = build_event_rescheduled_notification(
            &event,
            vec![recipient_user_id],
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");
        let speaker = build_speaker_welcome_notification(
            &event,
            vec![recipient_user_id],
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        // Check notifications match expectations
        assert_eq!(published.group_ids, vec![group_id]);
        assert_eq!(canceled.attachments.len(), 1);
        assert!(matches!(canceled.kind, NotificationKind::EventCanceled));
        let canceled_template: EventCanceled =
            serde_json::from_value(canceled.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(canceled_template.event.event_id, event_id);

        assert_eq!(published.attachments.len(), 1);
        assert!(matches!(published.kind, NotificationKind::EventPublished));
        let published_template: EventPublished =
            serde_json::from_value(published.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(published_template.event.event_id, event_id);

        assert_eq!(rescheduled.attachments.len(), 1);
        assert!(matches!(
            rescheduled.kind,
            NotificationKind::EventRescheduled
        ));
        let rescheduled_template: EventRescheduled =
            serde_json::from_value(rescheduled.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(rescheduled_template.event.event_id, event_id);

        assert_eq!(speaker.attachments.len(), 1);
        assert!(matches!(speaker.kind, NotificationKind::SpeakerWelcome));
        let speaker_template: SpeakerWelcome =
            serde_json::from_value(speaker.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(speaker_template.event.event_id, event_id);
    }

    #[test]
    fn test_build_event_invitation_notification_returns_expected_payload() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let mut event = sample_event_summary(event_id, Uuid::new_v4());
        event.has_registration_questions = true;
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notification
        let notification = build_event_invitation_notification(
            &event,
            recipient_user_id,
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        // Check notification matches expectations
        assert!(notification.attachments.is_empty());
        assert!(matches!(
            notification.kind,
            NotificationKind::EventInvitation
        ));
        assert_eq!(notification.recipients, vec![recipient_user_id]);
        let template: EventInvitation =
            serde_json::from_value(notification.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(template.event.event_id, event_id);
        assert!(template.has_registration_questions);
        assert_eq!(
            template.link,
            "https://example.test/dashboard/user?tab=events"
        );
        assert_eq!(
            template.theme.primary_color,
            site_settings.theme.primary_color
        );
    }

    #[test]
    fn test_build_event_refund_notifications_return_expected_payload() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let event = sample_event_summary(event_id, Uuid::new_v4());
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notifications
        let approved = build_event_refund_approved_notification(
            &event,
            recipient_user_id,
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");
        let rejected = build_event_refund_rejected_notification(
            &event,
            recipient_user_id,
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        // Check notifications match expectations
        assert!(approved.attachments.is_empty());
        assert!(matches!(
            approved.kind,
            NotificationKind::EventRefundApproved
        ));
        assert_eq!(approved.recipients, vec![recipient_user_id]);
        let approved_template: EventRefundApproved =
            serde_json::from_value(approved.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(approved_template.event.event_id, event_id);

        assert!(rejected.attachments.is_empty());
        assert!(matches!(
            rejected.kind,
            NotificationKind::EventRefundRejected
        ));
        assert_eq!(rejected.recipients, vec![recipient_user_id]);
        let rejected_template: EventRefundRejected =
            serde_json::from_value(rejected.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(rejected_template.event.event_id, event_id);
    }

    #[test]
    fn test_build_event_waitlist_joined_and_left_notifications_return_expected_payload() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let event = sample_event_summary(event_id, Uuid::new_v4());
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notifications
        let joined = build_event_waitlist_joined_notification(
            &event,
            recipient_user_id,
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");
        let left = build_event_waitlist_left_notification(
            &event,
            recipient_user_id,
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        // Check notifications match expectations
        assert!(joined.attachments.is_empty());
        assert!(matches!(joined.kind, NotificationKind::EventWaitlistJoined));
        assert_eq!(joined.recipients, vec![recipient_user_id]);
        let joined_template: EventWaitlistJoined =
            serde_json::from_value(joined.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(joined_template.event.event_id, event_id);
        assert_eq!(
            joined_template.link,
            "https://example.test/test-alliance/group/def5678/event/ghi9abc"
        );

        assert!(left.attachments.is_empty());
        assert!(matches!(left.kind, NotificationKind::EventWaitlistLeft));
        assert_eq!(left.recipients, vec![recipient_user_id]);
        let left_template: EventWaitlistLeft =
            serde_json::from_value(left.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(left_template.event.event_id, event_id);
        assert_eq!(
            left_template.link,
            "https://example.test/test-alliance/group/def5678/event/ghi9abc"
        );
    }

    #[test]
    fn test_build_event_waitlist_promoted_notification_includes_calendar_for_confirmed_promotion() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let event = sample_event_summary(event_id, Uuid::new_v4());
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notification
        let notification = build_event_waitlist_promoted_notification(
            &event,
            vec![recipient_user_id],
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        // Check notification matches expectations
        assert_eq!(notification.attachments.len(), 1);
        assert!(matches!(
            notification.kind,
            NotificationKind::EventWaitlistPromoted
        ));
        assert_eq!(notification.recipients, vec![recipient_user_id]);
        let template: EventWaitlistPromoted =
            serde_json::from_value(notification.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(
            template.dashboard_link.as_deref(),
            Some("https://example.test/dashboard/user?tab=events")
        );
        assert_eq!(template.event.event_id, event_id);
        assert!(!template.has_registration_questions);
        assert_eq!(
            template.link,
            "https://example.test/test-alliance/group/def5678/event/ghi9abc"
        );
        assert_eq!(
            template.theme.primary_color,
            site_settings.theme.primary_color
        );
    }

    #[test]
    fn test_build_event_waitlist_promoted_notification_omits_calendar_for_pending_questions() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let mut event = sample_event_summary(event_id, Uuid::new_v4());
        event.has_registration_questions = true;
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notification
        let notification = build_event_waitlist_promoted_notification(
            &event,
            vec![recipient_user_id],
            &server_cfg,
            &site_settings,
        )
        .expect("notification to be built");

        // Check notification matches expectations
        assert!(notification.attachments.is_empty());
        assert!(matches!(
            notification.kind,
            NotificationKind::EventWaitlistPromoted
        ));
        assert_eq!(notification.recipients, vec![recipient_user_id]);
        let template: EventWaitlistPromoted =
            serde_json::from_value(notification.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(
            template.dashboard_link.as_deref(),
            Some("https://example.test/dashboard/user?tab=events")
        );
        assert_eq!(template.event.event_id, event_id);
        assert!(template.has_registration_questions);
        assert_eq!(
            template.link,
            "https://example.test/test-alliance/group/def5678/event/ghi9abc"
        );
        assert_eq!(
            template.theme.primary_color,
            site_settings.theme.primary_color
        );
    }

    #[test]
    fn test_build_event_welcome_notification_returns_expected_payload() {
        // Setup identifiers and data structures
        let event_id = Uuid::new_v4();
        let recipient_user_id = Uuid::new_v4();
        let event = sample_event_summary(event_id, Uuid::new_v4());
        let site_settings = sample_site_settings();
        let server_cfg = sample_server_cfg();

        // Build notification
        let notification = build_event_welcome_notification(
            &event,
            recipient_user_id,
            &server_cfg,
            &site_settings,
            true,
        )
        .expect("notification to be built");

        // Check notification matches expectations
        assert_eq!(notification.attachments.len(), 1);
        assert!(matches!(notification.kind, NotificationKind::EventWelcome));
        assert_eq!(notification.recipients, vec![recipient_user_id]);
        let template: EventWelcome =
            serde_json::from_value(notification.template_data.expect("template data to exist"))
                .expect("template data to deserialize");
        assert_eq!(
            template.dashboard_link.as_deref(),
            Some("https://example.test/dashboard/user?tab=events")
        );
        assert_eq!(template.event.event_id, event_id);
        assert_eq!(
            template.link,
            "https://example.test/test-alliance/group/def5678/event/ghi9abc"
        );
        assert_eq!(
            template.theme.primary_color,
            site_settings.theme.primary_color
        );
    }

    #[test]
    fn test_should_send_waitlist_promoted_notification_accepts_real_recipients() {
        // Setup data
        let event = sample_event_summary(Uuid::new_v4(), Uuid::new_v4());

        // Check notification should be sent
        assert!(should_send_waitlist_promoted_notification(
            &event,
            &[Uuid::new_v4()]
        ));
    }

    #[test]
    fn test_should_send_waitlist_promoted_notification_requires_recipients() {
        // Setup data
        let event = sample_event_summary(Uuid::new_v4(), Uuid::new_v4());

        // Check notification should be skipped
        assert!(!should_send_waitlist_promoted_notification(&event, &[]));
    }

    #[test]
    fn test_should_send_waitlist_promoted_notification_skips_test_events() {
        // Setup data
        let mut event = sample_event_summary(Uuid::new_v4(), Uuid::new_v4());
        event.test_event = true;

        // Check notification should be skipped
        assert!(!should_send_waitlist_promoted_notification(
            &event,
            &[Uuid::new_v4()]
        ));
    }

    // Helpers.

    fn sample_server_cfg() -> HttpServerConfig {
        HttpServerConfig {
            base_url: "https://example.test/".to_string(),
            ..Default::default()
        }
    }
}
