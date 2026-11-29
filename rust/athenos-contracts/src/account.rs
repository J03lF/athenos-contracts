//! A person's own account: deleting it and taking their data along (W9,
//! C17).
//!
//! - `GET /user/account/deletion-check` ([`AccountDeletionCheck`]): what a
//!   deletion would do and what blocks it.
//! - `POST /user/account/delete` ([`DeleteAccountRequest`] →
//!   [`DeleteAccountResponse`]): with the password. Wrong ⇒ `401`
//!   [`ACCOUNT_WRONG_PASSWORD_CODE`]; blocked ⇒ `409`
//!   [`ACCOUNT_BLOCKED_BY_WORKSPACES_CODE`] or
//!   [`ACCOUNT_LAST_ADMIN_CODE`]. The person's own data goes, their
//!   contributions to shared workspaces stay under the
//!   [`DELETED_PERSON_MARKER`] name, and every session ends.
//! - `POST /user/account/password` ([`ChangePasswordRequest`] →
//!   [`ChangePasswordResponse`], W13): the current password and a new one.
//!   Wrong current password ⇒ `401` [`ACCOUNT_WRONG_PASSWORD_CODE`] (no
//!   sign-out); a new password that breaks the rules ⇒ `400
//!   ATH-VAL-001` with `details.reason` one of [`PASSWORD_REASON_TOO_SHORT`],
//!   [`PASSWORD_REASON_TOO_WEAK`], [`PASSWORD_REASON_UNCHANGED`]; too many
//!   tries ⇒ `429`. On success every *other* session ends, the session in
//!   use stays, and a confirmation mail goes to the account's address.
//! - `GET /user/account/export` ([`AccountExport`]): the person's data as
//!   one JSON file (a download), bounded in size ([`EXPORT_MAX_BYTES`]),
//!   their profile picture's bytes included ([`ExportedProfilePicture`]).
//! - `POST /user/feedback` ([`SendFeedbackRequest`] →
//!   [`SendFeedbackResponse`], G-153): a few lines for the people who run
//!   this installation. The core mails them to its active platform admins
//!   and to nobody else, and keeps no copy. Too many in a day ⇒ `429`
//!   [`FEEDBACK_LIMIT_CODE`]; no mail goes out now ⇒ `503`
//!   [`FEEDBACK_UNAVAILABLE_CODE`] (the text was not sent, the client keeps
//!   it).

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;
use validator::Validate;

use crate::user::{UserProfileResponse, UserSettingsResponse};

/// Deletion blocked: the person is the last owner of workspaces others
/// still use (`409`).
pub const ACCOUNT_BLOCKED_BY_WORKSPACES_CODE: &str = "ATH-ACCOUNT-001";
/// Deletion blocked: the person is the only active platform admin (`409`).
pub const ACCOUNT_LAST_ADMIN_CODE: &str = "ATH-ACCOUNT-002";
/// The password given for the deletion, or the current password given for
/// a password change, is wrong (`401`; the session stays valid, the client
/// must not sign out on it).
pub const ACCOUNT_WRONG_PASSWORD_CODE: &str = "ATH-ACCOUNT-003";

/// A person sent as much feedback today as one person may, or the
/// installation got as much as it takes in a day (`429`; `details.scope`
/// is `person` or `platform`, `details.limit` the number).
pub const FEEDBACK_LIMIT_CODE: &str = "ATH-FEEDBACK-001";
/// Feedback cannot be mailed now: mail is off, notification-service does
/// not answer or has no feedback mail yet, or no platform admin can be
/// reached (`503`). Nothing was sent.
pub const FEEDBACK_UNAVAILABLE_CODE: &str = "ATH-FEEDBACK-002";
/// The fewest characters of a feedback text, counted without the blanks
/// around it.
pub const FEEDBACK_MESSAGE_MIN_CHARS: usize = 10;
/// The most characters of a feedback text.
pub const FEEDBACK_MESSAGE_MAX_CHARS: usize = 2000;
/// The most characters of the page a feedback names (a path of the app).
pub const FEEDBACK_PAGE_MAX_CHARS: usize = 200;
/// The most characters of the web's version a feedback names.
pub const FEEDBACK_VERSION_MAX_CHARS: usize = 40;
/// How many feedback mails one person may send per day (UTC).
pub const FEEDBACK_PER_PERSON_PER_DAY: u32 = 5;
/// How many feedback mails the whole installation takes per day (UTC): the
/// admins' mailboxes are not a place an account farm can fill.
pub const FEEDBACK_PER_PLATFORM_PER_DAY: u32 = 100;

/// The stored name of an erased account (W13): a marker, not a word in
/// some language. Its contributions keep it as their author's name; every
/// place that shows a name shows the marker as "Deleted person" /
/// „Gelöschte Person“ in the reader's language ([`is_deleted_person`]).
/// Up to W13 the name was stored as the German text; auth-service's
/// migration `0003` turned those rows into the marker.
pub const DELETED_PERSON_MARKER: &str = "[deleted-person]";

/// Whether a served or stored name is [`DELETED_PERSON_MARKER`].
pub fn is_deleted_person(name: &str) -> bool {
    name.trim() == DELETED_PERSON_MARKER
}

/// The name [`DELETED_PERSON_MARKER`] stands for, German (`de`) or English.
pub fn deleted_person_name(de: bool) -> &'static str {
    if de {
        "Gelöschte Person"
    } else {
        "Deleted person"
    }
}

/// `details.reason` of a refused new password (`400`): shorter than the
/// minimum (`details.min_length`), ...
pub const PASSWORD_REASON_TOO_SHORT: &str = "password_too_short";
/// ... without upper case, lower case and a digit, ...
pub const PASSWORD_REASON_TOO_WEAK: &str = "password_too_weak";
/// ... or the same as the current one.
pub const PASSWORD_REASON_UNCHANGED: &str = "password_unchanged";

/// `format` of an export.
pub const EXPORT_FORMAT: &str = "athenos-account-export";
/// `version` of the export's shape. It changes only when a reader of the
/// old shape would misread the new one: an added optional key (as
/// `profile_picture`, pp1) keeps every old reader valid, so it stays `1`.
pub const EXPORT_VERSION: u32 = 1;
/// The text an export carries at most (descriptions, comments, notes);
/// past it the lists stop and `truncated` is set. The profile picture is
/// not text and does not count (it has its own cap,
/// [`crate::limits::AVATAR_MAX_BYTES`]).
pub const EXPORT_MAX_BYTES: usize = 8 * 1024 * 1024;
/// Entries per list at most.
pub const EXPORT_MAX_ROWS: usize = 5_000;

/// A workspace as the deletion check names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct WorkspaceRef {
    pub id: String,
    pub name: String,
    pub member_count: u32,
}

/// `GET /user/account/deletion-check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct AccountDeletionCheck {
    /// The person is the last owner, and others are members: ownership
    /// has to be handed over first.
    pub blocking_workspaces: Vec<WorkspaceRef>,
    /// The person is the only member: deleted with the account.
    pub deleted_with_account: Vec<WorkspaceRef>,
    /// The person is the only active platform admin.
    pub last_platform_admin: bool,
}

impl AccountDeletionCheck {
    /// Nothing stands in the way.
    pub fn allowed(&self) -> bool {
        self.blocking_workspaces.is_empty() && !self.last_platform_admin
    }
}

/// `POST /user/account/delete`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "account/")]
pub struct DeleteAccountRequest {
    #[validate(length(min = 1, max = 1024))]
    pub password: String,
}

impl std::fmt::Debug for DeleteAccountRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteAccountRequest")
            .field("password", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct DeleteAccountResponse {
    pub deleted: bool,
}

/// `POST /user/account/password` (W13): the signed-in person sets a new
/// password with the current one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "account/")]
pub struct ChangePasswordRequest {
    #[validate(length(min = 1, max = 1024))]
    pub current_password: String,
    #[validate(length(min = 1, max = 1024))]
    pub new_password: String,
}

impl std::fmt::Debug for ChangePasswordRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangePasswordRequest")
            .field("current_password", &"<redacted>")
            .field("new_password", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct ChangePasswordResponse {
    pub changed: bool,
    /// The person's other sessions that ended with the change.
    pub other_sessions_ended: u64,
}

/// `POST /user/feedback` (G-153): the signed-in person's words for the
/// people who run this installation. Plain text: nothing in it is markup,
/// a link or a header for the mail it becomes. The person is the session's,
/// never a field.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "account/")]
pub struct SendFeedbackRequest {
    /// [`FEEDBACK_MESSAGE_MIN_CHARS`] to [`FEEDBACK_MESSAGE_MAX_CHARS`]
    /// characters.
    #[validate(length(min = 10, max = 2000))]
    pub message: String,
    /// The page the person was on: the app's path, without the query and
    /// the fragment (the core cuts both and drops what is no path).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(max = 200))]
    #[ts(optional)]
    pub page: Option<String>,
    /// The web's version as it shows it (the core drops what is no
    /// version).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(max = 40))]
    #[ts(optional)]
    pub version: Option<String>,
}

// No derive: the text is the person's and stays out of every log.
impl std::fmt::Debug for SendFeedbackRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendFeedbackRequest")
            .field("message", &"<redacted>")
            .field("page", &self.page.as_ref().map(|_| "<redacted>"))
            .field("version", &self.version)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct SendFeedbackResponse {
    /// The mail was handed over for at least one platform admin.
    pub sent: bool,
    /// How many more the person may send today
    /// ([`FEEDBACK_PER_PERSON_PER_DAY`]).
    pub left_today: u32,
}

/// One accepted version of the legal texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct ExportedConsent {
    pub version: String,
    pub accepted_at: String,
}

/// A workspace the person belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct ExportedWorkspace {
    pub id: String,
    pub name: String,
    /// `owner`, `admin`, `member` or `guest`.
    pub role: String,
    pub joined_at: String,
}

/// A ticket the person reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct ExportedTicket {
    pub id: String,
    pub project_id: String,
    pub key: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub created_at: String,
}

/// A comment the person wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct ExportedComment {
    pub id: String,
    pub ticket_id: String,
    pub body: String,
    pub created_at: String,
}

/// Time the person logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct ExportedWorkLog {
    pub id: String,
    pub ticket_id: String,
    pub minutes: i64,
    pub note: Option<String>,
    pub logged_at: String,
}

/// The person's profile picture in the export (pp1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct ExportedProfilePicture {
    /// One of [`crate::user::AVATAR_CONTENT_TYPES`].
    pub content_type: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub content_base64: String,
}

/// `GET /user/account/export`: the file
/// `athenos-export-YYYY-MM-DD.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "account/")]
pub struct AccountExport {
    /// [`EXPORT_FORMAT`].
    pub format: String,
    /// [`EXPORT_VERSION`].
    pub version: u32,
    pub exported_at: String,
    pub profile: UserProfileResponse,
    /// The profile picture (pp1); absent without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub profile_picture: Option<ExportedProfilePicture>,
    /// `null` when the person never changed a setting.
    pub settings: Option<UserSettingsResponse>,
    pub legal_consents: Vec<ExportedConsent>,
    pub workspaces: Vec<ExportedWorkspace>,
    pub tickets: Vec<ExportedTicket>,
    pub comments: Vec<ExportedComment>,
    pub work_logs: Vec<ExportedWorkLog>,
    /// A list stopped at [`EXPORT_MAX_ROWS`] or [`EXPORT_MAX_BYTES`].
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_password_never_prints() {
        let req: DeleteAccountRequest =
            serde_json::from_value(json!({ "password": "hunter2-hunter2" })).unwrap();
        assert!(!format!("{req:?}").contains("hunter2"));
        assert!(serde_json::from_value::<DeleteAccountRequest>(
            json!({ "password": "x", "now": true })
        )
        .is_err());
    }

    #[test]
    fn a_check_without_blockers_allows() {
        let mut check = AccountDeletionCheck {
            blocking_workspaces: Vec::new(),
            deleted_with_account: vec![WorkspaceRef {
                id: "w".into(),
                name: "Solo".into(),
                member_count: 1,
            }],
            last_platform_admin: false,
        };
        assert!(check.allowed());
        check.last_platform_admin = true;
        assert!(!check.allowed());
    }

    #[test]
    fn neither_password_of_a_change_prints_and_unknown_fields_are_refused() {
        let req: ChangePasswordRequest = serde_json::from_value(json!({
            "current_password": "old-secret-1A",
            "new_password": "new-secret-2B"
        }))
        .unwrap();
        let printed = format!("{req:?}");
        assert!(!printed.contains("old-secret") && !printed.contains("new-secret"));
        assert!(validator::Validate::validate(&req).is_ok());
        assert!(serde_json::from_value::<ChangePasswordRequest>(json!({
            "current_password": "a", "new_password": "b", "keep_sessions": true
        }))
        .is_err());
        let empty: ChangePasswordRequest =
            serde_json::from_value(json!({ "current_password": "", "new_password": "b" })).unwrap();
        assert!(validator::Validate::validate(&empty).is_err());
    }

    #[test]
    fn feedback_is_bounded_text_that_does_not_print_and_refuses_unknown_fields() {
        let req: SendFeedbackRequest = serde_json::from_value(json!({
            "message": "The board is slow today.",
            "page": "/app/board",
            "version": "0.13.0-30"
        }))
        .unwrap();
        assert!(validator::Validate::validate(&req).is_ok());
        let printed = format!("{req:?}");
        assert!(!printed.contains("board"), "{printed}");
        // The text alone is a request.
        let bare: SendFeedbackRequest =
            serde_json::from_value(json!({ "message": "Ten letters" })).unwrap();
        assert!(validator::Validate::validate(&bare).is_ok());
        assert_eq!(
            serde_json::to_value(&bare).unwrap(),
            json!({ "message": "Ten letters" })
        );
        // Nobody names the sender or a recipient.
        for extra in ["email", "to", "user_id", "subject"] {
            let mut body = json!({ "message": "The board is slow today." });
            body[extra] = json!("x");
            assert!(
                serde_json::from_value::<SendFeedbackRequest>(body).is_err(),
                "{extra}"
            );
        }
        // The bounds are the constants (the attributes take literals).
        let sized = |chars: usize, page: usize, version: usize| SendFeedbackRequest {
            message: "ä".repeat(chars),
            page: Some("p".repeat(page)),
            version: Some("v".repeat(version)),
        };
        let ok = sized(
            FEEDBACK_MESSAGE_MAX_CHARS,
            FEEDBACK_PAGE_MAX_CHARS,
            FEEDBACK_VERSION_MAX_CHARS,
        );
        assert!(validator::Validate::validate(&ok).is_ok());
        assert!(validator::Validate::validate(&sized(FEEDBACK_MESSAGE_MIN_CHARS, 0, 0)).is_ok());
        for bad in [
            sized(FEEDBACK_MESSAGE_MIN_CHARS - 1, 1, 1),
            sized(FEEDBACK_MESSAGE_MAX_CHARS + 1, 1, 1),
            sized(20, FEEDBACK_PAGE_MAX_CHARS + 1, 1),
            sized(20, 1, FEEDBACK_VERSION_MAX_CHARS + 1),
        ] {
            assert!(validator::Validate::validate(&bad).is_err());
        }
        const { assert!(FEEDBACK_PER_PERSON_PER_DAY < FEEDBACK_PER_PLATFORM_PER_DAY) };
    }

    #[test]
    fn the_deleted_person_is_a_marker_shown_in_the_readers_language() {
        assert!(is_deleted_person(DELETED_PERSON_MARKER));
        assert!(is_deleted_person(" [deleted-person] "));
        assert!(!is_deleted_person("Gelöschte Person"));
        assert!(!is_deleted_person("Ada"));
        assert_eq!(deleted_person_name(true), "Gelöschte Person");
        assert_eq!(deleted_person_name(false), "Deleted person");
        // No language's word is stored.
        assert!(DELETED_PERSON_MARKER.is_ascii());
        assert_ne!(DELETED_PERSON_MARKER, deleted_person_name(true));
    }

    #[test]
    fn an_absent_avatar_stays_absent() {
        // An export from before pp1 has no `profile_picture`.
        let old = json!({
            "format": EXPORT_FORMAT,
            "version": EXPORT_VERSION,
            "exported_at": "2026-11-17T00:00:00Z",
            "profile": {
                "id": "u",
                "email": "ada@example.com",
                "display_name": "Ada",
                "role": "user",
                "avatar_url": null,
                "last_login_at": null,
                "created_at": "2026-11-01T00:00:00Z"
            },
            "settings": null,
            "legal_consents": [],
            "workspaces": [],
            "tickets": [],
            "comments": [],
            "work_logs": [],
            "truncated": false
        });
        let export: AccountExport =
            serde_json::from_value(old.clone()).expect("an export without a picture");
        assert_eq!(export.profile_picture, None);
        assert_eq!(serde_json::to_value(&export).expect("serialise"), old);
        let picture = ExportedProfilePicture {
            content_type: "image/webp".into(),
            size_bytes: 3,
            sha256: "ab".repeat(32),
            content_base64: "AAAA".into(),
        };
        let with = AccountExport {
            profile_picture: Some(picture.clone()),
            ..export
        };
        let value = serde_json::to_value(&with).expect("serialise");
        assert_eq!(
            value["profile_picture"],
            serde_json::to_value(&picture).expect("picture")
        );
        assert_eq!(value["version"], json!(1));
    }
}
