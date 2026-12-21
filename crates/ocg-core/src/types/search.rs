//! Shared search filter types and helpers used across the application.

use std::borrow::Cow;

use anyhow::Result;
use axum::http::HeaderMap;
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use tracing::{instrument, trace};

use crate::{
    types::{
        event::EventKind,
        pagination::{Pagination, ToRawQuery},
    },
    validation::{
        MAX_ITEMS, MAX_LEN_DATE, MAX_LEN_M, MAX_LEN_SORT_KEY, MAX_PAGINATION_LIMIT,
        trimmed_non_empty_opt, valid_latitude, valid_longitude,
    },
};

/// Returns the shared `serde_qs` configuration used for query string parsing.
pub fn serde_qs_config() -> serde_qs::Config {
    serde_qs::Config::new().max_depth(6).use_form_encoding(true)
}

#[cfg(test)]
mod tests;

/// Filter parameters for event searches.
///
/// This struct captures all possible filtering criteria for events including
/// location-based filters (bounding box, distance), temporal filters (date range),
/// categorical filters, etc.
#[skip_serializing_none]
#[derive(Debug, Clone, Default, Serialize, Deserialize, Validate)]
pub struct SearchEventsFilters {
    /// Alliance names to filter by.
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub alliance: Vec<String>,
    /// Selected event categories to filter by.
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub event_category: Vec<String>,
    /// Selected groups to filter by (slugs).
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub group: Vec<String>,
    /// Selected group categories to filter by.
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub group_category: Vec<String>,
    /// Event types to include (in-person, online, hybrid).
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS))]
    pub kind: Vec<EventKind>,
    /// Geographic regions to filter by.
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub region: Vec<String>,

    /// Northeast latitude of bounding box for map view.
    #[garde(custom(valid_latitude))]
    pub bbox_ne_lat: Option<f64>,
    /// Northeast longitude of bounding box for map view.
    #[garde(custom(valid_longitude))]
    pub bbox_ne_lon: Option<f64>,
    /// Southwest latitude of bounding box for map view.
    #[garde(custom(valid_latitude))]
    pub bbox_sw_lat: Option<f64>,
    /// Southwest longitude of bounding box for map view.
    #[garde(custom(valid_longitude))]
    pub bbox_sw_lon: Option<f64>,
    /// Start date for event filtering (YYYY-MM-DD format).
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_DATE))]
    pub date_from: Option<String>,
    /// End date for event filtering (YYYY-MM-DD format).
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_DATE))]
    pub date_to: Option<String>,
    /// Maximum distance in meters from user's location.
    #[garde(skip)]
    pub distance: Option<u64>,
    /// Whether to include bounding box in results (for map view).
    #[garde(skip)]
    pub include_bbox: Option<bool>,
    /// User's latitude for distance-based filtering.
    #[garde(custom(valid_latitude))]
    pub latitude: Option<f64>,
    /// Number of results per page.
    #[serde(default = "default_limit")]
    #[garde(range(max = MAX_PAGINATION_LIMIT))]
    pub limit: Option<usize>,
    /// User's longitude for distance-based filtering.
    #[garde(custom(valid_longitude))]
    pub longitude: Option<f64>,
    /// Pagination offset for results.
    #[serde(default = "default_offset")]
    #[garde(skip)]
    pub offset: Option<usize>,
    /// Sort order for results (e.g., "date", "distance").
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_SORT_KEY))]
    pub sort_by: Option<String>,
    /// Sort direction for results ("asc" or "desc").
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_SORT_KEY))]
    pub sort_direction: Option<String>,
    /// Full-text search query.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_M))]
    pub ts_query: Option<String>,
    /// Whether to restrict results to upcoming and in-progress events.
    ///
    /// Derived during normalization; client-supplied values are ignored.
    #[serde(skip_deserializing)]
    #[garde(skip)]
    pub upcoming_only: Option<bool>,
    /// Display mode for results (list, calendar, or map).
    #[garde(skip)]
    pub view_mode: Option<ViewMode>,
}

impl SearchEventsFilters {
    /// Create a new `SearchEventsFilters` instance from the raw query string and headers.
    #[instrument(err)]
    pub fn new(headers: &HeaderMap, raw_query: &str) -> Result<Self, FilterError> {
        let normalized_query = strip_empty_scalar_filters(
            raw_query,
            &[
                "alliance",
                "date_from",
                "date_to",
                "event_category",
                "group",
                "group_category",
                "kind",
                "region",
            ],
        );
        let mut filters: SearchEventsFilters =
            serde_qs_config().deserialize_str(&normalized_query)?;
        filters.validate()?;

        // Populate the latitude and longitude fields from the headers provided
        (filters.latitude, filters.longitude) = extract_location(headers);

        filters.normalize(Utc::now());

        // Set some defaults when the view mode is calendar or map
        if filters.view_mode == Some(ViewMode::Calendar) || filters.view_mode == Some(ViewMode::Map)
        {
            filters.limit = Some(100);
            filters.offset = Some(0);
        }

        // Set some defaults when the view mode is map
        if filters.view_mode == Some(ViewMode::Map) {
            filters.include_bbox = Some(true);
        }

        trace!(?filters);
        Ok(filters)
    }

    /// Normalizes parsed filters by dropping empty entries and applying view defaults.
    fn normalize(&mut self, now: DateTime<Utc>) {
        self.event_category.retain(|c| !c.is_empty());
        self.group.retain(|g| !g.is_empty());
        self.group_category.retain(|c| !c.is_empty());
        self.region.retain(|r| !r.is_empty());

        if self.view_mode == Some(ViewMode::Calendar) {
            if self.date_from.is_none() {
                self.date_from = Some(
                    NaiveDate::from_ymd_opt(now.year(), now.month(), 1)
                        .expect("valid date")
                        .to_string(),
                );
            }
            if self.date_to.is_none() {
                self.date_to = Some(
                    NaiveDate::from_ymd_opt(now.year(), now.month() + 1, 1)
                        .unwrap_or(
                            NaiveDate::from_ymd_opt(now.year() + 1, 1, 1).expect("valid date"),
                        )
                        .pred_opt()
                        .expect("valid date")
                        .to_string(),
                );
            }
            self.upcoming_only = None;
        } else {
            let ends_in_past = self.date_to.as_deref().is_some_and(|date_to| {
                NaiveDate::parse_from_str(date_to, "%Y-%m-%d")
                    .is_ok_and(|date_to| date_to < now.date_naive())
            });
            self.upcoming_only = (self.date_from.is_none() && !ends_in_past).then_some(true);
        }
    }

    /// Returns whether this search depends on viewer location headers.
    pub fn uses_viewer_location(&self) -> bool {
        self.latitude.is_some()
            && self.longitude.is_some()
            && (self.distance.is_some() || self.sort_by.as_deref() == Some("distance"))
    }
}

impl ToRawQuery for SearchEventsFilters {
    fn to_raw_query(&self) -> Result<String> {
        // Reset server-derived and default filters we don't want in the query string
        let mut filters = self.clone();
        filters.latitude = None;
        filters.longitude = None;
        filters.upcoming_only = None;
        if filters.sort_by == Some("date".to_string()) {
            filters.sort_by = None;
        }
        if filters.sort_direction == Some("asc".to_string()) {
            filters.sort_direction = None;
        }

        serde_qs::to_string(&filters).map_err(anyhow::Error::from)
    }
}

impl Pagination for SearchEventsFilters {
    fn limit(&self) -> Option<usize> {
        self.limit
    }

    fn offset(&self) -> Option<usize> {
        self.offset
    }

    fn set_offset(&mut self, offset: Option<usize>) {
        self.offset = offset;
    }
}

/// Filter parameters for group searches.
///
/// Similar to `SearchEventsFilters` but without temporal filters since groups are ongoing.
/// entities. Supports location-based filtering, categorical filtering, and full-text
/// search.
#[skip_serializing_none]
#[derive(Debug, Clone, Default, Serialize, Deserialize, Validate)]
pub struct SearchGroupsFilters {
    /// Alliance names to filter by.
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub alliance: Vec<String>,
    /// Selected group categories to filter by.
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub group_category: Vec<String>,
    /// Geographic regions to filter by.
    #[serde(default)]
    #[garde(length(max = MAX_ITEMS), inner(length(max = MAX_LEN_M)))]
    pub region: Vec<String>,

    /// Northeast latitude of bounding box for map view.
    #[garde(custom(valid_latitude))]
    pub bbox_ne_lat: Option<f64>,
    /// Northeast longitude of bounding box for map view.
    #[garde(custom(valid_longitude))]
    pub bbox_ne_lon: Option<f64>,
    /// Southwest latitude of bounding box for map view.
    #[garde(custom(valid_latitude))]
    pub bbox_sw_lat: Option<f64>,
    /// Southwest longitude of bounding box for map view.
    #[garde(custom(valid_longitude))]
    pub bbox_sw_lon: Option<f64>,
    /// Maximum distance in meters from user's location.
    #[garde(skip)]
    pub distance: Option<f64>,
    /// Whether to include bounding box in results.
    #[garde(skip)]
    pub include_bbox: Option<bool>,
    /// Whether to include inactive groups in results.
    #[serde(default, skip_deserializing)]
    #[garde(skip)]
    pub include_inactive: Option<bool>,
    /// User's latitude for distance-based filtering.
    #[garde(custom(valid_latitude))]
    pub latitude: Option<f64>,
    /// Number of results per page.
    #[serde(default = "default_limit")]
    #[garde(range(max = MAX_PAGINATION_LIMIT))]
    pub limit: Option<usize>,
    /// User's longitude for distance-based filtering.
    #[garde(custom(valid_longitude))]
    pub longitude: Option<f64>,
    /// Pagination offset for results.
    #[serde(default = "default_offset")]
    #[garde(skip)]
    pub offset: Option<usize>,
    /// Sort order for results.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_SORT_KEY))]
    pub sort_by: Option<String>,
    /// Full-text search query.
    #[garde(custom(trimmed_non_empty_opt), length(max = MAX_LEN_M))]
    pub ts_query: Option<String>,
    /// Display mode for results (list or map).
    #[garde(skip)]
    pub view_mode: Option<ViewMode>,
}

impl SearchGroupsFilters {
    /// Create a new `SearchGroupsFilters` instance from the raw query string and headers
    /// provided.
    #[instrument(err)]
    pub fn new(headers: &HeaderMap, raw_query: &str) -> Result<Self, FilterError> {
        let normalized_query =
            strip_empty_scalar_filters(raw_query, &["alliance", "group_category", "region"]);
        let mut filters: SearchGroupsFilters =
            serde_qs_config().deserialize_str(&normalized_query)?;
        filters.validate()?;

        // Clean up entries that are empty strings
        filters.group_category.retain(|c| !c.is_empty());
        filters.region.retain(|r| !r.is_empty());

        // Populate the latitude and longitude fields from the headers provided
        (filters.latitude, filters.longitude) = extract_location(headers);

        // Set some defaults when the view mode is calendar or map
        if filters.view_mode == Some(ViewMode::Calendar) || filters.view_mode == Some(ViewMode::Map)
        {
            filters.limit = Some(100);
            filters.offset = Some(0);
        }

        // Set some defaults when the view mode is map
        if filters.view_mode == Some(ViewMode::Map) {
            filters.include_bbox = Some(true);
        }

        trace!(?filters);
        Ok(filters)
    }

    /// Returns whether this search depends on viewer location headers.
    pub fn uses_viewer_location(&self) -> bool {
        self.latitude.is_some()
            && self.longitude.is_some()
            && (self.distance.is_some() || self.sort_by.as_deref() == Some("distance"))
    }
}

impl ToRawQuery for SearchGroupsFilters {
    fn to_raw_query(&self) -> Result<String> {
        // Reset some filters we don't want to include in the query string
        let mut filters = self.clone();
        filters.latitude = None;
        filters.longitude = None;
        if filters.sort_by == Some("date".to_string()) {
            filters.sort_by = None;
        }

        serde_qs::to_string(&filters).map_err(anyhow::Error::from)
    }
}

impl Pagination for SearchGroupsFilters {
    fn limit(&self) -> Option<usize> {
        self.limit
    }

    fn offset(&self) -> Option<usize> {
        self.offset
    }

    fn set_offset(&mut self, offset: Option<usize>) {
        self.offset = offset;
    }
}

/// Display mode for explore results.
///
/// Determines how results are displayed - as a traditional list, on a calendar view, or
/// as markers on a map.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ViewMode {
    /// Calendar grid view (events only).
    Calendar,
    /// Traditional list view (default).
    #[default]
    List,
    /// Interactive map view.
    Map,
}

/// Error that can occur when creating filter instances.
#[derive(Debug, thiserror::Error)]
pub enum FilterError {
    /// Error parsing the query string.
    #[error("parse error: {0}")]
    Parse(#[from] serde_qs::Error),

    /// Validation error.
    #[error("validation error: {0}")]
    Validation(#[from] garde::Report),
}

// Serde defaults.

/// Default explore pagination limit for serde.
#[allow(clippy::unnecessary_wraps)]
fn default_limit() -> Option<usize> {
    Some(10)
}

/// Default explore pagination offset for serde.
#[allow(clippy::unnecessary_wraps)]
fn default_offset() -> Option<usize> {
    Some(0)
}

// Helpers.

/// Removes empty scalar values for selected fields.
///
/// Search forms can submit blank optional fields and an unselected multi-select
/// as `field=`, while `serde_qs` expects vector fields to use bracket notation.
/// Dropping only selected empty values keeps old/shared links working without
/// changing non-empty scalar values into ambiguous one-item arrays.
fn strip_empty_scalar_filters<'a>(raw_query: &'a str, fields: &[&str]) -> Cow<'a, str> {
    if raw_query.is_empty() {
        return Cow::Borrowed(raw_query);
    }

    let mut changed = false;
    let parts = raw_query
        .split('&')
        .filter(|part| {
            let (key, value) = part.split_once('=').unwrap_or((*part, ""));
            let should_strip = value.is_empty() && fields.contains(&key);
            changed |= should_strip;
            !should_strip
        })
        .collect::<Vec<_>>();

    if changed {
        Cow::Owned(parts.join("&"))
    } else {
        Cow::Borrowed(raw_query)
    }
}

/// Extract geolocation coordinates from request headers.
fn extract_location(headers: &HeaderMap) -> (Option<f64>, Option<f64>) {
    let try_from =
        |latitude_header: &str, longitude_header: &str| -> Option<(Option<f64>, Option<f64>)> {
            let latitude = headers.get(latitude_header)?.to_str().ok()?.parse().ok()?;
            let longitude = headers.get(longitude_header)?.to_str().ok()?.parse().ok()?;
            Some((Some(latitude), Some(longitude)))
        };

    if let Some(coordinates) = try_from("CloudFront-Viewer-Latitude", "CloudFront-Viewer-Longitude")
    {
        return coordinates;
    }

    (None, None)
}
