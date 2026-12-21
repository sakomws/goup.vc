//! Event type definitions.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use garde::Validate;
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use uuid::Uuid;

use crate::{
    shared::MeetingProvider,
    types::{
        alliance::AllianceSummary,
        group::GroupSummary,
        location::{LocationParts, build_location},
        payments::{
            EventDiscountCode, EventRefundRequestStatus, EventTicketType, format_amount_minor,
        },
        questionnaire::QuestionnaireQuestion,
        user::User,
    },
    validation::{
        MAX_LEN_EVENT_LABEL_NAME, MAX_LEN_L, MAX_LEN_S, trimmed_non_empty, trimmed_non_empty_opt,
        valid_cfs_label_color,
    },
};

#[cfg(test)]
mod tests;

/// Minutes before the scheduled start when attendee meeting access opens.
const EVENT_LIVE_LEAD_TIME_MINUTES: i64 = 15;

/// Separates track names stored on public speaker cards.
const SPEAKER_TRACK_SEPARATOR: &str = "\u{1f}";

// Event types: summary and full.

/// Summary event information.
#[skip_serializing_none]
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventSummary {
    /// Whether attendance requests require organizer approval.
    #[serde(default)]
    pub attendee_approval_required: bool,
    /// Whether the event has been canceled.
    pub canceled: bool,
    /// Human-readable display name of the alliance this event belongs to.
    pub alliance_display_name: String,
    /// Name of the alliance this event belongs to (slug for URLs).
    pub alliance_name: String,
    /// Unique identifier for the event.
    pub event_id: Uuid,
    /// Category of the hosting group.
    pub group_category_name: String,
    /// Name of the group hosting this event.
    pub group_name: String,
    /// Generated URL-friendly identifier for the group hosting this event.
    pub group_slug: String,
    /// Whether this event has registration questions configured.
    #[serde(default)]
    pub has_registration_questions: bool,
    /// Whether this event has active related events in the same series.
    #[serde(default)]
    pub has_related_events: bool,
    /// Type of event (in-person or virtual).
    pub kind: EventKind,
    /// URL to the event or group's logo image.
    pub logo_url: String,
    /// Display name of the event.
    pub name: String,
    /// Whether the event is published.
    pub published: bool,
    /// URL-friendly identifier for this event.
    pub slug: String,
    /// Whether the event was created only for testing.
    #[serde(default)]
    pub test_event: bool,
    /// Timezone in which the event times should be displayed.
    pub timezone: Tz,
    /// Current number of users on the waiting list.
    #[serde(default)]
    pub waitlist_count: i32,
    /// Whether joining the waiting list is enabled for the event.
    #[serde(default)]
    pub waitlist_enabled: bool,

    /// Maximum capacity for the event.
    pub capacity: Option<i32>,
    /// Display name for the user who created the event, in dashboard views.
    pub created_by_display_name: Option<String>,
    /// Username for the user who created the event, in dashboard views.
    pub created_by_username: Option<String>,
    /// Dashboard deletion eligibility for this event.
    pub delete_eligibility: Option<EventDeleteEligibility>,
    /// Brief event description for listings.
    pub description_short: Option<String>,
    /// Event end time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub ends_at: Option<DateTime<Utc>>,
    /// Linked event series identifier, when the event was created as recurring.
    pub event_series_id: Option<Uuid>,
    /// Admin-managed URL-friendly identifier for the group hosting this event.
    pub group_slug_pretty: Option<String>,
    /// Latitude of the event's location.
    pub latitude: Option<f64>,
    /// Longitude of the event's location.
    pub longitude: Option<f64>,
    /// Extra instructions attendees need to join the meeting.
    pub meeting_join_instructions: Option<String>,
    /// URL to join the meeting.
    pub meeting_join_url: Option<String>,
    /// Password required to join the meeting.
    pub meeting_password: Option<String>,
    /// Desired meeting provider for this event.
    pub meeting_provider: Option<MeetingProvider>,
    /// Event currency used for ticket purchases.
    pub payment_currency_code: Option<String>,
    /// Pre-rendered HTML for map/calendar popovers.
    pub popover_html: Option<String>,
    /// Registration end time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub registration_ends_at: Option<DateTime<Utc>>,
    /// Registration start time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub registration_starts_at: Option<DateTime<Utc>>,
    /// Remaining capacity after subtracting registered attendees.
    pub remaining_capacity: Option<i32>,
    /// UTC timestamp when the event starts.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub starts_at: Option<DateTime<Utc>>,
    /// Street address of the venue.
    pub venue_address: Option<String>,
    /// City where the event venue is located (for in-person events).
    pub venue_city: Option<String>,
    /// ISO country code of the venue's location.
    pub venue_country_code: Option<String>,
    /// Full country name of the venue's location.
    pub venue_country_name: Option<String>,
    /// Name of the venue.
    pub venue_name: Option<String>,
    /// State or province where the venue is located.
    pub venue_state: Option<String>,
    /// Ticket types available for the event.
    pub ticket_types: Option<Vec<EventTicketType>>,
    /// Venue zip code.
    pub zip_code: Option<String>,
}

impl EventSummary {
    /// Returns whether the event can currently be deleted.
    pub fn can_delete(&self) -> bool {
        self.delete_eligibility
            .is_none_or(|eligibility| eligibility == EventDeleteEligibility::Allowed)
    }

    /// Returns dashboard tooltip text for the user who created the event.
    pub fn created_by_tooltip(&self) -> Option<String> {
        match (
            self.created_by_display_name.as_deref(),
            self.created_by_username.as_deref(),
        ) {
            (Some(display_name), Some(username)) if display_name != username => {
                Some(format!("Created by {display_name} (@{username})"))
            }
            (Some(display_name), _) => Some(format!("Created by {display_name}")),
            (None, Some(username)) => Some(format!("Created by @{username}")),
            (None, None) => None,
        }
    }

    /// Returns the dashboard explanation when deletion is unavailable.
    pub fn delete_unavailable_title(&self) -> Option<&'static str> {
        match self.delete_eligibility {
            Some(EventDeleteEligibility::CancelFirst) => {
                Some("Cancel this event before deleting it.")
            }
            Some(EventDeleteEligibility::RefundsPending) => {
                Some("Resolve pending checkouts and refunds before deleting this event.")
            }
            Some(EventDeleteEligibility::Allowed) | None => None,
        }
    }

    /// Returns the cheapest attendee-facing ticket price available right now.
    pub fn formatted_ticket_price_badge(&self) -> Option<String> {
        format_ticket_price_badge(
            self.payment_currency_code.as_deref(),
            self.ticket_types.as_deref(),
        )
    }

    /// Check if the event is in the past.
    pub fn is_past(&self) -> bool {
        let reference_time = self.ends_at.or(self.starts_at);
        match reference_time {
            Some(time) => time < Utc::now(),
            None => false,
        }
    }

    /// Returns true when the event uses the ticketing flow.
    pub fn is_ticketed(&self) -> bool {
        self.has_ticket_types()
    }

    /// Returns true when at least one ticket type is configured.
    pub fn has_ticket_types(&self) -> bool {
        has_ticket_types(self.ticket_types.as_deref())
    }

    /// Build a display-friendly location string from available location data.
    pub fn location(&self, max_len: usize) -> Option<String> {
        let parts = LocationParts::new()
            .address(self.venue_address.as_deref())
            .city(self.venue_city.as_deref())
            .country_code(self.venue_country_code.as_deref())
            .country_name(self.venue_country_name.as_deref())
            .name(self.venue_name.as_deref())
            .state(self.venue_state.as_deref());

        build_location(&parts, max_len)
    }

    /// Returns the group slug to use in public URLs.
    pub fn public_group_slug(&self) -> &str {
        self.group_slug_pretty.as_deref().unwrap_or(&self.group_slug)
    }

    /// Returns true when attendee registration is currently open.
    pub fn registration_window_is_open(&self) -> bool {
        registration_window_is_open(
            self.registration_starts_at,
            self.registration_ends_at,
            self.starts_at,
        )
    }

    /// Returns user-facing registration window copy.
    pub fn registration_window_message(&self) -> Option<String> {
        registration_window_message(
            self.registration_starts_at,
            self.registration_ends_at,
            self.starts_at,
            self.timezone,
        )
    }

    /// Returns disabled-control tooltip copy when registration is unavailable.
    pub fn registration_window_unavailable_title(&self) -> Option<String> {
        registration_window_unavailable_title(
            self.registration_starts_at,
            self.registration_ends_at,
            self.starts_at,
            self.timezone,
        )
    }
}

/// Full event information.
#[skip_serializing_none]
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventFull {
    /// Whether attendance requests require organizer approval.
    #[serde(default)]
    pub attendee_approval_required: bool,
    /// Current number of event attendees.
    #[serde(default)]
    pub attendee_count: i32,
    /// Whether the event has been canceled.
    pub canceled: bool,
    /// Event category information.
    pub category_name: String,
    /// Call for speakers labels.
    #[serde(default)]
    pub cfs_labels: Vec<EventCfsLabel>,
    /// Alliance this event belongs to.
    pub alliance: AllianceSummary,
    /// When the event was created.
    #[serde(with = "chrono::serde::ts_seconds")]
    pub created_at: DateTime<Utc>,
    /// Full event description.
    pub description: String,
    /// Unique identifier for the event.
    pub event_id: Uuid,
    /// Group hosting the event.
    pub group: GroupSummary,
    /// Whether this event has registration questions configured.
    #[serde(default)]
    pub has_registration_questions: bool,
    /// Whether this event has active related events in the same series.
    #[serde(default)]
    pub has_related_events: bool,
    /// Whether any ticket purchases already exist for this event.
    pub has_ticket_purchases: bool,
    /// Event hosts.
    pub hosts: Vec<User>,
    /// Type of event (in-person, online, hybrid).
    pub kind: EventKind,
    /// URL to the event logo.
    pub logo_url: String,
    /// Open Graph image URL used for event link previews.
    pub og_image_url: Option<String>,
    /// Event title.
    pub name: String,
    /// Event organizers, in display order.
    pub organizers: Vec<User>,
    /// Whether the event is published.
    pub published: bool,
    /// Registration questions configured for the event.
    #[serde(default)]
    pub registration_questions: Vec<QuestionnaireQuestion>,
    /// Registration flow used by the event.
    #[serde(default)]
    pub registration_mode: EventRegistrationMode,
    /// Whether registration questions are read-only for this event.
    #[serde(default)]
    pub registration_questions_locked: bool,
    /// Event sessions grouped by day.
    pub sessions: BTreeMap<NaiveDate, Vec<Session>>,
    /// URL slug of the event.
    pub slug: String,
    /// Event speakers (at the event level).
    pub speakers: Vec<Speaker>,
    /// Event sponsors.
    pub sponsors: Vec<EventSponsor>,
    /// Whether the event was created only for testing.
    #[serde(default)]
    pub test_event: bool,
    /// Timezone for event times.
    pub timezone: Tz,
    /// Current number of users on the waiting list.
    pub waitlist_count: i32,
    /// Whether joining the waiting list is enabled for the event.
    pub waitlist_enabled: bool,

    /// URL to the event banner image optimized for mobile devices.
    pub banner_mobile_url: Option<String>,
    /// URL to the event banner image.
    pub banner_url: Option<String>,
    /// Maximum capacity for the event.
    pub capacity: Option<i32>,
    /// Call for speakers description.
    pub cfs_description: Option<String>,
    /// Whether call for speakers is enabled.
    pub cfs_enabled: Option<bool>,
    /// Call for speakers end time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub cfs_ends_at: Option<DateTime<Utc>>,
    /// Call for speakers start time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub cfs_starts_at: Option<DateTime<Utc>>,
    /// Brief event description.
    pub description_short: Option<String>,
    /// Discount codes configured for the event.
    pub discount_codes: Option<Vec<EventDiscountCode>>,
    /// Event end time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub ends_at: Option<DateTime<Utc>>,
    /// Whether event reminder notifications are enabled.
    pub event_reminder_enabled: Option<bool>,
    /// Linked event series identifier, when the event was created as recurring.
    pub event_series_id: Option<Uuid>,
    /// Latitude of the event's location.
    pub latitude: Option<f64>,
    /// Legacy event hosts.
    pub legacy_hosts: Option<Vec<LegacyUser>>,
    /// Legacy event speakers.
    pub legacy_speakers: Option<Vec<LegacyUser>>,
    /// Longitude of the event's location.
    pub longitude: Option<f64>,
    /// Luma URL for the event.
    pub luma_url: Option<String>,
    /// Error message if meeting sync failed.
    pub meeting_error: Option<String>,
    /// Meeting hosts to synchronize with provider (email addresses).
    pub meeting_hosts: Option<Vec<String>>,
    /// Whether the event meeting is in sync.
    pub meeting_in_sync: Option<bool>,
    /// Extra instructions attendees need to join the event meeting.
    pub meeting_join_instructions: Option<String>,
    /// URL to join the meeting.
    pub meeting_join_url: Option<String>,
    /// Password required to join the event meeting.
    pub meeting_password: Option<String>,
    /// Desired meeting provider for this event.
    pub meeting_provider: Option<MeetingProvider>,
    /// Public URL for the meeting recording.
    pub meeting_recording_public_url: Option<String>,
    /// Whether the meeting recording is publicly visible.
    pub meeting_recording_published: Option<bool>,
    /// Read-only raw URLs for synced provider recordings.
    pub meeting_recording_raw_urls: Option<Vec<String>>,
    /// Whether automatic event meetings should be recorded.
    pub meeting_recording_requested: Option<bool>,
    /// Organizer-managed final URL for meeting recording.
    pub meeting_recording_url: Option<String>,
    /// Whether the event requests a meeting.
    pub meeting_requested: Option<bool>,
    /// Meetup.com URL for the event.
    pub meetup_url: Option<String>,
    /// Currency used for event ticket purchases.
    pub payment_currency_code: Option<String>,
    /// Off-Stripe payment instructions shown to attendees.
    pub external_payment_instructions: Option<String>,
    /// Off-Stripe payment URL shown to attendees.
    pub external_payment_url: Option<String>,
    /// Hours an external payment hold stays open.
    pub external_payment_window_hours: Option<i32>,
    /// Whether ticket prices include tax.
    #[serde(default)]
    pub tax_behavior: Option<String>,
    /// How tax is calculated for this event.
    #[serde(default)]
    pub tax_calculation_mode: Option<String>,
    /// URLs to event photos.
    pub photos_urls: Option<Vec<String>>,
    /// When the event was published.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub published_at: Option<DateTime<Utc>>,
    /// Registration end time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub registration_ends_at: Option<DateTime<Utc>>,
    /// Destination used when registration is handled outside Goup.
    pub external_registration_url: Option<String>,
    /// Whether registration is required.
    pub registration_required: Option<bool>,
    /// Registration start time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub registration_starts_at: Option<DateTime<Utc>>,
    /// Remaining capacity after subtracting registered attendees.
    pub remaining_capacity: Option<i32>,
    /// Event start time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub starts_at: Option<DateTime<Utc>>,
    /// Event tags for categorization.
    pub tags: Option<Vec<String>>,
    /// Ticket types available for the event.
    pub ticket_types: Option<Vec<EventTicketType>>,
    /// Street address of the venue.
    pub venue_address: Option<String>,
    /// City where the event takes place.
    pub venue_city: Option<String>,
    /// ISO country code of the venue's location.
    pub venue_country_code: Option<String>,
    /// Full country name of the venue's location.
    pub venue_country_name: Option<String>,
    /// Name of the venue.
    pub venue_name: Option<String>,
    /// State or province where the venue is located.
    pub venue_state: Option<String>,
    /// Venue zip code.
    pub venue_zip_code: Option<String>,
}

/// Tracks for a submitted talk that has speakers.
///
/// Talks with no labels use `General`, matching the public event page.
fn talk_tracks(session: &Session) -> Option<Vec<String>> {
    if session.cfs_submission_id.is_none() || session.speakers.is_empty() {
        return None;
    }
    if session.tracks.is_empty() {
        return Some(vec!["General".to_string()]);
    }
    Some(session.tracks.clone())
}

/// Returns true when a sponsor level should appear in the partners section.
fn is_partner_level(level: &str) -> bool {
    let normalized = normalize_sponsorship_level(level);
    normalized == "partner"
        || normalized == "partners"
        || normalized.ends_with(" partner")
        || normalized.ends_with(" partners")
}

/// Lowercases a sponsorship level for grouping and sorting.
fn normalize_sponsorship_level(level: &str) -> String {
    level.trim().to_ascii_lowercase()
}

/// Rank of a known sponsorship tier. Other levels sort after these.
fn sponsorship_level_rank(level: &str) -> u8 {
    match normalize_sponsorship_level(level).as_str() {
        "platinum" => 0,
        "gold" => 1,
        "silver" => 2,
        "bronze" => 3,
        _ => 4,
    }
}

/// Uses the organizer's capitalization, and title-cases an all-lowercase level.
fn display_sponsorship_level(level: &str) -> String {
    let trimmed = level.trim();
    if trimmed.chars().any(|character| character.is_uppercase()) {
        return trimmed.to_string();
    }
    trimmed
        .split_whitespace()
        .map(|word| {
            let mut characters = word.chars();
            match characters.next() {
                Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl EventFull {
    /// Check if call for speakers has closed.
    pub fn cfs_is_closed(&self) -> bool {
        if self.cfs_enabled.unwrap_or(false)
            && let Some(ends_at) = self.cfs_ends_at
        {
            return Utc::now() >= ends_at;
        }
        false
    }

    /// Check if call for speakers is enabled.
    pub fn cfs_is_enabled(&self) -> bool {
        self.cfs_enabled.unwrap_or(false)
    }

    /// Check if call for speakers is open.
    pub fn cfs_is_open(&self) -> bool {
        if self.cfs_enabled.unwrap_or(false)
            && let (Some(starts_at), Some(ends_at)) = (self.cfs_starts_at, self.cfs_ends_at)
        {
            let now = Utc::now();
            return now >= starts_at && now < ends_at;
        }
        false
    }

    /// Check if call for speakers has not started yet.
    pub fn cfs_is_upcoming(&self) -> bool {
        if self.cfs_enabled.unwrap_or(false)
            && let Some(starts_at) = self.cfs_starts_at
        {
            return Utc::now() < starts_at;
        }
        false
    }

    /// Check if event reminders are enabled.
    pub fn event_reminder_is_enabled(&self) -> bool {
        self.event_reminder_enabled.unwrap_or(true)
    }

    /// Returns the cheapest attendee-facing ticket price available right now.
    pub fn formatted_ticket_price_badge(&self) -> Option<String> {
        format_ticket_price_badge(
            self.payment_currency_code.as_deref(),
            self.ticket_types.as_deref(),
        )
    }

    /// Returns true when attendees can currently select a ticket.
    pub fn has_sellable_ticket_types(&self) -> bool {
        has_sellable_ticket_types(self.ticket_types.as_deref())
    }

    /// Returns true when the event start time has been reached.
    pub fn has_started(&self) -> bool {
        self.has_started_at(Utc::now())
    }

    /// Returns true when the event start time is at or before `now`.
    pub fn has_started_at(&self, now: DateTime<Utc>) -> bool {
        self.starts_at.is_some_and(|starts_at| starts_at <= now)
    }

    /// Check if the event is currently live, including attendee access lead time.
    pub fn is_live(&self) -> bool {
        match (self.starts_at, self.ends_at) {
            (Some(starts_at), Some(ends_at)) => {
                let now = Utc::now();
                let live_starts_at = starts_at - Duration::minutes(EVENT_LIVE_LEAD_TIME_MINUTES);

                now >= live_starts_at && now <= ends_at
            }
            _ => false,
        }
    }

    /// Check if the event is in the past.
    pub fn is_past(&self) -> bool {
        let reference_time = self.ends_at.or(self.starts_at);
        match reference_time {
            Some(time) => time < Utc::now(),
            None => false,
        }
    }

    /// Returns true when the event uses the ticketing flow.
    pub fn is_ticketed(&self) -> bool {
        self.has_ticket_types()
    }

    /// Returns true when at least one ticket type is configured.
    pub fn has_ticket_types(&self) -> bool {
        has_ticket_types(self.ticket_types.as_deref())
    }

    /// Build a display-friendly location string from available location data.
    pub fn location(&self, max_len: usize) -> Option<String> {
        let parts = LocationParts::new()
            .address(self.venue_address.as_deref())
            .city(self.venue_city.as_deref())
            .country_code(self.venue_country_code.as_deref())
            .country_name(self.venue_country_name.as_deref())
            .name(self.venue_name.as_deref())
            .state(self.venue_state.as_deref());

        build_location(&parts, max_len)
    }

    /// Returns true when attendee registration is currently open.
    pub fn registration_window_is_open(&self) -> bool {
        registration_window_is_open(
            self.registration_starts_at,
            self.registration_ends_at,
            self.starts_at,
        )
    }

    /// Returns user-facing registration window copy.
    pub fn registration_window_message(&self) -> Option<String> {
        registration_window_message(
            self.registration_starts_at,
            self.registration_ends_at,
            self.starts_at,
            self.timezone,
        )
    }

    /// Returns disabled-control tooltip copy when registration is unavailable.
    pub fn registration_window_unavailable_title(&self) -> Option<String> {
        registration_window_unavailable_title(
            self.registration_starts_at,
            self.registration_ends_at,
            self.starts_at,
            self.timezone,
        )
    }

    /// Returns the attendee-selectable ticket types for the event page.
    pub fn sellable_ticket_types(&self) -> Vec<&EventTicketType> {
        self.ticket_types
            .as_ref()
            .map(|ticket_types| {
                ticket_types
                    .iter()
                    .filter(|ticket_type| ticket_type.is_sellable_now())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Collect all unique speaker user IDs (event-level + session-level).
    pub fn speakers_ids(&self) -> Vec<Uuid> {
        // Event-level speakers
        let mut ids: HashSet<Uuid> = self.speakers.iter().map(|s| s.user.user_id).collect();

        // Session-level speakers
        for sessions in self.sessions.values() {
            for session in sessions {
                for speaker in &session.speakers {
                    ids.insert(speaker.user.user_id);
                }
            }
        }

        let mut ids: Vec<Uuid> = ids.into_iter().collect();
        ids.sort();
        ids
    }

    /// Sponsors whose level is a partner role, in saved order.
    ///
    /// `Partner`, `Partners`, and labels that end in `partner` (for example
    /// `Media partner`) are partners. Named sponsorship tiers stay sponsors.
    pub fn event_partners(&self) -> Vec<EventSponsor> {
        self.sponsors
            .iter()
            .filter(|sponsor| is_partner_level(&sponsor.level))
            .cloned()
            .collect()
    }

    /// Remaining sponsors grouped under their sponsorship level.
    ///
    /// Platinum, gold, silver, and bronze come first. Any other level follows
    /// in alphabetical order. The heading uses the organizer's capitalization
    /// when they provided it.
    pub fn sponsors_by_level(&self) -> Vec<EventSponsorGroup> {
        let mut groups: Vec<EventSponsorGroup> = Vec::new();
        for sponsor in &self.sponsors {
            if is_partner_level(&sponsor.level) {
                continue;
            }
            let key = normalize_sponsorship_level(&sponsor.level);
            if let Some(group) = groups
                .iter_mut()
                .find(|group| normalize_sponsorship_level(&group.level) == key)
            {
                group.sponsors.push(sponsor.clone());
                continue;
            }
            groups.push(EventSponsorGroup {
                level: display_sponsorship_level(&sponsor.level),
                sponsors: vec![sponsor.clone()],
            });
        }
        groups.sort_by(|left, right| {
            sponsorship_level_rank(&left.level)
                .cmp(&sponsorship_level_rank(&right.level))
                .then_with(|| {
                    normalize_sponsorship_level(&left.level)
                        .cmp(&normalize_sponsorship_level(&right.level))
                })
        });
        groups
    }

    /// Groups submitted talks and their speakers by call-for-speakers track.
    pub fn talks_by_track(&self) -> BTreeMap<String, Vec<Session>> {
        let mut talks: BTreeMap<String, Vec<Session>> = BTreeMap::new();
        for session in self.sessions.values().flatten() {
            let Some(tracks) = talk_tracks(session) else {
                continue;
            };
            for track in tracks {
                talks.entry(track).or_default().push(session.clone());
            }
        }
        talks
    }

    /// Sorted track names that can filter the public speaker list.
    pub fn speaker_track_names(&self) -> Vec<String> {
        let mut tracks = BTreeSet::new();
        for session in self.sessions.values().flatten() {
            if let Some(session_tracks) = talk_tracks(session) {
                tracks.extend(session_tracks);
            }
        }
        tracks.into_iter().collect()
    }

    /// Track names for one speaker, joined for the public speaker filter.
    pub fn speaker_tracks_attr(&self, user_id: &Uuid) -> String {
        self.tracks_for_speaker(user_id)
            .into_iter()
            .collect::<Vec<_>>()
            .join(SPEAKER_TRACK_SEPARATOR)
    }

    /// Track labels for one speaker, in the order shown beside their name.
    pub fn speaker_track_labels(&self, user_id: &Uuid) -> Vec<SpeakerTrackLabel> {
        self.tracks_for_speaker(user_id)
            .into_iter()
            .map(|name| SpeakerTrackLabel {
                color: self
                    .cfs_labels
                    .iter()
                    .find(|label| label.name == name)
                    .map(|label| label.color.clone())
                    .filter(|color| !color.is_empty()),
                name,
            })
            .collect()
    }

    /// Tracks assigned to a speaker through submitted talks.
    fn tracks_for_speaker(&self, user_id: &Uuid) -> BTreeSet<String> {
        let mut tracks = BTreeSet::new();
        for session in self.sessions.values().flatten() {
            let Some(session_tracks) = talk_tracks(session) else {
                continue;
            };
            if session
                .speakers
                .iter()
                .any(|speaker| &speaker.user.user_id == user_id)
            {
                tracks.extend(session_tracks);
            }
        }
        tracks
    }

    /// Returns active ticket types shown in the tickets modal, sorted by price.
    pub fn visible_ticket_types(&self) -> Vec<&EventTicketType> {
        let mut ticket_types: Vec<_> = self
            .ticket_types
            .as_ref()
            .map(|ticket_types| {
                ticket_types
                    .iter()
                    .filter(|ticket_type| {
                        ticket_type.active && ticket_type.current_amount_minor().is_some()
                    })
                    .collect()
            })
            .unwrap_or_default();

        ticket_types
            .sort_by_key(|ticket_type| ticket_type.current_amount_minor().unwrap_or_default());
        ticket_types
    }
}

impl From<&EventFull> for EventSummary {
    fn from(event: &EventFull) -> Self {
        EventSummary {
            attendee_approval_required: event.attendee_approval_required,
            canceled: event.canceled,
            alliance_display_name: event.alliance.display_name.clone(),
            alliance_name: event.alliance.name.clone(),
            event_id: event.event_id,
            group_category_name: event.group.category.name.clone(),
            group_name: event.group.name.clone(),
            group_slug: event.group.slug.clone(),
            has_registration_questions: event.has_registration_questions
                || !event.registration_questions.is_empty(),
            has_related_events: event.has_related_events,
            kind: event.kind.clone(),
            logo_url: event.logo_url.clone(),
            name: event.name.clone(),
            published: event.published,
            slug: event.slug.clone(),
            test_event: event.test_event,
            timezone: event.timezone,
            waitlist_count: event.waitlist_count,
            waitlist_enabled: event.waitlist_enabled,

            capacity: event.capacity,
            created_by_display_name: None,
            created_by_username: None,
            delete_eligibility: None,
            description_short: event.description_short.clone(),
            ends_at: event.ends_at,
            event_series_id: event.event_series_id,
            group_slug_pretty: event.group.slug_pretty.clone(),
            latitude: event.latitude,
            longitude: event.longitude,
            meeting_join_instructions: event.meeting_join_instructions.clone(),
            meeting_join_url: event.meeting_join_url.clone(),
            meeting_password: event.meeting_password.clone(),
            meeting_provider: event.meeting_provider,
            payment_currency_code: event.payment_currency_code.clone(),
            popover_html: None,
            registration_ends_at: event.registration_ends_at,
            registration_starts_at: event.registration_starts_at,
            remaining_capacity: event.remaining_capacity,
            starts_at: event.starts_at,
            venue_address: event.venue_address.clone(),
            venue_city: event.venue_city.clone(),
            venue_country_code: event.venue_country_code.clone(),
            venue_country_name: event.venue_country_name.clone(),
            venue_name: event.venue_name.clone(),
            venue_state: event.venue_state.clone(),
            ticket_types: event.ticket_types.clone(),
            zip_code: event.venue_zip_code.clone(),
        }
    }
}

// Other related types.

/// Attendance details for a user's relationship to an event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventAttendanceInfo {
    /// Whether the user has checked in.
    pub is_checked_in: bool,
    /// Whether this attendance row comes from a manual organizer invitation.
    #[serde(default)]
    pub manually_invited: bool,
    /// Current attendance status.
    pub status: EventAttendanceStatus,

    /// Refund request state associated with the user purchase.
    pub refund_request_status: Option<EventRefundRequestStatus>,
    /// Purchase amount associated with the user and event.
    pub purchase_amount_minor: Option<i64>,
    /// Provider URL for resuming a pending checkout.
    pub resume_checkout_url: Option<String>,
}

/// Optional first-touch marketing context submitted with event registration.
#[skip_serializing_none]
#[derive(Debug, Clone, Default, Serialize, Deserialize, Validate)]
pub struct EventRegistrationAttribution {
    /// Explicit source label supplied by the referring campaign.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_S))]
    pub source: Option<String>,
    /// Referral or ambassador code supplied in the event URL.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_S))]
    pub referral_code: Option<String>,
    /// Browser referrer captured when the event page first loaded.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_L))]
    pub referrer: Option<String>,
    /// UTM campaign name.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_S))]
    pub utm_campaign: Option<String>,
    /// UTM ad or link content.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_S))]
    pub utm_content: Option<String>,
    /// UTM marketing medium.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_S))]
    pub utm_medium: Option<String>,
    /// UTM source.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_S))]
    pub utm_source: Option<String>,
    /// UTM search term.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_S))]
    pub utm_term: Option<String>,
}

impl EventRegistrationAttribution {
    /// Returns whether no attribution value was submitted.
    pub fn is_empty(&self) -> bool {
        self.source.is_none()
            && self.referral_code.is_none()
            && self.referrer.is_none()
            && self.utm_campaign.is_none()
            && self.utm_content.is_none()
            && self.utm_medium.is_none()
            && self.utm_source.is_none()
            && self.utm_term.is_none()
    }
}

/// Per-event registration funnel counts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventGrowthFunnel {
    pub views: i64,
    pub registrations: i64,
    pub waitlisted: i64,
    pub pending: i64,
    pub confirmed: i64,
    pub check_ins: i64,
    pub conversion_rate: f64,
    pub unique_attendees: i64,
    pub repeat_attendees: i64,
    pub new_members: i64,
    pub follow_up_collaborators: i64,
}

/// Labeled event-growth breakdown row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventGrowthBreakdown {
    pub label: String,
    pub total: i64,
}

/// Currency-safe event finance totals.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventFinanceTotals {
    pub currency_code: String,
    pub gross_purchases_minor: i64,
    pub refunds_minor: i64,
    pub net_purchases_minor: i64,
    pub manual_income_minor: i64,
    pub manual_expense_minor: i64,
    pub net_total_minor: i64,
}

/// Organizer-entered event income or expense.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventFinanceEntry {
    pub event_finance_entry_id: Uuid,
    pub kind: String,
    pub category: String,
    pub description: Option<String>,
    pub amount_minor: i64,
    pub currency_code: String,
    pub occurred_at: NaiveDate,
}

/// Complete event growth dashboard payload.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventGrowth {
    pub funnel: EventGrowthFunnel,
    pub source_breakdown: Vec<EventGrowthBreakdown>,
    pub referral_breakdown: Vec<EventGrowthBreakdown>,
    pub finances: Vec<EventFinanceTotals>,
    pub finance_entries: Vec<EventFinanceEntry>,
    /// Aggregate sponsor performance; absent from older database functions.
    #[serde(default)]
    pub sponsor_report: Option<EventSponsorReport>,
}

/// Aggregate-only sponsor report for an event.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventSponsorReport {
    pub event_id: Uuid,
    pub event_name: String,
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub starts_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub sponsor_count: i64,
    #[serde(default)]
    pub total_impressions: i64,
    #[serde(default)]
    pub total_clicks: i64,
    #[serde(default)]
    pub click_through_rate: f64,
    #[serde(default)]
    pub total_leads: i64,
    #[serde(default)]
    pub total_conversations: i64,
    #[serde(default)]
    pub total_meetings: i64,
    #[serde(default)]
    pub promised_deliverables: i64,
    #[serde(default)]
    pub delivered_deliverables: i64,
    #[serde(default)]
    pub deliverable_completion_rate: f64,
    #[serde(default)]
    pub event_outcomes: EventSponsorReportOutcomes,
    #[serde(default)]
    pub sponsors: Vec<EventSponsorMetrics>,
    /// Sponsor-contact survey aggregate, withheld until at least three responses.
    #[serde(default)]
    pub sponsor_contact_survey: Option<EventSponsorSurveyMetrics>,
}

/// Privacy-safe event funnel totals included in sponsor reports.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventSponsorReportOutcomes {
    pub views: i64,
    pub registrations: i64,
    pub confirmed: i64,
    pub check_ins: i64,
    pub conversion_rate: f64,
}

/// Thresholded sponsor-contact feedback included in shareable reports.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventSponsorSurveyMetrics {
    pub responses: i64,
    pub promoters: i64,
    pub passives: i64,
    pub detractors: i64,
    pub nps_score: f64,
    pub average_rating: Option<f64>,
}

/// Metrics for one sponsor placement. This intentionally contains no attendee fields.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventSponsorMetrics {
    pub group_sponsor_id: Uuid,
    pub name: String,
    pub level: String,
    pub impressions: i64,
    pub clicks: i64,
    #[serde(default)]
    pub click_through_rate: f64,
    pub leads_count: i32,
    pub conversations_count: i32,
    pub meetings_count: i32,
    pub notes: Option<String>,
    pub promised_deliverables: i64,
    pub delivered_deliverables: i64,
    #[serde(default)]
    pub deliverable_completion_rate: f64,
}

impl EventAttendanceInfo {
    /// Returns true when the attendee can submit a refund request.
    pub fn can_request_refund(&self, starts_at: Option<DateTime<Utc>>) -> bool {
        self.status == EventAttendanceStatus::Attendee
            && self
                .purchase_amount_minor
                .is_some_and(|purchase_amount_minor| purchase_amount_minor > 0)
            && self.refund_request_status.is_none()
            && starts_at.is_none_or(|starts_at| starts_at > Utc::now())
    }
}

/// Attendance status for the current user on an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, strum::EnumString)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum EventAttendanceStatus {
    /// The user has no attendance relationship with the event.
    None,
    /// The user became a confirmed attendee.
    Attendee,
    /// The user's invitation request was approved and can be used to attend.
    InvitationApproved,
    /// The user requested an invitation and is waiting for review.
    PendingApproval,
    /// The user started checkout but has not completed payment yet.
    PendingPayment,
    /// The user's seat is reserved until registration questions are answered.
    RegistrationQuestionsPending,
    /// The user's invitation request was rejected.
    Rejected,
    /// The user joined the waiting list.
    Waitlisted,
}

/// Event category information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventCategory {
    /// Category identifier.
    pub event_category_id: Uuid,
    /// Category name.
    pub name: String,
    /// URL-friendly identifier.
    pub slug: String,

    /// Number of events currently using this category.
    pub events_count: Option<usize>,
}

/// Track label shown beside a speaker name on the event page.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SpeakerTrackLabel {
    /// Track name.
    pub name: String,

    /// Label color when this track matches a call-for-speakers label.
    pub color: Option<String>,
}

/// Event CFS label used for submissions.
#[skip_serializing_none]
#[derive(Debug, Clone, Default, Serialize, Deserialize, Validate)]
pub struct EventCfsLabel {
    /// Label color.
    #[garde(custom(valid_cfs_label_color))]
    pub color: String,
    /// Label name.
    #[garde(custom(trimmed_non_empty), length(max = MAX_LEN_EVENT_LABEL_NAME))]
    pub name: String,

    /// Event CFS label identifier.
    #[serde(default)]
    #[garde(skip)]
    pub event_cfs_label_id: Option<Uuid>,
}

/// Dashboard eligibility for deleting an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventDeleteEligibility {
    /// The event can be deleted now.
    Allowed,
    /// The event must be canceled before deletion.
    CancelFirst,
    /// Checkout or refund work must settle before deletion.
    RefundsPending,
}

/// Status of an event invitation request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, strum::Display)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum EventInvitationRequestStatus {
    Accepted,
    Pending,
    Rejected,
}

/// Categorization of event attendance modes.
///
/// Distinguishes between physical, online, and mixed attendance events
/// for filtering and display purposes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, strum::Display)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum EventKind {
    Hybrid,
    #[default]
    InPerson,
    Virtual,
}

/// Origin of an event admission offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, strum::Display)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum EventAdmissionOfferSource {
    /// Offer created after an organizer approved an attendance request.
    Approval,
    /// Offer created directly by an organizer.
    OrganizerInvitation,
    /// Offer created after promotion from a ticket waiting list.
    Waitlist,
}

/// Registration ownership for an event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, strum::Display)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum EventRegistrationMode {
    #[default]
    BuiltIn,
    External,
    None,
}

/// Event kind summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventKindSummary {
    /// Kind identifier.
    pub event_kind_id: String,
    /// Display name.
    pub display_name: String,
}

/// Result returned when leaving an event or waiting list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventLeaveOutcome {
    /// The status the user left from.
    pub left_status: EventAttendanceStatus,
    /// Users promoted from the waiting list as part of the operation.
    pub promoted_user_ids: Vec<Uuid>,
    /// Paid purchase that should be refunded after attendance is canceled.
    #[serde(default)]
    pub refund_event_purchase_id: Option<Uuid>,
}

/// Sponsors that share one heading on the public event page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventSponsorGroup {
    /// Sponsorship level, such as Platinum or Gold.
    pub level: String,
    /// Sponsors in that level, in the order they were saved.
    pub sponsors: Vec<EventSponsor>,
}

/// Event sponsor information.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventSponsor {
    /// Event identifier when this sponsor is scoped to one event.
    pub event_id: Option<Uuid>,
    /// Group sponsor identifier.
    pub group_sponsor_id: Uuid,
    /// Sponsor level for this event.
    pub level: String,
    /// URL to sponsor logo.
    pub logo_url: String,
    /// Sponsor name.
    pub name: String,

    /// Sponsor website URL.
    pub website_url: Option<String>,
}

/// Legacy user information.
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegacyUser {
    /// Short biography.
    pub bio: Option<String>,
    /// Display name.
    pub name: Option<String>,
    /// URL to the profile photo.
    pub photo_url: Option<String>,
    /// Professional title.
    pub title: Option<String>,
}

/// Session information within an event.
#[skip_serializing_none]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Session {
    /// Type of session (hybrid, in-person, virtual).
    pub kind: SessionKind,
    /// Session title.
    pub name: String,
    /// Unique identifier for the session.
    pub session_id: Uuid,
    /// Session speakers.
    pub speakers: Vec<Speaker>,
    /// Submission tracks assigned to this talk.
    #[serde(default)]
    pub tracks: Vec<String>,
    /// Session start time in UTC.
    #[serde(with = "chrono::serde::ts_seconds")]
    pub starts_at: DateTime<Utc>,

    /// Linked CFS submission identifier.
    pub cfs_submission_id: Option<Uuid>,
    /// Full session description.
    pub description: Option<String>,
    /// Session end time in UTC.
    #[serde(default, with = "chrono::serde::ts_seconds_option")]
    pub ends_at: Option<DateTime<Utc>>,
    /// Location details for the session.
    pub location: Option<String>,
    /// Error message if meeting sync failed.
    pub meeting_error: Option<String>,
    /// Meeting hosts to synchronize with provider (email addresses).
    pub meeting_hosts: Option<Vec<String>>,
    /// Whether the meeting data is in sync with the provider.
    pub meeting_in_sync: Option<bool>,
    /// Extra instructions attendees need to join the session meeting.
    pub meeting_join_instructions: Option<String>,
    /// URL to join the meeting.
    pub meeting_join_url: Option<String>,
    /// Password required to join the session meeting.
    pub meeting_password: Option<String>,
    /// Desired meeting provider for this session.
    pub meeting_provider: Option<MeetingProvider>,
    /// Public URL for the meeting recording.
    pub meeting_recording_public_url: Option<String>,
    /// Whether the meeting recording is publicly visible.
    pub meeting_recording_published: Option<bool>,
    /// Read-only raw URLs for synced provider recordings.
    pub meeting_recording_raw_urls: Option<Vec<String>>,
    /// Organizer-managed final URL for meeting recording.
    pub meeting_recording_url: Option<String>,
    /// Whether the session requests a meeting.
    pub meeting_requested: Option<bool>,
}

impl Session {
    /// Check if the session is currently live.
    #[allow(dead_code)]
    pub fn is_live(&self) -> bool {
        match self.ends_at {
            Some(ends_at) => {
                let now = Utc::now();
                now >= self.starts_at && now <= ends_at
            }
            None => false,
        }
    }
}

/// Categorization of session attendance modes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, strum::Display)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum SessionKind {
    Hybrid,
    #[default]
    InPerson,
    Virtual,
}

/// Session kind summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionKindSummary {
    /// Kind identifier.
    pub session_kind_id: String,
    /// Display name.
    pub display_name: String,
}

/// Event/session speaker details.
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Speaker {
    /// Whether the speaker is highlighted.
    #[serde(default)]
    pub featured: bool,
    /// Embedded user profile information.
    #[serde(flatten)]
    pub user: User,
}

// Helpers.

/// Returns a local datetime label for registration window copy.
fn format_registration_window_time(time: DateTime<Utc>, timezone: Tz) -> String {
    time.with_timezone(&timezone)
        .format("%b %-e, %Y at %-I:%M %p %Z")
        .to_string()
}

/// Returns the attendee-facing ticket price badge content.
fn format_ticket_price_badge(
    payment_currency_code: Option<&str>,
    ticket_types: Option<&[EventTicketType]>,
) -> Option<String> {
    let sellable_amounts: Vec<_> = ticket_types?
        .iter()
        .filter(|ticket_type| ticket_type.is_sellable_now())
        .filter_map(EventTicketType::current_amount_minor)
        .collect();

    let amount_minor = sellable_amounts.iter().min().copied()?;

    if amount_minor == 0 {
        return if sellable_amounts.iter().any(|amount| *amount > 0) {
            Some("Free and up".to_string())
        } else {
            Some("Free".to_string())
        };
    }

    let currency_code = payment_currency_code?;

    Some(format!(
        "From {}",
        format_amount_minor(amount_minor, currency_code)
    ))
}

/// Returns true when the event uses the ticketing flow.
fn has_ticket_types(ticket_types: Option<&[EventTicketType]>) -> bool {
    ticket_types.is_some_and(|ticket_types| !ticket_types.is_empty())
}

/// Returns true when attendees can currently select a ticket.
fn has_sellable_ticket_types(ticket_types: Option<&[EventTicketType]>) -> bool {
    ticket_types
        .is_some_and(|ticket_types| ticket_types.iter().any(EventTicketType::is_sellable_now))
}

/// Returns true when a registration window has been configured.
fn registration_window_configured(
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
) -> bool {
    starts_at.is_some() || ends_at.is_some()
}

/// Returns the configured or implied registration close time.
fn registration_window_effective_ends_at(
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    event_starts_at: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    if ends_at.is_some() {
        ends_at
    } else if starts_at.is_some() {
        event_starts_at
    } else {
        None
    }
}

/// Returns true when the registration window is currently open.
fn registration_window_is_open(
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    event_starts_at: Option<DateTime<Utc>>,
) -> bool {
    let now = Utc::now();
    let effective_ends_at =
        registration_window_effective_ends_at(starts_at, ends_at, event_starts_at);

    starts_at.is_none_or(|starts_at| now >= starts_at)
        && effective_ends_at.is_none_or(|ends_at| now < ends_at)
}

/// Returns user-facing registration window copy.
fn registration_window_message(
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    event_starts_at: Option<DateTime<Utc>>,
    timezone: Tz,
) -> Option<String> {
    if !registration_window_configured(starts_at, ends_at) {
        return None;
    }

    let now = Utc::now();
    let effective_ends_at =
        registration_window_effective_ends_at(starts_at, ends_at, event_starts_at);
    match (starts_at, effective_ends_at) {
        (Some(starts_at), Some(ends_at)) if now < starts_at => Some(format!(
            "Registration opens {} and closes {}.",
            format_registration_window_time(starts_at, timezone),
            format_registration_window_time(ends_at, timezone),
        )),
        (_, Some(ends_at)) if now >= ends_at => Some(format!(
            "Registration closed {}.",
            format_registration_window_time(ends_at, timezone),
        )),
        (Some(_) | None, Some(ends_at)) => Some(format!(
            "Registration is open until {}.",
            format_registration_window_time(ends_at, timezone),
        )),
        (Some(starts_at), None) if now < starts_at => Some(format!(
            "Registration opens {}.",
            format_registration_window_time(starts_at, timezone),
        )),
        (Some(starts_at), None) => Some(format!(
            "Registration opened {}.",
            format_registration_window_time(starts_at, timezone),
        )),
        (None, None) => None,
    }
}

/// Returns disabled-control tooltip copy when registration is unavailable.
fn registration_window_unavailable_title(
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    event_starts_at: Option<DateTime<Utc>>,
    timezone: Tz,
) -> Option<String> {
    let now = Utc::now();
    let effective_ends_at =
        registration_window_effective_ends_at(starts_at, ends_at, event_starts_at);

    // Explain why controls are disabled before registration opens
    if let Some(starts_at) = starts_at
        && now < starts_at
    {
        return Some(format!(
            "Registration opens {}.",
            format_registration_window_time(starts_at, timezone)
        ));
    }

    // Explain why controls are disabled after the configured or implicit close
    if let Some(ends_at) = effective_ends_at
        && now >= ends_at
    {
        return Some(format!(
            "Registration closed {}.",
            format_registration_window_time(ends_at, timezone)
        ));
    }

    None
}
