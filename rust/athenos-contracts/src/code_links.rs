//! Code connections of a workspace and a ticket's development links
//! (G-021): GitHub tells Athenos about branches, commits and pull requests
//! that name a ticket.
//!
//! A **code connection** is the receiving end of a plain GitHub webhook: no
//! GitHub App, and Athenos never calls GitHub. "Connect GitHub" mints an
//! address ([`CodeConnectionResponse::hook_path`], below the public API
//! origin) and a secret ([`CODE_HOOK_SECRET_PREFIX`], shown once, stored
//! sealed like an integration's signing secret). An owner or admin enters
//! both in the repository's or organisation's webhook settings, with the
//! content type `application/json` and the events *Pushes* and *Pull
//! requests*.
//!
//! The entrance (`POST /api/v1/hooks/github/:connection_id`, public: no
//! session, no cookie, no same-origin rule) takes only this:
//!
//! - [`GITHUB_EVENT_HEADER`] one of [`CodeHookEvent`] (anything else is
//!   acknowledged and dropped, nothing is stored);
//! - [`GITHUB_DELIVERY_HEADER`] a GUID; a delivery that was taken in whole
//!   before answers [`CodeHookOutcome::Duplicate`] and changes nothing
//!   (GitHub's "Redeliver" sends the same GUID: it repeats only what was
//!   not finished);
//! - [`GITHUB_SIGNATURE_HEADER`] `sha256=<hex HMAC-SHA256 of the raw
//!   body>`, keyed with the connection's secret and compared in constant
//!   time; a missing or wrong one is a `401` and nothing is read from the
//!   body;
//! - a body of at most [`CODE_HOOK_MAX_BYTES`] (this route's own limit; a
//!   `413` past it), at most [`CODE_HOOK_PER_MINUTE`] deliveries per
//!   connection and minute (`429`).
//!
//! Ticket keys (`WEB-12`, a moved ticket's old key too) are read from a
//! branch's name, a commit's message, and a pull request's title, text and
//! branch. Each match is one **link** of the ticket ([`CodeLinkResponse`]):
//! of the payload only the repository's name, the reference, its address,
//! one line of title, the state, the login and a time are kept; never the
//! diff, the files, an e-mail address or the payload itself.
//!
//! A merged pull request moves its tickets to
//! [`CodeConnectionResponse::merge_status`] only when the connection names
//! one (off by default). The move asks what a person's would: it is made
//! with the rights of whoever switched it on, through the workflow and its
//! rules; a ticket a rule holds back stays where it is, and the delivery
//! says so ([`CodeDeliveryResponse::status_refused`]).
//!
//! Routes (every response is `{ "data": … }`, request bodies refuse
//! unknown fields). The settings are `workspace.settings.edit` (owners and
//! admins), reads included; a ticket's links are read by whoever reads the
//! ticket:
//!
//! - `GET    /work/workspaces/:workspace_id/code-connections`
//! - `POST   /work/workspaces/:workspace_id/code-connections`
//! - `PATCH  /work/workspaces/:workspace_id/code-connections/:connection_id`
//! - `DELETE /work/workspaces/:workspace_id/code-connections/:connection_id`
//!   (its links and its log go with it)
//! - `POST   /work/workspaces/:workspace_id/code-connections/:connection_id/secret`
//!   (a new secret, shown once; the old one stops at once)
//! - `GET    /work/workspaces/:workspace_id/code-connections/:connection_id/deliveries`
//! - `GET    /work/tickets/:id/code-links`
//!
//! Refusals: `409 ATH-RES-002` with `details.reason = "limit"` past
//! [`CODE_CONNECTION_MAX_PER_WORKSPACE`]; `409 ATH-RES-003` with
//! `details.current` when `expected_version` is stale; `400 ATH-VAL-001`
//! with `details.field`; `403 ATH-FEAT-001` with `details.reason =
//! "integrations_not_configured"` when the server has no key to store
//! secrets with.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::patch::Patch;

/// The most code connections a workspace may hold.
pub const CODE_CONNECTION_MAX_PER_WORKSPACE: usize = 10;
/// A connection's name, after trimming (one line).
pub const CODE_CONNECTION_NAME_MAX_CHARS: usize = 80;
/// The largest webhook body taken, in bytes. The host's call envelope
/// between the edge and the core is JSON and takes 2 MiB; the body travels
/// in it as base64.
pub const CODE_HOOK_MAX_BYTES: usize = 1024 * 1024;
/// Deliveries per connection and minute.
pub const CODE_HOOK_PER_MINUTE: u32 = 120;
/// Deliveries the settings list per connection (the newest).
pub const CODE_DELIVERY_LOG_SIZE: usize = 50;
/// Links a ticket lists (the newest).
pub const CODE_LINKS_PER_TICKET: usize = 100;
/// Commits of one push that are read (the newest).
pub const CODE_PUSH_MAX_COMMITS: usize = 100;
/// Different ticket keys one delivery may name; further ones are dropped.
pub const CODE_KEYS_PER_DELIVERY: usize = 20;
/// A link's title: the first line, cut to this many characters.
pub const CODE_LINK_TITLE_MAX_CHARS: usize = 200;

/// `sha256=<hex HMAC-SHA256 of the raw body>`.
pub const GITHUB_SIGNATURE_HEADER: &str = "X-Hub-Signature-256";
/// The event's name ([`CodeHookEvent::as_str`]).
pub const GITHUB_EVENT_HEADER: &str = "X-GitHub-Event";
/// The delivery's GUID; a redelivery from GitHub carries the same one.
pub const GITHUB_DELIVERY_HEADER: &str = "X-GitHub-Delivery";
/// The prefix of a connection's secret (and 40 letters and digits).
pub const CODE_HOOK_SECRET_PREFIX: &str = "athook_";
/// Below the API prefix; the connection's id follows.
pub const GITHUB_HOOK_PATH: &str = "/hooks/github/";

/// Who sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "code_links/")]
pub enum CodeProvider {
    Github,
}

impl CodeProvider {
    pub const ALL: [Self; 1] = [Self::Github];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == value)
    }
}

/// The events that are read. `ping` is GitHub's test of a new webhook.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "code_links/")]
pub enum CodeHookEvent {
    Ping,
    Push,
    PullRequest,
}

impl CodeHookEvent {
    pub const ALL: [Self; 3] = [Self::Ping, Self::Push, Self::PullRequest];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ping => "ping",
            Self::Push => "push",
            Self::PullRequest => "pull_request",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.as_str() == value)
    }
}

/// What became of a delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "code_links/")]
pub enum CodeHookOutcome {
    /// Taken in, not finished: the core stopped in the middle. GitHub's
    /// "Redeliver" finishes it.
    Received,
    /// Read; `links` tells how many links it wrote (none: it named no
    /// ticket of the workspace).
    Processed,
    /// GitHub's test of the webhook.
    Ping,
    /// The connection is switched off: acknowledged, nothing read.
    Disabled,
    /// Signed, but not a body this event has.
    Invalid,
    /// This GUID was taken in whole before. Only an answer, never a row of
    /// the log.
    Duplicate,
}

impl CodeHookOutcome {
    pub const ALL: [Self; 6] = [
        Self::Received,
        Self::Processed,
        Self::Ping,
        Self::Disabled,
        Self::Invalid,
        Self::Duplicate,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Received => "received",
            Self::Processed => "processed",
            Self::Ping => "ping",
            Self::Disabled => "disabled",
            Self::Invalid => "invalid",
            Self::Duplicate => "duplicate",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.as_str() == value)
    }
}

/// Why the entrance last turned a request away before reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "code_links/")]
pub enum CodeHookRefusal {
    /// No signature, or one made with another secret (the secret in
    /// GitHub is not this connection's).
    Signature,
    /// More than [`CODE_HOOK_PER_MINUTE`] deliveries in a minute.
    RateLimited,
}

impl CodeHookRefusal {
    pub const ALL: [Self; 2] = [Self::Signature, Self::RateLimited];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Signature => "signature",
            Self::RateLimited => "rate_limited",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.as_str() == value)
    }
}

/// What a link points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "code_links/")]
pub enum CodeLinkKind {
    Branch,
    Commit,
    PullRequest,
}

impl CodeLinkKind {
    pub const ALL: [Self; 3] = [Self::Branch, Self::Commit, Self::PullRequest];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Branch => "branch",
            Self::Commit => "commit",
            Self::PullRequest => "pull_request",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == value)
    }
}

/// A link's state. A branch is `open` or `deleted`, a commit `pushed`, a
/// pull request `open`, `draft`, `closed` (without a merge) or `merged`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "code_links/")]
pub enum CodeLinkState {
    Open,
    Draft,
    Closed,
    Merged,
    Deleted,
    Pushed,
}

impl CodeLinkState {
    pub const ALL: [Self; 6] = [
        Self::Open,
        Self::Draft,
        Self::Closed,
        Self::Merged,
        Self::Deleted,
        Self::Pushed,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Draft => "draft",
            Self::Closed => "closed",
            Self::Merged => "merged",
            Self::Deleted => "deleted",
            Self::Pushed => "pushed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.as_str() == value)
    }
}

/// A code connection as the settings show it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct CodeConnectionResponse {
    pub id: String,
    pub workspace_id: String,
    pub provider: CodeProvider,
    pub name: String,
    /// Switched off: deliveries are acknowledged and dropped.
    pub enabled: bool,
    /// The webhook's address below the public origin of the API
    /// (`/api/v1/hooks/github/<id>`); the web puts its own origin in front.
    pub hook_path: String,
    /// The secret's last four characters (`athook_…3fQa`).
    pub secret_hint: String,
    /// The status key a merged pull request moves its tickets to; `null`:
    /// a merge moves nothing (the default).
    pub merge_status: Option<String>,
    /// Who named `merge_status`: the move is made with this person's
    /// rights.
    pub merge_status_by: Option<String>,
    /// The last delivery that was signed and taken in.
    pub last_delivery_at: Option<String>,
    /// The last request the entrance turned away, at most one a minute is
    /// noted.
    pub last_refused_at: Option<String>,
    pub last_refusal: Option<CodeHookRefusal>,
    pub created_at: String,
    pub updated_at: String,
    pub created_by: Option<String>,
    /// For `PATCH` (`expected_version`).
    pub version: i64,
}

/// `GET /work/workspaces/:workspace_id/code-connections`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct WorkspaceCodeConnectionsResponse {
    /// Newest first.
    pub connections: Vec<CodeConnectionResponse>,
    /// The server can store secrets (a key is set). Without it nothing can
    /// be connected; the page says so.
    pub configured: bool,
}

/// `POST /work/workspaces/:workspace_id/code-connections`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "code_links/")]
pub struct CreateCodeConnectionRequest {
    pub provider: CodeProvider,
    /// What the settings call it, for instance the repository's name.
    pub name: String,
}

/// The answer to a create (`201`): the only time the secret is shown.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct CodeConnectionCreatedResponse {
    pub connection: CodeConnectionResponse,
    pub secret: String,
}

/// `PATCH …/code-connections/:connection_id`: the named parts change, on
/// the version the edit was made from.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "code_links/")]
pub struct UpdateCodeConnectionRequest {
    /// `version` of the connection as the client last read it.
    pub expected_version: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub enabled: Option<bool>,
    /// A status key of the workspace: a merged pull request moves its
    /// tickets there, with the caller's rights. `null` switches it off.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    #[schema(value_type = Option<String>)]
    pub merge_status: Patch<String>,
}

/// `POST …/code-connections/:connection_id/secret`: the new secret, shown
/// once.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct CodeConnectionSecretResponse {
    pub connection: CodeConnectionResponse,
    pub secret: String,
}

/// `DELETE …/code-connections/:connection_id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct DeleteCodeConnectionResponse {
    pub id: String,
}

/// One delivery of the log: what was signed and taken in. No payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct CodeDeliveryResponse {
    pub id: String,
    pub connection_id: String,
    /// GitHub's GUID of the delivery, as its own log shows it.
    pub delivery: String,
    pub event: CodeHookEvent,
    /// A pull request's action (`opened`, `closed`, …).
    pub action: Option<String>,
    /// `owner/name`.
    pub repository: Option<String>,
    pub outcome: CodeHookOutcome,
    /// Links written (new or changed).
    pub links: i32,
    /// Tickets a merge moved to the connection's status.
    pub status_changes: i32,
    /// Tickets a merge did not move: a rule of the workflow, a right that
    /// is missing, or an edit at the same moment.
    pub status_refused: i32,
    pub received_at: String,
}

/// `GET …/code-connections/:connection_id/deliveries`: the newest
/// [`CODE_DELIVERY_LOG_SIZE`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct CodeDeliveriesResponse {
    pub deliveries: Vec<CodeDeliveryResponse>,
}

/// A branch, a commit or a pull request that names the ticket.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct CodeLinkResponse {
    pub id: String,
    pub kind: CodeLinkKind,
    pub provider: CodeProvider,
    /// `owner/name`.
    pub repository: String,
    /// The branch's name, the commit's full hash, or the pull request's
    /// number.
    pub reference: String,
    /// An `https` address at the provider.
    pub url: String,
    /// One line: the commit message's first, the pull request's title;
    /// `null` for a branch.
    pub title: Option<String>,
    pub state: CodeLinkState,
    /// The login at the provider: who pushed, wrote or opened it.
    pub author_login: Option<String>,
    /// The provider's time: the commit's, the pull request's last change,
    /// the push.
    pub occurred_at: String,
}

/// `GET /work/tickets/:id/code-links`: newest first, at most
/// [`CODE_LINKS_PER_TICKET`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct TicketCodeLinksResponse {
    pub links: Vec<CodeLinkResponse>,
    /// The ticket has more than are listed.
    pub more: bool,
    /// The ticket's workspace has a code connection. Without one no ticket
    /// of it has links, and a client need not ask for the next ticket's.
    pub connected: bool,
}

/// The edge's one call to the core for a delivery (`POST
/// /public/hooks/github/:connection_id`, never on the public edge as it
/// is): the headers it checked for shape and the raw body, base64.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CodeHookCall {
    /// [`GITHUB_EVENT_HEADER`].
    pub event: CodeHookEvent,
    /// [`GITHUB_DELIVERY_HEADER`].
    pub delivery: String,
    /// [`GITHUB_SIGNATURE_HEADER`], as sent.
    pub signature: String,
    pub body_base64: String,
}

/// What the entrance answers GitHub (`200`; GitHub shows it in its log).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "code_links/")]
pub struct CodeHookReceipt {
    pub outcome: CodeHookOutcome,
    /// Links written.
    pub links: i32,
}

/// Whether `value` can be [`GITHUB_DELIVERY_HEADER`]: a GUID, at most 64
/// letters, digits and hyphens.
pub fn is_delivery_id(value: &str) -> bool {
    (8..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The 32 bytes of [`GITHUB_SIGNATURE_HEADER`] (`sha256=` and 64 hex
/// digits, either case), or `None` for anything else.
pub fn signature_bytes(header: &str) -> Option<[u8; 32]> {
    let hex = header.trim().strip_prefix("sha256=")?;
    // Digits only: `from_str_radix` alone would take a sign.
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (slot, pair) in out.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let text = std::str::from_utf8(pair).ok()?;
        *slot = u8::from_str_radix(text, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_patch_tells_an_absent_status_from_a_cleared_one() {
        let absent: UpdateCodeConnectionRequest =
            serde_json::from_value(json!({ "expected_version": 1 })).unwrap();
        assert!(absent.merge_status.is_absent());
        let cleared: UpdateCodeConnectionRequest =
            serde_json::from_value(json!({ "expected_version": 1, "merge_status": null })).unwrap();
        assert_eq!(cleared.merge_status, Patch::Null);
        let set: UpdateCodeConnectionRequest =
            serde_json::from_value(json!({ "expected_version": 1, "merge_status": "done" }))
                .unwrap();
        assert_eq!(set.merge_status, Patch::Value("done".to_string()));
        assert_eq!(
            serde_json::to_value(&absent).unwrap(),
            json!({ "expected_version": 1 })
        );
    }

    #[test]
    fn requests_refuse_fields_they_do_not_know() {
        assert!(serde_json::from_value::<CreateCodeConnectionRequest>(
            json!({ "provider": "github", "name": "web", "secret": "mine" })
        )
        .is_err());
        assert!(serde_json::from_value::<UpdateCodeConnectionRequest>(
            json!({ "expected_version": 1, "secret": "mine" })
        )
        .is_err());
        assert!(serde_json::from_value::<CreateCodeConnectionRequest>(
            json!({ "provider": "gitlab", "name": "web" })
        )
        .is_err());
    }

    #[test]
    fn a_signature_is_sha256_and_64_hex_digits() {
        let hex = "ab".repeat(32);
        assert_eq!(signature_bytes(&format!("sha256={hex}")), Some([0xab; 32]));
        assert_eq!(
            signature_bytes(&format!("sha256={}", hex.to_uppercase())),
            Some([0xab; 32])
        );
        for bad in [
            String::new(),
            hex.clone(),
            format!("sha1={hex}"),
            format!("sha256={}", &hex[..62]),
            format!("sha256={hex}00"),
            format!("sha256={}", "zz".repeat(32)),
            format!("sha256={}", "+1".repeat(32)),
        ] {
            assert_eq!(signature_bytes(&bad), None, "{bad}");
        }
    }

    #[test]
    fn a_delivery_id_is_a_short_plain_token() {
        assert!(is_delivery_id("72d3162e-cc78-11e3-81ab-4c9367dc0958"));
        for bad in [
            "",
            "short",
            "a b c d e f g h",
            &"a".repeat(65),
            "abc/../def1",
        ] {
            assert!(!is_delivery_id(bad), "{bad}");
        }
    }

    #[test]
    fn every_wire_name_parses_back() {
        for e in CodeHookEvent::ALL {
            assert_eq!(CodeHookEvent::parse(e.as_str()), Some(e));
            assert_eq!(serde_json::to_value(e).unwrap(), json!(e.as_str()));
        }
        for o in CodeHookOutcome::ALL {
            assert_eq!(CodeHookOutcome::parse(o.as_str()), Some(o));
            assert_eq!(serde_json::to_value(o).unwrap(), json!(o.as_str()));
        }
        for k in CodeLinkKind::ALL {
            assert_eq!(CodeLinkKind::parse(k.as_str()), Some(k));
            assert_eq!(serde_json::to_value(k).unwrap(), json!(k.as_str()));
        }
        for s in CodeLinkState::ALL {
            assert_eq!(CodeLinkState::parse(s.as_str()), Some(s));
            assert_eq!(serde_json::to_value(s).unwrap(), json!(s.as_str()));
        }
        for r in CodeHookRefusal::ALL {
            assert_eq!(CodeHookRefusal::parse(r.as_str()), Some(r));
            assert_eq!(serde_json::to_value(r).unwrap(), json!(r.as_str()));
        }
        for p in CodeProvider::ALL {
            assert_eq!(CodeProvider::parse(p.as_str()), Some(p));
        }
    }
}
