use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::common::{ApiResponse, ListResponse};
use crate::persistence::DbEnum;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema)]
pub struct LoginRequest {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 8))]
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema)]
pub struct LoginConfirmRequest {
    #[validate(length(min = 1))]
    pub challenge_id: String,
    #[validate(length(min = 4, max = 12))]
    pub pin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema)]
pub struct RegisterRequest {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 2, max = 100))]
    pub display_name: String,
    #[validate(length(min = 8))]
    pub password: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// The version of the legal texts the person accepted (the current
    /// `legal.version` of `GET /public/site`); missing or outdated is a
    /// `400 ATH-LEGAL-001` from the core.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 32))]
    pub accepted_legal_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema)]
pub struct RegisterConfirmRequest {
    #[validate(length(min = 1))]
    pub challenge_id: String,
    #[validate(length(min = 4, max = 12))]
    pub pin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema)]
pub struct PasswordResetRequest {
    #[validate(email)]
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema)]
pub struct PasswordResetConfirmRequest {
    #[validate(length(min = 1))]
    pub token: String,
    #[validate(length(min = 8, max = 128))]
    pub new_password: String,
}

/// A PIN step the client has to finish (`POST /auth/login/request`,
/// `/auth/register/request`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct AuthChallenge {
    pub challenge_id: String,
    pub expires_at: DateTime<Utc>,
    /// Which confirm finishes it (W9-SPEC §7): `login` ⇒
    /// `/auth/login/confirm`, `register` ⇒ `/auth/register/confirm`. A
    /// sign-in with the right password of an account that was never
    /// confirmed answers `register`: a fresh registration code went out.
    /// Absent from older services; treat absent as the endpoint's own kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<ChallengePurpose>,
}

impl AuthChallenge {
    pub fn new(challenge_id: Uuid, expires_at: DateTime<Utc>) -> Self {
        Self {
            challenge_id: challenge_id.to_string(),
            expires_at,
            purpose: None,
        }
    }

    #[must_use]
    pub fn with_purpose(mut self, purpose: ChallengePurpose) -> Self {
        self.purpose = Some(purpose);
        self
    }
}

/// What an [`AuthChallenge`]'s PIN confirms.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChallengePurpose {
    Login,
    Register,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub role: UserRole,
    pub status: UserStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub enum UserRole {
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "operator")]
    Operator,
    #[serde(rename = "user")]
    #[default]
    User,
    #[serde(rename = "guest")]
    Guest,
}

impl DbEnum for UserRole {
    fn from_db(value: Option<&str>) -> Result<Self, String> {
        match value.unwrap_or("user") {
            "admin" => Ok(UserRole::Admin),
            "operator" => Ok(UserRole::Operator),
            "user" => Ok(UserRole::User),
            "guest" => Ok(UserRole::Guest),
            other => Err(format!("invalid user role '{}'", other)),
        }
    }

    fn to_db(&self) -> &'static str {
        match self {
            UserRole::Admin => "admin",
            UserRole::Operator => "operator",
            UserRole::User => "user",
            UserRole::Guest => "guest",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub enum UserStatus {
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "inactive")]
    Inactive,
    #[serde(rename = "locked")]
    Locked,
    #[serde(rename = "pending_verification")]
    #[default]
    PendingVerification,
}

impl DbEnum for UserStatus {
    fn from_db(value: Option<&str>) -> Result<Self, String> {
        match value.unwrap_or("pending_verification") {
            "active" => Ok(UserStatus::Active),
            "inactive" => Ok(UserStatus::Inactive),
            "locked" => Ok(UserStatus::Locked),
            "pending_verification" => Ok(UserStatus::PendingVerification),
            other => Err(format!("invalid user status '{}'", other)),
        }
    }

    fn to_db(&self) -> &'static str {
        match self {
            UserStatus::Active => "active",
            UserStatus::Inactive => "inactive",
            UserStatus::Locked => "locked",
            UserStatus::PendingVerification => "pending_verification",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct AuthSession {
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub user: AuthUser,
    /// Core -> gateway only: the refresh token of a cookie family. athenos-api
    /// moves it into the `__Host-athenos_refresh` cookie and strips it from the
    /// body, so it never reaches the browser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    /// When the cookie family ends (the cookie's `Max-Age`); with `refresh_token`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct RegistrationPolicy {
    pub registration_mode: RegistrationMode,
    pub allowed_email_domains: Vec<String>,
    pub max_users: u32,
}

/// Who may register: nobody, holders of an API key, or anyone.
// Generated into `src/generated/auth/` because the admin settings use it; of
// the rest of the auth contracts only `FeatureFlagState` is generated, the
// others are still hand-written in `src/payloads/auth.ts`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub enum RegistrationMode {
    #[serde(rename = "disabled")]
    Disabled,
    #[serde(rename = "api_key_required")]
    ApiKeyRequired,
    #[serde(rename = "open")]
    Open,
}

impl DbEnum for RegistrationMode {
    fn from_db(value: Option<&str>) -> Result<Self, String> {
        match value.unwrap_or("disabled") {
            "disabled" => Ok(RegistrationMode::Disabled),
            "api_key_required" => Ok(RegistrationMode::ApiKeyRequired),
            "open" => Ok(RegistrationMode::Open),
            other => Err(format!("invalid registration mode '{}'", other)),
        }
    }

    fn to_db(&self) -> &'static str {
        match self {
            RegistrationMode::Disabled => "disabled",
            RegistrationMode::ApiKeyRequired => "api_key_required",
            RegistrationMode::Open => "open",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct SessionInfo {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_activity: DateTime<Utc>,
    pub is_current: bool,
    /// The latest the session can last: sign-in plus the maximum lifetime,
    /// whatever the activity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    /// When the session ends unless it is used again before (last activity
    /// plus the idle limit, never after `expires_at`); none without an idle limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_expires_at: Option<DateTime<Utc>>,
}

/// A verification code sent again (`POST /auth/challenge/{id}/resend`).
/// The previous code of the challenge stops working.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct ChallengeResend {
    pub challenge_id: String,
    pub expires_at: DateTime<Utc>,
    /// Seconds until another resend is allowed; 0 when none are left.
    pub retry_after_seconds: i64,
    pub resends_remaining: u32,
}

pub type AuthChallengeResponse = ApiResponse<AuthChallenge>;
pub type ChallengeResendResponse = ApiResponse<ChallengeResend>;
pub type AuthSessionResponse = ApiResponse<AuthSession>;
pub type AuthUserResponse = ApiResponse<AuthUser>;
pub type RegistrationPolicyResponse = ApiResponse<RegistrationPolicy>;
pub type SessionListResponse = ListResponse<SessionInfo>;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct LogoutResponseData {
    pub revoked: bool,
}

pub type LogoutResponse = ApiResponse<LogoutResponseData>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct PasswordResetResponseData {
    pub requested: bool,
}

pub type PasswordResetResponse = ApiResponse<PasswordResetResponseData>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct PasswordConfirmResponseData {
    pub reset: bool,
}

pub type PasswordConfirmResponse = ApiResponse<PasswordConfirmResponseData>;

/// A one-time ticket for opening an event stream (`POST /auth/stream-ticket`,
/// 3.6d). `EventSource` cannot send the bearer, so a signed-in client asks
/// for a ticket first and opens the stream with `?token=<ticket>`; the
/// stream then counts against the user's own stream slots instead of the
/// address every local tab shares. Redeemed on the first use; expires after
/// `expires_in_seconds` if unused.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "auth/")]
pub struct StreamTicket {
    pub ticket: String,
    pub expires_in_seconds: u32,
}

/// The query parameter that carries a [`StreamTicket`]. It is `token` on
/// purpose: the host masks that parameter in every log line that prints a
/// request target (`fenrir/src/utils/redact.rs`, `SECRET_PARAMS`).
pub const STREAM_TICKET_PARAM: &str = "token";

/// One feature flag as every signed-in client sees it
/// (`GET /auth/features`): just the key and whether it is on. The
/// admin view with description and audit fields is
/// `admin::FeatureFlagResponse`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct FeatureFlagState {
    pub key: String,
    pub enabled: bool,
}

pub type FeatureFlagListResponse = ListResponse<FeatureFlagState>;

// ---------------------------------------------------------------------------
// Sign-in through Google, Microsoft and GitHub (oauth-2026-12-16)
// ---------------------------------------------------------------------------
//
// The browser starts a flow (`POST /auth/oauth/start`), the provider sends it
// back to `<app_url>/auth/return/<provider>`, and the page posts `code` and
// `state` to `POST /auth/oauth/finish`. The edge keeps the flow's binding in
// the `__Host-athenos_oauth` cookie and hands it on as `binding`; the core
// applies the registration rules; auth-service exchanges the code, checks
// the identity and keeps the flow rows. Requests reject unknown fields;
// answers do not. Secrets (password, key, code, state, binding, ticket)
// never show in `Debug`.

/// The path below the app address a provider sends the browser back to:
/// `<app_url>/auth/return/<provider>`.
pub const PROVIDER_RETURN_PATH: &str = "/auth/return";

/// `Debug` that shows the secret fields as `<redacted>` (S13).
macro_rules! debug_without_secrets {
    ($ty:ident { $($plain:ident),* $(,)? } secret { $($secret:ident),* $(,)? }) => {
        impl std::fmt::Debug for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($ty))
                    $(.field(stringify!($plain), &self.$plain))*
                    $(.field(stringify!($secret), &"<redacted>"))*
                    .finish()
            }
        }
    };
}

/// A provider people can sign in with. Wire: `"google"`, `"microsoft"`,
/// `"github"`. The order of the variants is the order of the buttons.
#[derive(
    Debug,
    Clone,
    Copy,
    Serialize,
    Deserialize,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    ToSchema,
    ts_rs::TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "auth/")]
pub enum SignInProvider {
    Google,
    Microsoft,
    Github,
}

impl SignInProvider {
    /// Every provider, in the order of the buttons.
    pub const ALL: [SignInProvider; 3] = [
        SignInProvider::Google,
        SignInProvider::Microsoft,
        SignInProvider::Github,
    ];

    /// The wire name (also the last segment of the return path).
    pub const fn as_str(self) -> &'static str {
        match self {
            SignInProvider::Google => "google",
            SignInProvider::Microsoft => "microsoft",
            SignInProvider::Github => "github",
        }
    }

    /// The provider of a wire name.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str() == value)
    }
}

impl std::fmt::Display for SignInProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a flow starts: to sign in (or create an account), or to link a
/// provider to the signed-in account (Bearer needed).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, ToSchema, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "auth/")]
pub enum ProviderIntent {
    SignIn,
    Link,
}

impl ProviderIntent {
    pub const fn as_str(self) -> &'static str {
        match self {
            ProviderIntent::SignIn => "sign_in",
            ProviderIntent::Link => "link",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [ProviderIntent::SignIn, ProviderIntent::Link]
            .into_iter()
            .find(|intent| intent.as_str() == value)
    }
}

/// A way into an account, for the proof after `link_required`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, ToSchema, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "auth/")]
pub enum SignInMethod {
    Password,
    Google,
    Microsoft,
    Github,
}

impl From<SignInProvider> for SignInMethod {
    fn from(provider: SignInProvider) -> Self {
        match provider {
            SignInProvider::Google => SignInMethod::Google,
            SignInProvider::Microsoft => SignInMethod::Microsoft,
            SignInProvider::Github => SignInMethod::Github,
        }
    }
}

/// One configured provider (`GET /auth/providers`, a `ListResponse`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct ProviderInfo {
    pub provider: SignInProvider,
}

pub type ProviderListResponse = ListResponse<ProviderInfo>;

// ---- Browser -> edge ------------------------------------------------------

/// `POST /auth/oauth/start`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "auth/")]
pub struct ProviderStartRequest {
    pub provider: SignInProvider,
    pub intent: ProviderIntent,
    /// Where to go after the sign-in: `/app` or a path below it (S15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 512))]
    pub return_to: Option<String>,
    /// `sign_in` only: the key of the registration page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 512))]
    pub api_key: Option<String>,
    /// `sign_in` only: the version the registration page's box agreed to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 32))]
    pub accepted_legal_version: Option<String>,
    /// `link` only, when the account has a password (D10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 1024))]
    pub password: Option<String>,
}

debug_without_secrets!(ProviderStartRequest {
    provider, intent, return_to, accepted_legal_version
} secret { api_key, password });

/// `POST /auth/oauth/finish`: what the provider sent back.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "auth/")]
pub struct ProviderFinishRequest {
    pub provider: SignInProvider,
    #[validate(length(min = 1, max = 128))]
    pub state: String,
    /// Microsoft codes are long.
    #[validate(length(min = 1, max = 2048))]
    pub code: String,
    /// The pending invitation's token, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 256))]
    pub invite: Option<String>,
}

debug_without_secrets!(ProviderFinishRequest { provider } secret { state, code, invite });

/// `POST /auth/oauth/signup`: the step that creates the account.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "auth/")]
pub struct ProviderSignupRequest {
    #[validate(length(min = 1, max = 128))]
    pub ticket: String,
    #[validate(length(min = 2, max = 100))]
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 32))]
    pub accepted_legal_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 512))]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 1, max = 256))]
    pub invite: Option<String>,
}

debug_without_secrets!(ProviderSignupRequest {
    display_name, accepted_legal_version
} secret { ticket, api_key, invite });

/// `POST /auth/oauth/link`: link the ticket's identity to the signed-in
/// account (Bearer needed).
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "auth/")]
pub struct ProviderLinkRequest {
    #[validate(length(min = 1, max = 128))]
    pub ticket: String,
}

debug_without_secrets!(ProviderLinkRequest {} secret { ticket });

/// `POST /auth/password/set` (Nachtrag 5): the first password of an account
/// without one, with a session at most 10 minutes old. Bearer needed. An
/// account that has a password ⇒ `409` `password_exists`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Validate, ToSchema, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "auth/")]
pub struct PasswordSetRequest {
    #[validate(length(min = 1, max = 1024))]
    pub new_password: String,
}

debug_without_secrets!(PasswordSetRequest {} secret { new_password });

// ---- Edge -> core: the request plus the binding ---------------------------
// (serde allows no `flatten` with `deny_unknown_fields`: the fields are
// spelled out.)

/// [`ProviderStartRequest`] plus the binding of the flow cookie the browser
/// still holds, if it is well-formed.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProviderStartCall {
    pub provider: SignInProvider,
    pub intent: ProviderIntent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_legal_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<String>,
}

debug_without_secrets!(ProviderStartCall {
    provider, intent, return_to, accepted_legal_version
} secret { api_key, password, binding });

/// [`ProviderFinishRequest`] plus the binding of the flow cookie.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProviderFinishCall {
    pub provider: SignInProvider,
    pub state: String,
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite: Option<String>,
    pub binding: String,
}

debug_without_secrets!(ProviderFinishCall { provider } secret { state, code, invite, binding });

/// [`ProviderSignupRequest`] plus the binding of the flow cookie.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProviderSignupCall {
    pub ticket: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_legal_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite: Option<String>,
    pub binding: String,
}

debug_without_secrets!(ProviderSignupCall {
    display_name, accepted_legal_version
} secret { ticket, api_key, invite, binding });

/// A ticket and the binding of the flow cookie: edge -> core for
/// `POST /auth/oauth/link`, core -> auth-service for `/auth/oauth/ticket`
/// (read without using it) and `/auth/oauth/link`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProviderTicketCall {
    pub ticket: String,
    pub binding: String,
}

debug_without_secrets!(ProviderTicketCall {} secret { ticket, binding });

// ---- Core -> auth-service -------------------------------------------------

/// `POST /auth/oauth/start` at auth-service (header `x-athenos-app-url`,
/// Bearer for `link`). `legal_version` and the grant ids are what the core
/// checked at the start; auth-service only keeps and returns them, and the
/// core checks the grants again before it creates an account (Nachtrag 6).
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProviderFlowStart {
    pub provider: SignInProvider,
    pub intent: ProviderIntent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_version: Option<String>,
    /// The API key the start was allowed with (`api_key_required`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_api_key_id: Option<Uuid>,
    /// The setup token the start was allowed with (first installation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_setup_token_id: Option<Uuid>,
}

debug_without_secrets!(ProviderFlowStart {
    provider, intent, return_to, legal_version, grant_api_key_id, grant_setup_token_id
} secret { password, binding });

/// `POST /auth/oauth/finish` at auth-service (Bearer for a `link` flow).
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProviderFlowFinish {
    pub provider: SignInProvider,
    pub state: String,
    pub code: String,
    pub binding: String,
}

debug_without_secrets!(ProviderFlowFinish { provider } secret { state, code, binding });

/// `POST /auth/oauth/signup` at auth-service: create the account of a
/// `signup` ticket. Answers an `AuthSession`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProviderAccountCall {
    pub ticket: String,
    pub binding: String,
    pub display_name: String,
}

debug_without_secrets!(ProviderAccountCall { display_name } secret { ticket, binding });

// ---- Answers --------------------------------------------------------------

/// The answer to `start`: where to send the browser.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct ProviderStarted {
    pub authorize_url: String,
    pub expires_at: DateTime<Utc>,
    /// auth-service -> core -> edge only; the edge moves it into the flow
    /// cookie and takes it out of the JSON (like `refresh_token`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(skip)]
    #[schema(ignore)]
    pub flow_binding: Option<String>,
}

debug_without_secrets!(ProviderStarted { authorize_url, expires_at } secret { flow_binding });

/// What the browser gets from `finish`. Hand-written in TypeScript
/// (`src/payloads/auth.ts`): `AuthSession` has no generated type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ProviderFinish {
    SignedIn(ProviderSignedIn),
    Linked(ProviderLinked),
    LinkRequired(ProviderLinkRequired),
    Signup(ProviderSignup),
}

/// Signed in: a session like `login/confirm`'s. The edge reads it as an
/// [`AuthSession`] (answers do not reject unknown fields).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct ProviderSignedIn {
    #[serde(flatten)]
    pub session: AuthSession,
    pub return_to: Option<String>,
    /// True when this finish just created the account (D11, Nachtrag 19).
    #[serde(default)]
    pub created: bool,
}

/// The provider is linked to the signed-in account.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct ProviderLinked {
    pub provider: SignInProvider,
    pub return_to: Option<String>,
}

pub type ProviderLinkedResponse = ApiResponse<ProviderLinked>;

/// An account with this verified email exists: the person proves it is
/// theirs (password and PIN, or a provider already linked), then the client
/// sends the ticket to `POST /auth/oauth/link`. Never a session (D5).
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct ProviderLinkRequired {
    pub provider: SignInProvider,
    pub email: String,
    pub ticket: String,
    pub expires_at: DateTime<Utc>,
    /// The account's ways in: `password` when it has one, and the linked
    /// providers that are configured.
    pub methods: Vec<SignInMethod>,
}

debug_without_secrets!(ProviderLinkRequired {
    provider, expires_at, methods
} secret { email, ticket });

/// A new person: the step before the account (`POST /auth/oauth/signup`).
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct ProviderSignup {
    pub provider: SignInProvider,
    pub email: String,
    /// The provider's name, trimmed; none when it is unusable.
    pub display_name: Option<String>,
    pub ticket: String,
    pub expires_at: DateTime<Utc>,
    pub needs_key: bool,
    pub needs_consent: bool,
}

debug_without_secrets!(ProviderSignup {
    provider, expires_at, needs_key, needs_consent
} secret { email, display_name, ticket });

/// auth-service -> core only. Like [`ProviderFinish`]; its signup variant
/// carries what the core stored at the start instead of the `needs_*` flags.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ProviderFlowResult {
    SignedIn(ProviderSignedIn),
    Linked(ProviderLinked),
    LinkRequired(ProviderLinkRequired),
    Signup(ProviderSignupDraft),
}

/// A new person, as auth-service hands it to the core.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderSignupDraft {
    pub provider: SignInProvider,
    pub email: String,
    pub display_name: Option<String>,
    pub ticket: String,
    pub expires_at: DateTime<Utc>,
    pub legal_version: Option<String>,
    pub grant_api_key_id: Option<Uuid>,
    pub grant_setup_token_id: Option<Uuid>,
    pub return_to: Option<String>,
}

debug_without_secrets!(ProviderSignupDraft {
    provider, expires_at, legal_version, grant_api_key_id, grant_setup_token_id, return_to
} secret { email, display_name, ticket });

/// auth-service -> core only: a ticket read without using it
/// (`POST /auth/oauth/ticket`).
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderTicket {
    pub provider: SignInProvider,
    /// `signup` or `link_required` ([`PROVIDER_TICKET_STAGES`]).
    pub stage: String,
    pub email: String,
    pub display_name: Option<String>,
    pub legal_version: Option<String>,
    pub grant_api_key_id: Option<Uuid>,
    pub grant_setup_token_id: Option<Uuid>,
    /// The account of a `link_required` ticket.
    pub user_id: Option<Uuid>,
    pub return_to: Option<String>,
}

debug_without_secrets!(ProviderTicket {
    provider, stage, legal_version, grant_api_key_id, grant_setup_token_id, user_id, return_to
} secret { email, display_name });

/// The stages a ticket can be in ([`ProviderTicket::stage`]).
pub const PROVIDER_TICKET_STAGES: [&str; 2] = ["signup", "link_required"];

/// `GET /auth/identities`: the providers linked to the signed-in account.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct ProviderIdentities {
    /// False for an account created through a provider that has not set a
    /// password yet (`POST /auth/password/set`).
    pub has_password: bool,
    pub identities: Vec<ProviderIdentity>,
}

pub type ProviderIdentitiesResponse = ApiResponse<ProviderIdentities>;

/// One linked provider. `DELETE /auth/identities/{id}` unlinks it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, ts_rs::TS)]
#[ts(export_to = "auth/")]
pub struct ProviderIdentity {
    #[schema(value_type = String)]
    pub id: Uuid,
    pub provider: SignInProvider,
    /// The address the provider gave last; none when it gave none.
    pub email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn session() -> AuthSession {
        AuthSession {
            token: "access".into(),
            expires_at: "2026-12-16T20:15:00Z".parse().unwrap(),
            user: AuthUser {
                id: Uuid::nil().to_string(),
                email: "anna@example.com".into(),
                display_name: "Anna Muster".into(),
                role: UserRole::User,
                status: UserStatus::Active,
                last_login_at: None,
            },
            refresh_token: Some("refresh".into()),
            refresh_expires_at: None,
        }
    }

    fn at() -> DateTime<Utc> {
        "2026-12-16T20:25:00Z".parse().unwrap()
    }

    fn signed_in() -> ProviderSignedIn {
        ProviderSignedIn {
            session: session(),
            return_to: Some("/app".into()),
            created: true,
        }
    }

    fn linked() -> ProviderLinked {
        ProviderLinked {
            provider: SignInProvider::Github,
            return_to: None,
        }
    }

    fn link_required() -> ProviderLinkRequired {
        ProviderLinkRequired {
            provider: SignInProvider::Microsoft,
            email: "anna@example.com".into(),
            ticket: "pt_ticket".into(),
            expires_at: at(),
            methods: vec![SignInMethod::Password, SignInMethod::Google],
        }
    }

    #[test]
    fn every_finish_outcome_survives_the_wire() {
        let outcomes = [
            ProviderFinish::SignedIn(signed_in()),
            ProviderFinish::Linked(linked()),
            ProviderFinish::LinkRequired(link_required()),
            ProviderFinish::Signup(ProviderSignup {
                provider: SignInProvider::Google,
                email: "anna@example.com".into(),
                display_name: Some("Anna Muster".into()),
                ticket: "pt_ticket".into(),
                expires_at: at(),
                needs_key: false,
                needs_consent: true,
            }),
        ];
        let tags = ["signed_in", "linked", "link_required", "signup"];
        for (outcome, tag) in outcomes.into_iter().zip(tags) {
            let wire = serde_json::to_value(&outcome).unwrap();
            assert_eq!(wire["outcome"], tag);
            let back: ProviderFinish = serde_json::from_value(wire).unwrap();
            assert_eq!(back, outcome);
        }
    }

    #[test]
    fn every_flow_result_survives_the_wire() {
        let results = [
            ProviderFlowResult::SignedIn(signed_in()),
            ProviderFlowResult::Linked(linked()),
            ProviderFlowResult::LinkRequired(link_required()),
            ProviderFlowResult::Signup(ProviderSignupDraft {
                provider: SignInProvider::Github,
                email: "anna@example.com".into(),
                display_name: None,
                ticket: "pt_ticket".into(),
                expires_at: at(),
                legal_version: Some("2026-11".into()),
                grant_api_key_id: Some(Uuid::nil()),
                grant_setup_token_id: None,
                return_to: Some("/app/work?x=1".into()),
            }),
        ];
        let tags = ["signed_in", "linked", "link_required", "signup"];
        for (result, tag) in results.into_iter().zip(tags) {
            let wire = serde_json::to_value(&result).unwrap();
            assert_eq!(wire["outcome"], tag);
            let back: ProviderFlowResult = serde_json::from_value(wire).unwrap();
            assert_eq!(back, result);
        }
    }

    #[test]
    fn a_provider_sign_in_reads_as_a_session() {
        let wire = serde_json::to_value(ProviderFinish::SignedIn(signed_in())).unwrap();
        assert_eq!(wire["token"], "access");
        assert_eq!(wire["user"]["display_name"], "Anna Muster");
        assert_eq!(wire["return_to"], "/app");
        assert_eq!(wire["created"], true);
        let read: AuthSession = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(read, session());
        // `created` defaults to false for a core that leaves it out.
        let mut older = wire;
        older.as_object_mut().unwrap().remove("created");
        match serde_json::from_value::<ProviderFinish>(older).unwrap() {
            ProviderFinish::SignedIn(signed) => assert!(!signed.created),
            other => panic!("{other:?}"),
        }
    }

    fn rejects_unknown<T: serde::de::DeserializeOwned>(mut valid: Value, field: &str) {
        assert!(
            serde_json::from_value::<T>(valid.clone()).is_ok(),
            "{valid} is valid"
        );
        valid
            .as_object_mut()
            .unwrap()
            .insert(field.to_string(), json!("x"));
        assert!(
            serde_json::from_value::<T>(valid.clone()).is_err(),
            "{valid} has an unknown field"
        );
    }

    #[test]
    fn requests_reject_unknown_fields() {
        let start = json!({ "provider": "google", "intent": "sign_in" });
        let finish = json!({ "provider": "github", "state": "s", "code": "c" });
        let signup = json!({ "ticket": "pt_x", "display_name": "Anna" });
        let ticket = json!({ "ticket": "pt_x" });
        // The browser never names the binding: only the edge adds it.
        rejects_unknown::<ProviderStartRequest>(start.clone(), "binding");
        rejects_unknown::<ProviderFinishRequest>(finish.clone(), "binding");
        rejects_unknown::<ProviderSignupRequest>(signup.clone(), "binding");
        rejects_unknown::<ProviderLinkRequest>(ticket.clone(), "binding");
        rejects_unknown::<PasswordSetRequest>(json!({ "new_password": "pw" }), "now");

        let with_binding = |mut value: Value| {
            value["binding"] = json!("ob_x");
            value
        };
        rejects_unknown::<ProviderStartCall>(start.clone(), "grant_api_key_id");
        rejects_unknown::<ProviderFinishCall>(with_binding(finish.clone()), "extra");
        rejects_unknown::<ProviderSignupCall>(with_binding(signup), "extra");
        rejects_unknown::<ProviderTicketCall>(with_binding(ticket.clone()), "extra");
        rejects_unknown::<ProviderFlowStart>(start, "api_key");
        rejects_unknown::<ProviderFlowFinish>(with_binding(finish), "invite");
        rejects_unknown::<ProviderAccountCall>(
            json!({ "ticket": "pt_x", "binding": "ob_x", "display_name": "Anna" }),
            "extra",
        );
    }

    #[test]
    fn request_lengths_are_bounded() {
        let finish = |state: usize, code: usize| ProviderFinishRequest {
            provider: SignInProvider::Microsoft,
            state: "s".repeat(state),
            code: "c".repeat(code),
            invite: None,
        };
        assert!(finish(128, 2048).validate().is_ok());
        assert!(finish(129, 10).validate().is_err());
        assert!(finish(10, 2049).validate().is_err());
        let signup = |name: &str| ProviderSignupRequest {
            ticket: "pt_x".into(),
            display_name: name.into(),
            accepted_legal_version: None,
            api_key: None,
            invite: None,
        };
        assert!(signup("Al").validate().is_ok());
        assert!(signup("A").validate().is_err());
        assert!(signup(&"a".repeat(101)).validate().is_err());
        let start = ProviderStartRequest {
            provider: SignInProvider::Google,
            intent: ProviderIntent::SignIn,
            return_to: Some(format!("/app/{}", "x".repeat(508))),
            api_key: None,
            accepted_legal_version: None,
            password: None,
        };
        assert!(start.validate().is_err(), "return_to is at most 512");
    }

    #[test]
    fn secrets_never_print() {
        let start = ProviderFlowStart {
            provider: SignInProvider::Google,
            intent: ProviderIntent::Link,
            return_to: None,
            password: Some("hunter2-hunter2".into()),
            binding: Some("ob_binding".into()),
            legal_version: None,
            grant_api_key_id: None,
            grant_setup_token_id: None,
        };
        let finish = ProviderFlowFinish {
            provider: SignInProvider::Google,
            state: "the-state".into(),
            code: "the-code".into(),
            binding: "ob_binding".into(),
        };
        let started = ProviderStarted {
            authorize_url: "https://accounts.google.com/".into(),
            expires_at: at(),
            flow_binding: Some("ob_binding".into()),
        };
        let printed = format!(
            "{start:?} {finish:?} {started:?} {:?} {:?}",
            link_required(),
            PasswordSetRequest {
                new_password: "hunter2-hunter2".into()
            }
        );
        for secret in [
            "hunter2",
            "ob_binding",
            "the-state",
            "the-code",
            "pt_ticket",
            "anna@",
        ] {
            assert!(!printed.contains(secret), "{printed}");
        }
    }

    #[test]
    fn the_binding_of_a_start_stays_out_of_an_answer_without_one() {
        let started = ProviderStarted {
            authorize_url: "https://github.com/login/oauth/authorize?x".into(),
            expires_at: at(),
            flow_binding: None,
        };
        let wire = serde_json::to_value(&started).unwrap();
        assert!(wire.get("flow_binding").is_none());
        let back: ProviderStarted = serde_json::from_value(wire).unwrap();
        assert_eq!(back, started);
    }

    #[test]
    fn providers_have_stable_wire_names() {
        for provider in SignInProvider::ALL {
            let wire = serde_json::to_value(provider).unwrap();
            assert_eq!(wire, provider.as_str());
            assert_eq!(SignInProvider::parse(provider.as_str()), Some(provider));
            assert_eq!(
                serde_json::to_value(SignInMethod::from(provider)).unwrap(),
                provider.as_str()
            );
        }
        assert_eq!(SignInProvider::parse("apple"), None);
        assert_eq!(
            ProviderIntent::parse("sign_in"),
            Some(ProviderIntent::SignIn)
        );
        assert_eq!(
            serde_json::to_value(ProviderIntent::SignIn).unwrap(),
            "sign_in"
        );
    }
}
