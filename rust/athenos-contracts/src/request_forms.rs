//! Customer requests (CMP-7): a public form per project, the status link
//! that belongs to one request, and what the team sees of the customer.
//!
//! A **request form** belongs to one project and is off until an owner or
//! admin switches it on. Whoever has its address
//! (`/request/<`[`RequestFormResponse::public_key`]`>` in the web) writes a
//! name, a subject and a message without an account; the core makes a
//! ticket of it and answers its key and a **status key**, once. The status
//! key is the customer's whole credential: it is stored as a hash only,
//! travels in a body (never in a path or a query, so it reaches no log and
//! no referer) and opens exactly this one request, with the comments the
//! team marked [`CommentVisibility::Customer`] and nothing else of the
//! ticket.
//!
//! **Two switches, both off.** The platform flag [`REQUEST_FORM_FLAG`]
//! (missing counts as off) and the form's own `enabled`. While the flag is
//! off every public route answers `404`; with the form off only the form
//! does, the status links of requests already sent go on.
//!
//! Public routes (no session). Whatever does not fit is one and the same
//! `404 ATH-RES-001` with the same text: an unknown key, a form that is
//! off, a project that is archived or in the trash, the flag off; for the
//! status an unknown or revoked key and a ticket in the trash:
//!
//! - `GET  /public/request-forms/:key` ([`PublicRequestForm`])
//! - `POST /public/request-forms/:key/requests`
//!   ([`SubmitCustomerRequest`], `201` [`SubmittedCustomerRequest`])
//! - `POST /public/requests/status` ([`CustomerRequestStatusRequest`],
//!   [`CustomerRequestStatus`])
//! - `POST /public/requests/reply` ([`ReplyToCustomerRequest`],
//!   [`CustomerRequestStatus`] with the new reply in it)
//!
//! The team's routes:
//!
//! - `GET  /work/projects/:project_id/request-form` ([`RequestFormResponse`];
//!   a project without a form answers one that is off, `version` 0) and
//!   `PUT` of the same path ([`SetRequestFormRequest`]), both
//!   `workspace.settings.edit` (owners and admins)
//! - `POST /work/projects/:project_id/request-form/key`: a new address,
//!   the old one is dead at once; `workspace.settings.edit`, `404` before
//!   the form was saved once
//! - `GET  /work/tickets/:id/customer` ([`TicketCustomerResponse`]): whoever
//!   reads the ticket; the e-mail only for who may edit it
//! - `POST /work/tickets/:id/customer/link` ([`TicketCustomerLinkResponse`]):
//!   a new status link, the old one is dead; `DELETE` of the same path
//!   revokes it without a new one. Both `ticket.edit`; `404` on a ticket
//!   that is no customer request.
//!
//! Refusals beside the `404`: `400 ATH-VAL-001` with `details.field` for a
//! value out of bounds; `422` [`REQUEST_TRAP_CODE`] when
//! [`SubmitCustomerRequest::website`] is not empty; `429 ATH-RATE-001` with
//! `Retry-After`, `details.retry_after_seconds` and `details.reason`
//! [`REQUEST_ADDRESS_LIMIT_REASON`], [`REQUEST_DAY_LIMIT_REASON`] or
//! [`REQUEST_REPLY_LIMIT_REASON`]; `409 ATH-RES-002` with `details.reason`
//! [`REQUEST_REPLIES_USED_UP_REASON`] or [`REQUEST_CLOSED_REASON`] for a
//! reply that is not taken any more ([`CustomerRequestStatus::can_reply`]
//! says so before); `409 ATH-RES-003` with `details.current` when a form's
//! `expected_version` is stale.
//!
//! The texts of a customer stay in the installation: an integration and a
//! mail about a customer request name its key, its status and a link, never
//! the subject, the message, the name or the e-mail.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// The platform's switch. Off, and off when it is missing.
pub const REQUEST_FORM_FLAG: &str = "public.request_form";

/// The customer's name, after trimming (one line, at least one character).
pub const REQUEST_NAME_MAX_CHARS: usize = 80;
/// The customer's e-mail (optional).
pub const REQUEST_EMAIL_MAX_CHARS: usize = 254;
/// The subject, after trimming (one line).
pub const REQUEST_SUBJECT_MIN_CHARS: usize = 3;
pub const REQUEST_SUBJECT_MAX_CHARS: usize = 120;
/// The message, after trimming; a reply has the same bounds.
pub const REQUEST_MESSAGE_MIN_CHARS: usize = 2;
pub const REQUEST_MESSAGE_MAX_CHARS: usize = 4000;
/// A form's title, after trimming (one line). Empty: the page uses its own.
pub const REQUEST_FORM_TITLE_MAX_CHARS: usize = 80;
/// A form's introduction: plain text, line breaks allowed.
pub const REQUEST_FORM_INTRO_MAX_CHARS: usize = 1000;

/// The largest body of a public request route, in bytes. Smaller than any
/// other JSON body's limit.
pub const REQUEST_BODY_MAX_BYTES: usize = 32 * 1024;

/// Letters and digits of a form's public key.
pub const REQUEST_FORM_KEY_CHARS: usize = 22;
/// Letters and digits of a status key.
pub const REQUEST_STATUS_KEY_CHARS: usize = 40;

/// Requests of one address in ten minutes.
pub const REQUESTS_PER_ADDRESS_PER_TEN_MINUTES: u32 = 5;
/// Requests of one address in a day.
pub const REQUESTS_PER_ADDRESS_PER_DAY: u32 = 20;
/// Requests of one form per day (UTC).
pub const REQUESTS_PER_FORM_PER_DAY: u32 = 100;
/// Requests of all forms of one workspace per day (UTC).
pub const REQUESTS_PER_WORKSPACE_PER_DAY: u32 = 300;
/// The emergency brake of the whole installation per day (UTC). High on
/// purpose: a low one would let one person switch off everybody's forms.
pub const REQUESTS_PER_PLATFORM_PER_DAY: u32 = 5000;
/// A customer's replies to one request in an hour.
pub const REQUEST_REPLIES_PER_HOUR: u32 = 10;
/// A customer's replies to one request in all.
pub const REQUEST_REPLIES_MAX: u32 = 100;
/// The most comments a status answer holds (the newest).
pub const REQUEST_STATUS_COMMENTS_MAX: usize = 200;

/// `422`: the field nobody sees was filled in.
pub const REQUEST_TRAP_CODE: &str = "ATH-REQUEST-001";
/// `422`: a comment never changes who reads it (`visibility` in a `PATCH`).
pub const COMMENT_VISIBILITY_FIXED_CODE: &str = "ATH-COMMENT-001";
/// `details.reason` of the `429` for one address.
pub const REQUEST_ADDRESS_LIMIT_REASON: &str = "address_limit";
/// `details.reason` of the `429` when the day is full.
pub const REQUEST_DAY_LIMIT_REASON: &str = "day_limit";
/// `details.reason` of the `429` for a request's replies.
pub const REQUEST_REPLY_LIMIT_REASON: &str = "reply_limit";
/// `details.reason` of the `409` past [`REQUEST_REPLIES_MAX`].
pub const REQUEST_REPLIES_USED_UP_REASON: &str = "replies_used_up";
/// `details.reason` of the `409` for a reply into an archived project.
pub const REQUEST_CLOSED_REASON: &str = "closed";
/// `details.reason` of the `400` for `visibility: "customer"` on a ticket
/// that is no customer request.
pub const NOT_A_CUSTOMER_REQUEST_REASON: &str = "not_a_customer_request";

/// Who reads a comment beside the people of the project.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, ToSchema, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "request_forms/")]
pub enum CommentVisibility {
    /// Everybody with access to the project, guests too. The default.
    #[default]
    Internal,
    /// The customer as well, on the page of their status link.
    Customer,
}

impl CommentVisibility {
    pub const ALL: [Self; 2] = [Self::Internal, Self::Customer];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::Customer => "customer",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == value)
    }
}

/// The language the customer used the form in.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, ToSchema, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "request_forms/")]
pub enum RequestLanguage {
    #[default]
    De,
    En,
}

impl RequestLanguage {
    pub const ALL: [Self; 2] = [Self::De, Self::En];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::De => "de",
            Self::En => "en",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.as_str() == value)
    }
}

/// Where a request stands, as its customer reads it: the ticket's status by
/// its category, a blocked one is in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "request_forms/")]
pub enum CustomerRequestState {
    Received,
    InProgress,
    Done,
}

/// The bounds of a request, so the form need not know them.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct RequestLimits {
    pub name_max_chars: usize,
    pub email_max_chars: usize,
    pub subject_min_chars: usize,
    pub subject_max_chars: usize,
    pub message_min_chars: usize,
    pub message_max_chars: usize,
}

impl RequestLimits {
    pub const CURRENT: Self = Self {
        name_max_chars: REQUEST_NAME_MAX_CHARS,
        email_max_chars: REQUEST_EMAIL_MAX_CHARS,
        subject_min_chars: REQUEST_SUBJECT_MIN_CHARS,
        subject_max_chars: REQUEST_SUBJECT_MAX_CHARS,
        message_min_chars: REQUEST_MESSAGE_MIN_CHARS,
        message_max_chars: REQUEST_MESSAGE_MAX_CHARS,
    };
}

/// `GET /public/request-forms/:key`. No project, no person, no id.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct PublicRequestForm {
    /// Plain text; empty: the page uses its own title.
    pub title: String,
    /// Plain text with line breaks; may be empty.
    pub intro: String,
    pub workspace_name: String,
    pub limits: RequestLimits,
}

/// `POST /public/request-forms/:key/requests`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "request_forms/")]
pub struct SubmitCustomerRequest {
    pub name: String,
    /// So the team can answer outside Athenos. Athenos sends nothing to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub email: Option<String>,
    pub subject: String,
    pub message: String,
    pub language: RequestLanguage,
    /// A field the page hides from people: a program fills it in. Anything
    /// in it is `422` [`REQUEST_TRAP_CODE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub website: Option<String>,
}

/// What a stranger wrote is in no log line.
impl fmt::Debug for SubmitCustomerRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubmitCustomerRequest")
            .field("language", &self.language)
            .finish_non_exhaustive()
    }
}

/// The answer to a request (`201`): the only time the status key is shown.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct SubmittedCustomerRequest {
    /// The ticket's key (`HELP-12`), to name the request by.
    pub key: String,
    /// [`REQUEST_STATUS_KEY_CHARS`] letters and digits. The web puts it
    /// behind the `#` of `/request/status`.
    pub status_key: String,
}

impl fmt::Debug for SubmittedCustomerRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubmittedCustomerRequest")
            .field("key", &self.key)
            .field("status_key", &"<redacted>")
            .finish()
    }
}

/// `POST /public/requests/status`: a read that carries its key in the body.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "request_forms/")]
pub struct CustomerRequestStatusRequest {
    pub status_key: String,
}

impl fmt::Debug for CustomerRequestStatusRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CustomerRequestStatusRequest(<redacted>)")
    }
}

/// One comment as the customer reads it: plain text (a mention is the
/// name, a picture its file's name). Who of the team wrote it is not said,
/// the page names the workspace.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct CustomerRequestComment {
    pub body: String,
    /// RFC 3339.
    pub created_at: String,
    /// The customer's own reply.
    pub from_customer: bool,
}

/// Everything the status page shows: the subject and the message as they
/// were sent (never the ticket's title or description, which the team may
/// have changed), where it stands and the comments for the customer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct CustomerRequestStatus {
    pub key: String,
    pub workspace_name: String,
    pub subject: String,
    pub message: String,
    /// RFC 3339.
    pub created_at: String,
    pub state: CustomerRequestState,
    /// Oldest first, at most [`REQUEST_STATUS_COMMENTS_MAX`] (the newest).
    pub comments: Vec<CustomerRequestComment>,
    /// A reply is taken: the project is not archived and the request has
    /// fewer than [`REQUEST_REPLIES_MAX`] replies. A done request takes
    /// one too and stays done until somebody of the team opens it again.
    pub can_reply: bool,
}

/// `POST /public/requests/reply`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "request_forms/")]
pub struct ReplyToCustomerRequest {
    pub status_key: String,
    pub message: String,
}

impl fmt::Debug for ReplyToCustomerRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ReplyToCustomerRequest(<redacted>)")
    }
}

/// A project's form, as its settings show it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct RequestFormResponse {
    pub project_id: String,
    /// The platform's switch ([`REQUEST_FORM_FLAG`]). `false`: the form
    /// answers nobody, whatever `enabled` says, and the settings hide it.
    pub available: bool,
    pub enabled: bool,
    /// The last part of the form's address; `null` before the first save.
    pub public_key: Option<String>,
    pub title: String,
    pub intro: String,
    /// The queue a request starts in (its status); `null`: the status
    /// "open". Also `null` after the queue was deleted.
    pub queue_id: Option<String>,
    /// The key of a ticket type; `null`: the workspace's default.
    pub ticket_type: Option<String>,
    /// Who hears of a new request; when they are no member any more, the
    /// project's lead does.
    pub responsible_id: Option<String>,
    /// Requests taken today (UTC) by this form and by all forms of the
    /// workspace, and how many a day takes.
    pub used_today: u32,
    pub day_limit: u32,
    pub workspace_used_today: u32,
    pub workspace_day_limit: u32,
    /// RFC 3339; `null` before the first save.
    pub updated_at: Option<String>,
    /// For `PUT` (`expected_version`); 0 before the first save.
    pub version: i64,
}

/// `PUT /work/projects/:project_id/request-form`: the whole form. The first
/// save makes its address.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "request_forms/")]
pub struct SetRequestFormRequest {
    /// `version` of the form as the client last read it.
    pub expected_version: i64,
    pub enabled: bool,
    pub title: String,
    pub intro: String,
    /// A queue of the workspace that covers the project.
    pub queue_id: Option<String>,
    /// The key of a ticket type of the workspace.
    pub ticket_type: Option<String>,
    /// A member of the workspace.
    pub responsible_id: Option<String>,
}

/// The customer of a ticket.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct TicketCustomer {
    pub name: String,
    /// `null` when none was given, and for who may not edit the ticket
    /// ([`Self::email_hidden`]).
    pub email: Option<String>,
    /// There is an e-mail the caller may not read.
    pub email_hidden: bool,
    pub language: RequestLanguage,
    /// RFC 3339; when the request was sent.
    pub created_at: String,
    /// The status link works; `false` after it was revoked.
    pub link_active: bool,
}

impl fmt::Debug for TicketCustomer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TicketCustomer")
            .field("created_at", &self.created_at)
            .field("link_active", &self.link_active)
            .finish_non_exhaustive()
    }
}

/// `GET /work/tickets/:id/customer`, and the answer of
/// `DELETE …/customer/link`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct TicketCustomerResponse {
    /// `null`: the ticket is no customer request.
    pub customer: Option<TicketCustomer>,
}

/// `POST /work/tickets/:id/customer/link`: the new status key, shown once.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "request_forms/")]
pub struct TicketCustomerLinkResponse {
    pub customer: TicketCustomer,
    pub status_key: String,
}

impl fmt::Debug for TicketCustomerLinkResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TicketCustomerLinkResponse")
            .field("customer", &self.customer)
            .field("status_key", &"<redacted>")
            .finish()
    }
}

fn is_key(value: &str, chars: usize) -> bool {
    value.len() == chars && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Whether `value` can be a form's public key.
pub fn is_form_key(value: &str) -> bool {
    is_key(value, REQUEST_FORM_KEY_CHARS)
}

/// Whether `value` can be a status key.
pub fn is_status_key(value: &str) -> bool {
    is_key(value, REQUEST_STATUS_KEY_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn submit() -> serde_json::Value {
        json!({ "name": "Ada", "subject": "Login", "message": "It fails", "language": "de" })
    }

    #[test]
    fn a_request_needs_no_email_and_refuses_what_it_does_not_know() {
        let parsed: SubmitCustomerRequest = serde_json::from_value(submit()).unwrap();
        assert_eq!(parsed.email, None);
        assert_eq!(parsed.website, None);
        // Forwarded as sent: no `null`s for what was left out.
        assert_eq!(serde_json::to_value(&parsed).unwrap(), submit());
        for extra in ["priority", "project_id", "reporter_id", "visibility"] {
            let mut body = submit();
            body[extra] = json!("x");
            assert!(
                serde_json::from_value::<SubmitCustomerRequest>(body).is_err(),
                "{extra}"
            );
        }
        let mut other = submit();
        other["language"] = json!("fr");
        assert!(serde_json::from_value::<SubmitCustomerRequest>(other).is_err());
        assert!(serde_json::from_value::<CustomerRequestStatusRequest>(
            json!({ "status_key": "a", "ticket_id": "b" })
        )
        .is_err());
        assert!(serde_json::from_value::<ReplyToCustomerRequest>(
            json!({ "status_key": "a", "message": "b", "from_customer": false })
        )
        .is_err());
    }

    #[test]
    fn what_a_stranger_wrote_and_the_status_key_are_never_printed() {
        const SECRET: &str = "Zy9XwVuTsRqPoNmLkJiHgFeDcBa0123456789AbC";
        let mut body = submit();
        for field in ["name", "email", "subject", "message", "website"] {
            body[field] = json!(SECRET);
        }
        let customer = TicketCustomer {
            name: SECRET.into(),
            email: Some(SECRET.into()),
            email_hidden: false,
            language: RequestLanguage::De,
            created_at: "2026-12-23T00:00:00Z".into(),
            link_active: true,
        };
        let printed = [
            format!(
                "{:?}",
                serde_json::from_value::<SubmitCustomerRequest>(body).unwrap()
            ),
            format!(
                "{:?}",
                SubmittedCustomerRequest {
                    key: "HELP-1".into(),
                    status_key: SECRET.into(),
                }
            ),
            format!(
                "{:?}",
                CustomerRequestStatusRequest {
                    status_key: SECRET.into(),
                }
            ),
            format!(
                "{:?}",
                ReplyToCustomerRequest {
                    status_key: SECRET.into(),
                    message: SECRET.into(),
                }
            ),
            format!(
                "{:?}",
                TicketCustomerLinkResponse {
                    customer: customer.clone(),
                    status_key: SECRET.into(),
                }
            ),
            format!(
                "{:?}",
                TicketCustomerResponse {
                    customer: Some(customer),
                }
            ),
        ];
        for line in printed {
            assert!(!line.contains(SECRET), "{line}");
        }
    }

    #[test]
    fn a_key_is_letters_and_digits_of_its_own_length() {
        assert!(is_form_key(&"a".repeat(REQUEST_FORM_KEY_CHARS)));
        assert!(is_status_key(&"Z9".repeat(REQUEST_STATUS_KEY_CHARS / 2)));
        for bad in [
            String::new(),
            "a".repeat(REQUEST_FORM_KEY_CHARS - 1),
            "a".repeat(REQUEST_FORM_KEY_CHARS + 1),
            format!("{}/", "a".repeat(REQUEST_FORM_KEY_CHARS - 1)),
            "ä".repeat(REQUEST_FORM_KEY_CHARS / 2),
        ] {
            assert!(!is_form_key(&bad), "{bad}");
            assert!(!is_status_key(&bad), "{bad}");
        }
    }

    #[test]
    fn every_wire_name_parses_back() {
        for v in CommentVisibility::ALL {
            assert_eq!(CommentVisibility::parse(v.as_str()), Some(v));
            assert_eq!(serde_json::to_value(v).unwrap(), json!(v.as_str()));
        }
        for l in RequestLanguage::ALL {
            assert_eq!(RequestLanguage::parse(l.as_str()), Some(l));
            assert_eq!(serde_json::to_value(l).unwrap(), json!(l.as_str()));
        }
        assert_eq!(CommentVisibility::default(), CommentVisibility::Internal);
        assert_eq!(CommentVisibility::parse("public"), None);
    }

    /// The largest request a page can send fits its body limit: every
    /// character four bytes.
    #[test]
    fn the_largest_request_fits_the_body_limit() {
        let wide = |chars: usize| "\u{1F600}".repeat(chars);
        let body = serde_json::to_vec(&json!({
            "name": wide(REQUEST_NAME_MAX_CHARS),
            "email": "a".repeat(REQUEST_EMAIL_MAX_CHARS),
            "subject": wide(REQUEST_SUBJECT_MAX_CHARS),
            "message": wide(REQUEST_MESSAGE_MAX_CHARS),
            "language": "de",
            "website": "",
        }))
        .unwrap();
        assert!(body.len() < REQUEST_BODY_MAX_BYTES, "{}", body.len());
    }
}
