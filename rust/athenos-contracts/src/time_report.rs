//! The time report (PLAN-10): how long people worked in a stretch of time,
//! per project and person, and the bookings behind the numbers — read by
//! the server over the workspace, so nobody adds up tickets. The TypeScript
//! in `src/generated/work/` is generated from these types (see
//! `tests/ts_bindings.rs`).
//!
//! - `GET /work/workspaces/:workspace_id/worklogs/summary?from=&to=`: the
//!   minutes of every project and person, [`TimeReportSummary`] itself (no
//!   `data` envelope).
//! - `GET /work/workspaces/:workspace_id/worklogs/entries?from=&to=`: the
//!   bookings, a page at a time, [`TimeReportEntriesPage`] itself; for the
//!   list and the export.
//!
//! Whose time an answer holds is the reader's right, and the answer says it
//! (`people`): with `time.report` everybody's, without it the reader's own.
//! Without the right a `user_ids` that names anybody else is a `403`, never
//! a silently shorter answer. A guest of chosen projects gets a `403` for
//! both, and an access key reads neither.
//!
//! Bookings on tickets in the trash count nowhere; an archived project's
//! count, since its time was worked. `from` and `to` are moments: whose
//! calendar days they stand for is the client's to say. Amounts are minutes;
//! there are no rates and no money here.
//!
//! What a ticket itself shows of its bookings is not this report and does
//! not hang on `time.report`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// The longest stretch either answer covers, in days: a leap year. The
/// hour a calendar day may be longer, when the clocks go back, is no
/// reason to refuse one.
pub const TIME_REPORT_MAX_DAYS: i64 = 366;

/// Bookings per page of the entries when a query names no `limit`.
pub const TIME_REPORT_DEFAULT_LIMIT: u32 = 100;

/// The largest page of the entries; a larger `limit` is clamped.
pub const TIME_REPORT_MAX_LIMIT: u32 = 200;

/// The most projects one `project_ids` names; more is a `400`.
pub const TIME_REPORT_MAX_PROJECTS: usize = 50;

/// The most people one `user_ids` names; more is a `400`.
pub const TIME_REPORT_MAX_PEOPLE: usize = 50;

/// The longest cursor of the entries, in characters. Longer is no cursor.
pub const TIME_REPORT_CURSOR_MAX_CHARS: usize = 128;

/// Whose time a report holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum TimeReportPeople {
    /// Everybody's (`time.report`), or those `user_ids` names.
    All,
    /// The reader's own alone: they do not hold `time.report`.
    Own,
}

/// `GET /work/workspaces/:workspace_id/worklogs/summary`: the bookings
/// whose work began in `[from, to)`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportSummaryQuery {
    /// RFC 3339: the first moment of the stretch (the start of the first
    /// day in the reader's time zone).
    pub from: String,
    /// RFC 3339: the first moment after the stretch; later than `from`, by
    /// at most [`TIME_REPORT_MAX_DAYS`] days.
    pub to: String,
}

/// `GET /work/workspaces/:workspace_id/worklogs/entries`: the bookings
/// whose work began in `[from, to)`, newest start first.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct TimeReportEntriesQuery {
    /// As [`TimeReportSummaryQuery::from`].
    pub from: String,
    /// As [`TimeReportSummaryQuery::to`].
    pub to: String,
    /// Project ids, comma-separated, at most [`TIME_REPORT_MAX_PROJECTS`]:
    /// only the bookings of these. One that is not of the workspace, or is
    /// gone, narrows to nothing and is not told apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_ids: Option<String>,
    /// People's ids, comma-separated, at most [`TIME_REPORT_MAX_PEOPLE`]:
    /// only their bookings. Anybody but the reader needs `time.report`
    /// (`403`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_ids: Option<String>,
    /// Bookings per page: 1 to [`TIME_REPORT_MAX_LIMIT`] (more is clamped),
    /// default [`TIME_REPORT_DEFAULT_LIMIT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// The `meta.next_cursor` of the page before, with the same stretch and
    /// filters; opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// How long one person worked in one project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportSummaryRow {
    /// One of [`TimeReportSummary::projects`].
    pub project_id: String,
    /// One of [`TimeReportSummary::persons`].
    pub user_id: String,
    pub minutes: i64,
    /// How many bookings the minutes are of.
    pub entries: i64,
}

/// A project the report names.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportProject {
    pub id: String,
    /// `WEB`.
    pub key: String,
    pub name: String,
}

/// A person the report names, whether or not they are still a member.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportPerson {
    pub user_id: String,
    /// A deleted account's is [`crate::account::DELETED_PERSON_MARKER`];
    /// null when the platform knows no such person.
    pub display_name: Option<String>,
}

/// The minutes of a stretch per project and person.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportSummary {
    /// Whose time the numbers are.
    pub people: TimeReportPeople,
    /// The sum of `rows`.
    pub total_minutes: i64,
    /// One per project and person with a booking in the stretch, by the
    /// project's key and then the person's name.
    pub rows: Vec<TimeReportSummaryRow>,
    /// The projects of `rows`, each once, by key.
    pub projects: Vec<TimeReportProject>,
    /// The people of `rows`, each once, by name.
    pub persons: Vec<TimeReportPerson>,
}

/// One booking with what a line of the report or of its export needs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportEntry {
    /// The booking's id.
    pub id: String,
    pub ticket_id: String,
    /// `WEB-12`.
    pub ticket_key: String,
    pub ticket_title: String,
    pub project_id: String,
    pub project_name: String,
    pub user_id: String,
    /// As [`TimeReportPerson::display_name`].
    pub display_name: Option<String>,
    /// RFC 3339: when the stretch of work began.
    pub started_at: String,
    pub minutes: i32,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportEntriesMeta {
    /// Whose time the bookings are.
    pub people: TimeReportPeople,
    /// The query's `cursor` for the next page; null on the last one.
    pub next_cursor: Option<String>,
    /// What `limit` was applied.
    pub limit: u32,
}

/// A page of the bookings behind the numbers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TimeReportEntriesPage {
    /// Newest start first, then the higher id first.
    pub data: Vec<TimeReportEntry>,
    pub meta: TimeReportEntriesMeta,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whose_time_it_is_travels_as_a_word() {
        assert_eq!(
            serde_json::to_string(&TimeReportPeople::All).expect("json"),
            "\"all\""
        );
        assert_eq!(
            serde_json::to_string(&TimeReportPeople::Own).expect("json"),
            "\"own\""
        );
    }

    #[test]
    fn a_query_without_filters_names_none() {
        let query = TimeReportEntriesQuery {
            from: "2026-12-01T00:00:00Z".into(),
            to: "2027-01-01T00:00:00Z".into(),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(&query).expect("json"),
            serde_json::json!({
                "from": "2026-12-01T00:00:00Z",
                "to": "2027-01-01T00:00:00Z"
            })
        );
    }
}
