//! A person's calendar link (CMP-19): their events and the due dates of
//! their open tickets, to read in a calendar app of their own. The gateway
//! parses request bodies with these types before forwarding; the TypeScript
//! in `src/generated/calendar_feeds/` is generated from them (see
//! `tests/ts_bindings.rs`). Request bodies refuse unknown fields.
//!
//! Every JSON response is wrapped as `{ "data": … }`. Ids and timestamps
//! travel as strings (UUID, RFC 3339).
//!
//! A link belongs to one person and one workspace; there is one at most.
//! Whoever has it reads along without signing in, so it is a secret: the
//! server keeps its SHA-256 alone, and its address is in the one answer
//! that made it ([`CalendarFeedCreatedResponse::path`]). Making it again
//! ends the one before at once.
//!
//! **What it shows.** Events the person takes part in or created, and the
//! due dates of open tickets assigned to them, from
//! [`CALENDAR_FEED_DAYS_BACK`] days back to [`CALENDAR_FEED_DAYS_AHEAD`]
//! ahead: a title, a time and the way back to Athenos. No description, no
//! participants, no comments. Read with what the person may see now.
//!
//! **Validity.** Unknown, replaced, switched off by its person or by the
//! workspace (`WorkspaceSettings::calendar_feed_enabled`, off at first), of
//! a person who is no member there any more or a guest, whose account is
//! deactivated, or made before their password last changed: one and the same
//! `404`, from the next request on. A sign-in locked for a while after wrong
//! passwords ends no link, as it ends no session. Signing out everywhere
//! deletes the person's links.
//!
//! **Making one** is for members and higher, with the switch on and with
//! the current password (`401`
//! [`crate::account::ACCOUNT_WRONG_PASSWORD_CODE`] when it is wrong), as an
//! access key is (`access_keys`). An access key neither reads a link nor
//! makes one.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;
use validator::Validate;

/// Where a link's secret stands: `GET /api/v1/calendar-feed/<secret>.ics`.
/// The search's mask, the ticket check and the logs know a link by this and
/// the [`CALENDAR_FEED_SECRET_CHARS`] letters and digits after it.
pub const CALENDAR_FEED_PATH: &str = "/calendar-feed/";
/// Random letters and digits of a link.
pub const CALENDAR_FEED_SECRET_CHARS: usize = 40;
/// What a link ends with; a reader that leaves it out is answered the same.
pub const CALENDAR_FEED_SUFFIX: &str = ".ics";

/// How far back a link shows.
pub const CALENDAR_FEED_DAYS_BACK: i64 = 31;
/// How far ahead (about six months).
pub const CALENDAR_FEED_DAYS_AHEAD: i64 = 183;
/// Entries of one answer, the earliest first.
pub const CALENDAR_FEED_MAX_ENTRIES: usize = 2000;

/// Reads per minute and link (`429` with `Retry-After`).
pub const CALENDAR_FEED_READS_PER_MINUTE: u32 = 10;
/// Reads per minute and address, over all links and whatever is no link:
/// calendar services ask for many people from one address.
pub const CALENDAR_FEED_READS_PER_ADDRESS_MINUTE: u32 = 60;

/// `409`: the workspace has not switched calendar links on.
pub const CALENDAR_FEED_OFF_REASON: &str = "calendar_feed_off";

/// The address of a link below the gateway's `/api/v1`.
pub fn calendar_feed_path(secret: &str) -> String {
    format!("{CALENDAR_FEED_PATH}{secret}{CALENDAR_FEED_SUFFIX}")
}

/// Whether `secret` has the form of a link's:
/// [`CALENDAR_FEED_SECRET_CHARS`] letters and digits.
pub fn is_well_formed_calendar_feed_secret(secret: &str) -> bool {
    secret.len() == CALENDAR_FEED_SECRET_CHARS && secret.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Whether a link shows anything right now, for the page that lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "calendar_feeds/")]
pub enum CalendarFeedState {
    Active,
    /// Made before the password last changed: it never works again.
    Ended,
    /// The workspace's switch is off, or the person is a guest there now;
    /// it works again when that changes back.
    Paused,
}

/// The caller's own link. Never its address.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "calendar_feeds/")]
pub struct CalendarFeedResponse {
    pub workspace_id: String,
    pub state: CalendarFeedState,
    pub created_at: String,
    /// When a calendar last read it, to about five minutes; `null`: never.
    pub last_read_at: Option<String>,
}

/// A link of the caller's in another workspace.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "calendar_feeds/")]
pub struct CalendarFeedElsewhere {
    pub workspace_name: String,
    pub feed: CalendarFeedResponse,
}

/// `GET /user/calendar-feed?workspace_id=`: the caller's link there, `null`
/// when there is none.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "calendar_feeds/")]
pub struct CalendarFeedStatusResponse {
    pub feed: Option<CalendarFeedResponse>,
    /// Their links in the other workspaces, by the workspace's name: a link
    /// is a secret that opens something, so all of them are to be seen, and
    /// to be removed, in one place.
    #[serde(default)]
    pub elsewhere: Vec<CalendarFeedElsewhere>,
}

/// `POST /user/calendar-feed`: a new link for one workspace, made with the
/// caller's current password. One they had there ends with it.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "calendar_feeds/")]
pub struct CreateCalendarFeedRequest {
    pub workspace_id: String,
    #[validate(length(min = 1, max = 1024))]
    pub password: String,
}

impl std::fmt::Debug for CreateCalendarFeedRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateCalendarFeedRequest")
            .field("workspace_id", &self.workspace_id)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The answer that made a link: the only one that ever holds its address.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "calendar_feeds/")]
pub struct CalendarFeedCreatedResponse {
    pub feed: CalendarFeedResponse,
    /// The address below the gateway's `/api/v1`, shown once
    /// ([`calendar_feed_path`]).
    pub path: String,
}

impl std::fmt::Debug for CalendarFeedCreatedResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalendarFeedCreatedResponse")
            .field("feed", &self.feed)
            .field("path", &"<redacted>")
            .finish()
    }
}

/// `DELETE /user/calendar-feed?workspace_id=`: gone, and closed from the
/// next request on. Where there was none it answers the same.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "calendar_feeds/")]
pub struct CalendarFeedRemovedResponse {
    pub removed: bool,
}

/// `POST /public/calendar-feed`, the gateway's call to the core for
/// `GET /calendar-feed/{token}`: the secret travels in the body, so it
/// stands in no path of the core's. Never on the edge under this path.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CalendarFeedReadRequest {
    pub secret: String,
}

impl std::fmt::Debug for CalendarFeedReadRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CalendarFeedReadRequest(<redacted>)")
    }
}

/// The core's answer to it: the whole file (`text/calendar`, RFC 5545),
/// which the gateway answers as it is.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
pub struct CalendarFeedFile {
    pub calendar: String,
}

impl std::fmt::Debug for CalendarFeedFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalendarFeedFile")
            .field("bytes", &self.calendar.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access_keys::KEY_ROUTES;
    use serde_json::json;

    #[test]
    fn a_link_is_letters_and_digits_and_its_address_ends_like_a_file() {
        let secret = "aB3".repeat(13) + "z";
        assert!(is_well_formed_calendar_feed_secret(&secret));
        for bad in [
            String::new(),
            secret[..39].to_string(),
            format!("{secret}a"),
            "-".repeat(40),
            "ä".repeat(20),
            format!("{}.ics", &secret[..36]),
        ] {
            assert!(!is_well_formed_calendar_feed_secret(&bad), "{bad}");
        }
        assert_eq!(
            calendar_feed_path(&secret),
            format!("/calendar-feed/{secret}.ics")
        );
    }

    /// Neither the link nor what makes one is an access key's to use.
    #[test]
    fn no_access_key_gets_near_a_link() {
        assert!(KEY_ROUTES
            .iter()
            .all(|route| !route.path.contains("calendar")));
    }

    #[test]
    fn neither_the_password_nor_the_link_prints() {
        let req: CreateCalendarFeedRequest =
            serde_json::from_value(json!({ "workspace_id": "w", "password": "hunter2-hunter2" }))
                .expect("request");
        assert!(!format!("{req:?}").contains("hunter2"));
        assert!(serde_json::from_value::<CreateCalendarFeedRequest>(
            json!({ "workspace_id": "w", "password": "x", "secret": "mine" })
        )
        .is_err());

        let secret = "s".repeat(CALENDAR_FEED_SECRET_CHARS);
        let made = CalendarFeedCreatedResponse {
            feed: CalendarFeedResponse {
                workspace_id: "w".into(),
                state: CalendarFeedState::Active,
                created_at: "2026-12-23T00:00:00Z".into(),
                last_read_at: None,
            },
            path: calendar_feed_path(&secret),
        };
        let read = CalendarFeedReadRequest {
            secret: secret.clone(),
        };
        let file = CalendarFeedFile {
            calendar: "SUMMARY:Salary talk".into(),
        };
        let printed = format!("{made:?} {read:?} {file:?}");
        assert!(!printed.contains("ssss"), "{printed}");
        assert!(!printed.contains("Salary"), "{printed}");
    }
}
