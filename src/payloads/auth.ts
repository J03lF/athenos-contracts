import type { ApiResponse, ListResponse } from './common';
import type { FeatureFlagState } from '../generated/auth/FeatureFlagState';
import type { RegistrationMode } from '../generated/auth/RegistrationMode';
import type { StreamTicket } from '../generated/auth/StreamTicket';
import type { ProviderIdentities } from '../generated/auth/ProviderIdentities';
import type { ProviderInfo } from '../generated/auth/ProviderInfo';
import type { ProviderLinked } from '../generated/auth/ProviderLinked';
import type { ProviderLinkRequired } from '../generated/auth/ProviderLinkRequired';
import type { ProviderSignup } from '../generated/auth/ProviderSignup';
import type { ProviderStarted } from '../generated/auth/ProviderStarted';

/**
 * Auth wire types. `RegistrationMode`, `FeatureFlagState`, `StreamTicket` and
 * the provider sign-in types are generated from
 * `rust/athenos-contracts/src/auth.rs` (ts-rs); the rest is still
 * hand-written and mirrors that file (`ProviderSignedIn` and `ProviderFinish`
 * included: they build on `AuthSession`; `tests/ts_bindings.rs` compares their
 * field names with the Rust types).
 */
export type { FeatureFlagState } from '../generated/auth/FeatureFlagState';
export type { RegistrationMode } from '../generated/auth/RegistrationMode';
export type { StreamTicket } from '../generated/auth/StreamTicket';
export type { SignInProvider } from '../generated/auth/SignInProvider';
export type { ProviderIntent } from '../generated/auth/ProviderIntent';
export type { SignInMethod } from '../generated/auth/SignInMethod';
export type { ProviderInfo } from '../generated/auth/ProviderInfo';
export type { ProviderStartRequest } from '../generated/auth/ProviderStartRequest';
export type { ProviderFinishRequest } from '../generated/auth/ProviderFinishRequest';
export type { ProviderSignupRequest } from '../generated/auth/ProviderSignupRequest';
export type { ProviderLinkRequest } from '../generated/auth/ProviderLinkRequest';
export type { PasswordSetRequest } from '../generated/auth/PasswordSetRequest';
export type { ProviderStarted } from '../generated/auth/ProviderStarted';
export type { ProviderLinked } from '../generated/auth/ProviderLinked';
export type { ProviderLinkRequired } from '../generated/auth/ProviderLinkRequired';
export type { ProviderSignup } from '../generated/auth/ProviderSignup';
export type { ProviderIdentities } from '../generated/auth/ProviderIdentities';
export type { ProviderIdentity } from '../generated/auth/ProviderIdentity';

export interface LoginRequest {
  email: string;
  password: string;
}

export interface LoginConfirmRequest {
  challenge_id: string;
  pin: string;
}

export interface RegisterRequest {
  email: string;
  display_name: string;
  password: string;
  api_key?: string;
  /**
   * The version of the legal texts the person accepted: the current
   * `legal.version` of `GET /public/site`. Missing or outdated is a
   * `400 ATH-LEGAL-001`.
   */
  accepted_legal_version?: string;
}

export interface RegisterConfirmRequest {
  challenge_id: string;
  pin: string;
}

export interface PasswordResetRequest {
  email: string;
}

export interface PasswordResetConfirmRequest {
  token: string;
  new_password: string;
}

/**
 * Which confirm finishes a challenge: `login` ⇒ `/auth/login/confirm`,
 * `register` ⇒ `/auth/register/confirm`.
 */
export type ChallengePurpose = 'login' | 'register';

/**
 * A PIN step the client has to finish. A sign-in with the right password of
 * an account that was never confirmed answers `purpose: 'register'` (a fresh
 * registration code went out). Absent from older services: then the
 * endpoint's own kind.
 */
export interface AuthChallenge {
  challenge_id: string;
  expires_at: string;
  purpose?: ChallengePurpose;
}

export interface AuthUser {
  id: string;
  email: string;
  display_name: string;
  role: UserRole;
  status: UserStatus;
  last_login_at?: string | null;
}

export type UserRole = 'admin' | 'operator' | 'user' | 'guest';
export type UserStatus = 'active' | 'inactive' | 'locked' | 'pending_verification';

export interface AuthSession {
  token: string;
  expires_at: string;
  user: AuthUser;
}

export interface RegistrationPolicy {
  registration_mode: RegistrationMode;
  allowed_email_domains: string[];
  max_users: number;
}

export interface SessionInfo {
  id: string;
  ip_address?: string | null;
  user_agent?: string | null;
  created_at: string;
  last_activity: string;
  is_current: boolean;
  /** The latest the session can last (sign-in plus the maximum lifetime). */
  expires_at?: string;
  /** When it ends unless used again before (last activity plus the idle limit). */
  idle_expires_at?: string;
}

/**
 * A verification code sent again (`POST /auth/challenge/{id}/resend`).
 * The previous code of the challenge stops working.
 */
export interface ChallengeResend {
  challenge_id: string;
  expires_at: string;
  /** Seconds until another resend is allowed; 0 when none are left. */
  retry_after_seconds: number;
  resends_remaining: number;
}

/**
 * `error.details` of a refused resend (HTTP 429).
 * `retry_after_seconds` is null once every resend is used.
 */
export interface ChallengeResendRefusal {
  reason: 'too_soon' | 'exhausted';
  retry_after_seconds: number | null;
  resends_remaining: number;
}

export type AuthChallengeResponse = ApiResponse<AuthChallenge>;
export type ChallengeResendResponse = ApiResponse<ChallengeResend>;
export type AuthSessionResponse = ApiResponse<AuthSession>;
export type AuthUserResponse = ApiResponse<AuthUser>;
export type RegistrationPolicyResponse = ApiResponse<RegistrationPolicy>;
export type SessionListResponse = ListResponse<SessionInfo>;
export type FeatureFlagListResponse = ListResponse<FeatureFlagState>;

/** `POST /auth/stream-ticket` (3.6d). */
export type StreamTicketResponse = ApiResponse<StreamTicket>;

/** The query parameter an event stream takes its ticket in (`STREAM_TICKET_PARAM`). */
export const STREAM_TICKET_PARAM = 'token';

export interface LogoutResponseData {
  revoked: boolean;
}

export type LogoutResponse = ApiResponse<LogoutResponseData>;

export interface PasswordResetResponseData {
  requested: boolean;
}

export type PasswordResetResponse = ApiResponse<PasswordResetResponseData>;

export interface PasswordConfirmResponseData {
  reset: boolean;
}

export type PasswordConfirmResponse = ApiResponse<PasswordConfirmResponseData>;

/**
 * Signed in through a provider (`POST /auth/oauth/finish`, outcome
 * `signed_in`): a session like `login/confirm`'s, where to go next, and
 * whether this finish just created the account.
 */
export type ProviderSignedIn = AuthSession & {
  return_to?: string | null;
  created?: boolean;
};

/** What `POST /auth/oauth/finish` answers, by `outcome`. */
export type ProviderFinish =
  | ({ outcome: 'signed_in' } & ProviderSignedIn)
  | ({ outcome: 'linked' } & ProviderLinked)
  | ({ outcome: 'link_required' } & ProviderLinkRequired)
  | ({ outcome: 'signup' } & ProviderSignup);

/** `GET /auth/providers`: the configured providers, in button order. */
export type ProviderListResponse = ListResponse<ProviderInfo>;
export type ProviderStartedResponse = ApiResponse<ProviderStarted>;
export type ProviderFinishResponse = ApiResponse<ProviderFinish>;
export type ProviderLinkedResponse = ApiResponse<ProviderLinked>;
export type ProviderIdentitiesResponse = ApiResponse<ProviderIdentities>;

/** The path below the app address a provider sends the browser back to. */
export const PROVIDER_RETURN_PATH = '/auth/return';
