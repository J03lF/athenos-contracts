//! Personal access keys for scripts (CMP-18): what a person hands a script
//! instead of their session. The gateway parses request bodies with these
//! types before forwarding; the TypeScript in `src/generated/access_keys/`
//! is generated from them (see `tests/ts_bindings.rs`). Request bodies
//! refuse unknown fields.
//!
//! Every response is wrapped as `{ "data": … }`. Ids and timestamps travel
//! as strings (UUID, RFC 3339).
//!
//! A key belongs to one person and one workspace and never carries more
//! than that person may do there now (a platform admin counts as an
//! ordinary person). It is sent like a session: `Authorization: Bearer
//! athk_…`. The server keeps its SHA-256 and the last
//! [`ACCESS_KEY_HINT_CHARS`] characters; the key itself is in the one
//! answer that made it ([`AccessKeyCreatedResponse::secret`]).
//!
//! **Closed routes.** A key opens the routes of [`KEY_ROUTES`] and nothing
//! else; everything besides is `403` with `details.reason`
//! [`ACCESS_KEY_ROUTE_REASON`], a write with a reading key `403` with
//! [`ACCESS_KEY_SCOPE_REASON`]. Gateway and core read this one list, so a
//! new route is closed to keys until somebody adds it here.
//!
//! **Validity.** A key that is unknown, revoked, expired, of a workspace
//! whose switch (`WorkspaceSettings::access_keys_enabled`, off at first) is
//! off, of a person who is no member there any more or a guest, whose
//! account is deactivated, or made before their password last changed is
//! `401`, from the next request on. Signing out everywhere deletes the
//! person's keys. A sign-in locked for a while after wrong passwords ends
//! no key, as it ends no session.
//!
//! **Making one.** Members and higher, with the switch on and with the
//! current password (`401` [`crate::account::ACCOUNT_WRONG_PASSWORD_CODE`]
//! when it is wrong): a stolen session makes no key that outlives it. At
//! most [`ACCESS_KEYS_PER_WORKSPACE`] valid keys per person and workspace.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;
use validator::Validate;

use crate::auth::UserRole;

/// What every access key begins with.
pub const ACCESS_KEY_PREFIX: &str = "athk_";
/// Random letters and digits after [`ACCESS_KEY_PREFIX`].
pub const ACCESS_KEY_SECRET_CHARS: usize = 40;
/// How many of its last characters a key is told apart by.
pub const ACCESS_KEY_HINT_CHARS: usize = 4;
/// Valid keys one person keeps in one workspace.
pub const ACCESS_KEYS_PER_WORKSPACE: usize = 10;
/// A key's name: 1 to this many characters, trimmed.
pub const ACCESS_KEY_NAME_MAX_CHARS: usize = 60;
/// How long a key may last, in days. There is none without an end.
pub const ACCESS_KEY_EXPIRY_DAYS: [u16; 3] = [30, 90, 365];
/// The days proposed.
pub const ACCESS_KEY_DEFAULT_EXPIRY_DAYS: u16 = 90;
/// Requests per minute and key, on top of the limit per address (`429`
/// with `Retry-After`).
pub const ACCESS_KEY_REQUESTS_PER_MINUTE: u32 = 120;

/// The gateway's MCP endpoint (`POST`, no `GET`): keys only, no sessions.
/// Each of its tools calls one other route of [`KEY_ROUTES`] with the key
/// it was called with, so it has no rights of its own; the core has no such
/// route.
pub const MCP_PATH: &str = "/mcp";

/// `403`: the route is not open to keys ([`KEY_ROUTES`]).
pub const ACCESS_KEY_ROUTE_REASON: &str = "access_key_route";
/// `403`: the route writes and the key only reads.
pub const ACCESS_KEY_SCOPE_REASON: &str = "access_key_scope";
/// `409`: [`ACCESS_KEYS_PER_WORKSPACE`] valid keys there already
/// (`details.limit`).
pub const ACCESS_KEY_LIMIT_REASON: &str = "access_key_limit";
/// `409`: the workspace has not switched access keys on.
pub const ACCESS_KEYS_OFF_REASON: &str = "access_keys_off";
/// `409`: the account has no password yet (it signs in through a
/// provider); the person sets one first.
pub const ACCESS_KEY_PASSWORD_MISSING_REASON: &str = "password_missing";

/// What a key may do.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "access_keys/")]
pub enum AccessKeyScope {
    /// The reading routes of [`KEY_ROUTES`].
    Read,
    /// The writing ones as well.
    Write,
}

impl AccessKeyScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            AccessKeyScope::Read => "read",
            AccessKeyScope::Write => "write",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "read" => Some(AccessKeyScope::Read),
            "write" => Some(AccessKeyScope::Write),
            _ => None,
        }
    }

    /// Whether a key of this scope passes a route that asks for `needed`.
    pub const fn covers(self, needed: AccessKeyScope) -> bool {
        matches!(
            (self, needed),
            (AccessKeyScope::Write, _) | (AccessKeyScope::Read, AccessKeyScope::Read)
        )
    }
}

/// One route a key opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRoute {
    pub method: &'static str,
    /// Below the gateway's `/api/v1`, as the core has it too. `{}` stands
    /// for a path parameter.
    pub path: &'static str,
    /// The scope it asks for.
    pub scope: AccessKeyScope,
}

const fn reads(path: &'static str) -> KeyRoute {
    KeyRoute {
        method: "GET",
        path,
        scope: AccessKeyScope::Read,
    }
}

const fn writes(method: &'static str, path: &'static str) -> KeyRoute {
    KeyRoute {
        method,
        path,
        scope: AccessKeyScope::Write,
    }
}

/// Every route a key opens. The only list there is: the gateway closes all
/// other rows of its table to keys before anything goes upstream, and the
/// core closes its router again.
///
/// Never in here: deleting, bulk changes, members (the list holds
/// addresses), roles, settings, invitations, exports, pages, files,
/// streams, the admin pages, sign-in, and the keys themselves.
pub const KEY_ROUTES: &[KeyRoute] = &[
    reads("/user/access-key"),
    reads("/work/projects"),
    reads("/work/tickets"),
    reads("/work/tickets/{}"),
    reads("/work/tickets/{}/activity"),
    reads("/work/tickets/{}/comments"),
    reads("/work/tickets/{}/labels"),
    reads("/work/tickets/{}/links"),
    reads("/work/workspaces/{}/labels"),
    reads("/work/workspaces/{}/search"),
    reads("/work/workspaces/{}/sprints"),
    reads("/work/workspaces/{}/statuses"),
    reads("/work/workspaces/{}/ticket-types"),
    writes("POST", "/work/tickets"),
    writes("PATCH", "/work/tickets/{}"),
    writes("PATCH", "/work/tickets/{}/assign"),
    writes("PATCH", "/work/tickets/{}/status"),
    writes("POST", "/work/tickets/{}/comments"),
    writes("POST", "/work/tickets/{}/labels/set"),
    writes("POST", "/work/tickets/{}/worklogs"),
    // Open to a reading key; a tool that writes asks for the scope of the
    // route it calls.
    KeyRoute {
        method: "POST",
        path: MCP_PATH,
        scope: AccessKeyScope::Read,
    },
];

/// The entry of [`KEY_ROUTES`] for a route, if there is one.
///
/// `path` is the route's **template** as its router writes it
/// (`/work/tickets/{ticket_id}`, `/work/tickets/:id`), never a request's
/// path: `/work/tickets/bulk` has a route of its own, and as a path it
/// would read like a ticket.
pub fn key_route(method: &str, path: &str) -> Option<&'static KeyRoute> {
    KEY_ROUTES
        .iter()
        .find(|route| route.method == method && same_template(route.path, path))
}

/// Whether two templates are the same route: literal segments equal, a
/// parameter where the other has one, whatever either calls it.
fn same_template(a: &str, b: &str) -> bool {
    let (mut a, mut b) = (a.split('/'), b.split('/'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if segments_match(a, b) => {}
            _ => return false,
        }
    }
}

fn segments_match(a: &str, b: &str) -> bool {
    match (is_parameter(a), is_parameter(b)) {
        (true, true) => true,
        (false, false) => a == b,
        _ => false,
    }
}

/// `:id` (axum 0.7), `{id}` (axum 0.8), `{}` (the list). A catch-all
/// (`*rest`, `{*rest}`) stands for more than one segment and is never one.
fn is_parameter(segment: &str) -> bool {
    segment.starts_with(':')
        || (segment.starts_with('{') && segment.ends_with('}') && !segment.starts_with("{*"))
}

/// Whether a bearer is an access key by its look: the prefix alone, so a
/// mistyped or cut one is refused as a key and never asked about as a
/// session.
pub fn is_access_key(token: &str) -> bool {
    token.trim_start().starts_with(ACCESS_KEY_PREFIX)
}

/// Whether `token` has the exact form of a key: [`ACCESS_KEY_PREFIX`] and
/// [`ACCESS_KEY_SECRET_CHARS`] letters and digits.
pub fn is_well_formed_access_key(token: &str) -> bool {
    token.strip_prefix(ACCESS_KEY_PREFIX).is_some_and(|secret| {
        secret.len() == ACCESS_KEY_SECRET_CHARS && secret.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// Whether a key opens anything right now, for the page that lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "access_keys/")]
pub enum AccessKeyState {
    Active,
    /// Past `expires_at`.
    Expired,
    /// Made before the password last changed: it never works again.
    Ended,
    /// The workspace's switch is off, or the person is a guest there now;
    /// it works again when that changes back.
    Paused,
}

/// One of the caller's own keys. Never the key itself.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "access_keys/")]
pub struct AccessKeyResponse {
    pub id: String,
    pub workspace_id: String,
    pub workspace_name: String,
    /// What the person called it.
    pub name: String,
    /// Its last [`ACCESS_KEY_HINT_CHARS`] characters.
    pub hint: String,
    pub scope: AccessKeyScope,
    pub state: AccessKeyState,
    pub expires_at: String,
    /// When it was last used, to about five minutes; `null`: never.
    pub last_used_at: Option<String>,
    pub created_at: String,
}

/// `GET /user/access-keys` (`?workspace_id=` for one workspace): the
/// caller's own keys, newest first, without the revoked ones.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "access_keys/")]
pub struct AccessKeyListResponse {
    pub keys: Vec<AccessKeyResponse>,
    /// [`ACCESS_KEYS_PER_WORKSPACE`].
    pub limit: usize,
}

/// `POST /user/access-keys`: a key for one workspace, made with the
/// caller's current password.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "access_keys/")]
pub struct CreateAccessKeyRequest {
    pub workspace_id: String,
    /// 1 to [`ACCESS_KEY_NAME_MAX_CHARS`] characters, trimmed.
    #[validate(length(min = 1, max = 200))]
    pub name: String,
    pub scope: AccessKeyScope,
    /// One of [`ACCESS_KEY_EXPIRY_DAYS`].
    pub expires_in_days: u16,
    #[validate(length(min = 1, max = 1024))]
    pub password: String,
}

impl std::fmt::Debug for CreateAccessKeyRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateAccessKeyRequest")
            .field("workspace_id", &self.workspace_id)
            .field("name", &self.name)
            .field("scope", &self.scope)
            .field("expires_in_days", &self.expires_in_days)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The answer that made a key: the only one that ever holds it.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "access_keys/")]
pub struct AccessKeyCreatedResponse {
    pub key: AccessKeyResponse,
    /// The whole key, shown once.
    pub secret: String,
}

impl std::fmt::Debug for AccessKeyCreatedResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccessKeyCreatedResponse")
            .field("key", &self.key)
            .field("secret", &"<redacted>")
            .finish()
    }
}

/// `DELETE /user/access-keys/{id}`: revoked, and closed from the next
/// request on. A key that is gone already answers the same.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "access_keys/")]
pub struct AccessKeyRevokedResponse {
    pub revoked: bool,
}

/// `GET /user/access-key`, asked **with** a key: whose it is, for which
/// workspace, what it may do and until when. No address in it. The gateway
/// asks it before every request of a key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "access_keys/")]
pub struct AccessKeyIdentityResponse {
    pub key_id: String,
    pub name: String,
    pub hint: String,
    pub scope: AccessKeyScope,
    pub expires_at: String,
    pub workspace_id: String,
    pub workspace_name: String,
    pub user_id: String,
    pub display_name: String,
    /// The person's platform role as the key carries it: `user`, or
    /// `guest`, who only reads. An admin's key is a `user`'s.
    #[schema(value_type = String)]
    #[ts(type = "\"user\" | \"guest\"")]
    pub role: UserRole,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_route_is_found_by_its_template_in_either_routers_spelling() {
        for path in [
            "/work/tickets/{ticket_id}",
            "/work/tickets/:id",
            "/work/tickets/{}",
        ] {
            assert_eq!(
                key_route("GET", path).map(|r| r.scope),
                Some(AccessKeyScope::Read),
                "{path}"
            );
            assert_eq!(
                key_route("PATCH", path).map(|r| r.scope),
                Some(AccessKeyScope::Write),
                "{path}"
            );
            assert_eq!(key_route("DELETE", path), None, "{path}");
            assert_eq!(key_route("HEAD", path), None, "{path}");
        }
        for path in [
            // A literal is no parameter, a parameter no literal.
            "/work/tickets/bulk",
            "/work/{}/{}",
            "/{*rest}",
            "/work/tickets/*rest",
            "/work/tickets/{*rest}",
            "/work/tickets/",
            "/work/tickets/{id}/",
            "/api/v1/work/tickets",
            "work/tickets",
            "",
        ] {
            assert_eq!(key_route("GET", path), None, "{path:?}");
        }
    }

    /// What the list must never open, whoever edits it.
    #[test]
    fn the_list_opens_no_deletion_and_nothing_of_the_closed_kinds() {
        for (i, route) in KEY_ROUTES.iter().enumerate() {
            assert_ne!(route.method, "DELETE", "{}", route.path);
            assert_eq!(
                route.scope == AccessKeyScope::Read,
                route.method == "GET" || route.path == MCP_PATH,
                "{} {}",
                route.method,
                route.path
            );
            for closed in [
                "/admin",
                "/auth",
                "bulk",
                "member",
                "role",
                "setting",
                "invit",
                "export",
                "import",
                "doc",
                "attachment",
                "stream",
                "access-keys",
                "calendar-feed",
                "/account",
            ] {
                assert!(
                    !route.path.contains(closed),
                    "{} holds {closed}",
                    route.path
                );
            }
            assert!(
                KEY_ROUTES[..i]
                    .iter()
                    .all(|other| (other.method, other.path) != (route.method, route.path)),
                "{} {} twice",
                route.method,
                route.path
            );
        }
    }

    #[test]
    fn a_reading_key_covers_reading_only() {
        use AccessKeyScope::{Read, Write};
        assert!(Read.covers(Read) && !Read.covers(Write));
        assert!(Write.covers(Read) && Write.covers(Write));
        for scope in [Read, Write] {
            assert_eq!(AccessKeyScope::parse(scope.as_str()), Some(scope));
            assert_eq!(
                serde_json::to_value(scope).expect("scope"),
                json!(scope.as_str())
            );
        }
        assert_eq!(AccessKeyScope::parse("admin"), None);
    }

    #[test]
    fn a_key_is_known_by_its_prefix_and_checked_by_its_form() {
        let good = format!("{ACCESS_KEY_PREFIX}{}", "aB3".repeat(13) + "z");
        assert!(is_access_key(&good) && is_well_formed_access_key(&good));
        for bad in [
            "athk_".to_string(),
            good[..good.len() - 1].to_string(),
            format!("{good}a"),
            format!("{ACCESS_KEY_PREFIX}{}", "-".repeat(40)),
        ] {
            assert!(is_access_key(&bad), "{bad}");
            assert!(!is_well_formed_access_key(&bad), "{bad}");
        }
        assert!(!is_access_key("ath_0123456789abcdef0123456789abcdef"));
        assert!(!is_access_key("eyJhbGciOi"));
    }

    #[test]
    fn neither_the_password_nor_the_key_prints() {
        let req: CreateAccessKeyRequest = serde_json::from_value(json!({
            "workspace_id": "w", "name": "CI", "scope": "read",
            "expires_in_days": 90, "password": "hunter2-hunter2"
        }))
        .expect("request");
        assert!(!format!("{req:?}").contains("hunter2"));
        assert!(serde_json::from_value::<CreateAccessKeyRequest>(json!({
            "workspace_id": "w", "name": "CI", "scope": "read",
            "expires_in_days": 90, "password": "x", "expires_at": null
        }))
        .is_err());

        let made = AccessKeyCreatedResponse {
            key: AccessKeyResponse {
                id: "k".into(),
                workspace_id: "w".into(),
                workspace_name: "Nordlicht".into(),
                name: "CI".into(),
                hint: "9xYz".into(),
                scope: AccessKeyScope::Read,
                state: AccessKeyState::Active,
                expires_at: "2027-03-23T00:00:00Z".into(),
                last_used_at: None,
                created_at: "2026-12-23T00:00:00Z".into(),
            },
            secret: format!("{ACCESS_KEY_PREFIX}{}", "s".repeat(40)),
        };
        assert!(!format!("{made:?}").contains("ssss"));
    }

    #[test]
    fn the_proposed_days_are_among_the_allowed_ones() {
        assert!(ACCESS_KEY_EXPIRY_DAYS.contains(&ACCESS_KEY_DEFAULT_EXPIRY_DAYS));
    }
}
