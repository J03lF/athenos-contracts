import type {
  AuthChallengeResponse,
  AuthSessionResponse,
  AuthUserResponse,
  ChallengeResendResponse,
  FeatureFlagListResponse,
  LoginConfirmRequest,
  LoginRequest,
  LogoutResponse,
  PasswordConfirmResponse,
  PasswordResetConfirmRequest,
  PasswordResetRequest,
  PasswordResetResponse,
  RegisterConfirmRequest,
  RegisterRequest,
  RegistrationPolicyResponse,
  SessionListResponse,
  StreamTicketResponse,
} from '../payloads/auth';
import { BOOT_PARAM, BOOT_PARAM_VALUE, type AuthBootResponse } from '../payloads/boot';
import type { AthenosHttpClient } from '../http';

export class AuthApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  login(request: LoginRequest): Promise<AuthChallengeResponse> {
    return this.http.post('/auth/login/request', request);
  }

  confirmLogin(request: LoginConfirmRequest): Promise<AuthSessionResponse> {
    return this.http.post('/auth/login/confirm', request);
  }

  register(request: RegisterRequest): Promise<AuthChallengeResponse> {
    return this.http.post('/auth/register/request', request);
  }

  confirmRegister(request: RegisterConfirmRequest): Promise<AuthSessionResponse> {
    return this.http.post('/auth/register/confirm', request);
  }

  /** Sends a new code for an open login or register challenge. */
  resendChallenge(challengeId: string): Promise<ChallengeResendResponse> {
    return this.http.post(`/auth/challenge/${encodeURIComponent(challengeId)}/resend`, {});
  }

  me(): Promise<AuthUserResponse> {
    return this.http.get('/auth/me');
  }

  registrationPolicy(): Promise<RegistrationPolicyResponse> {
    return this.http.get('/auth/registration');
  }

  logout(): Promise<LogoutResponse> {
    return this.http.post('/auth/logout', {});
  }

  refresh(): Promise<AuthSessionResponse> {
    return this.http.post('/auth/refresh', {});
  }

  /**
   * The refresh with the boot facts beside the session (P9a). An edge
   * before P9a drops the parameter and answers the plain refresh, without
   * `boot`.
   */
  refreshWithBoot(): Promise<AuthBootResponse> {
    return this.http.post(`/auth/refresh?${BOOT_PARAM}=${BOOT_PARAM_VALUE}`, {});
  }

  passwordReset(request: PasswordResetRequest): Promise<PasswordResetResponse> {
    return this.http.post('/auth/password/reset', request);
  }

  confirmPasswordReset(request: PasswordResetConfirmRequest): Promise<PasswordConfirmResponse> {
    return this.http.post('/auth/password/confirm', request);
  }

  listSessions(): Promise<SessionListResponse> {
    return this.http.get('/auth/sessions');
  }

  revokeSession(sessionId: string): Promise<LogoutResponse> {
    return this.http.post(`/auth/sessions/${sessionId}/revoke`, {});
  }

  revokeAllSessions(): Promise<LogoutResponse> {
    return this.http.post('/auth/sessions/revoke-all', {});
  }

  featureFlags(): Promise<FeatureFlagListResponse> {
    return this.http.get('/auth/features');
  }

  /** A one-time ticket for opening an event stream as this user (3.6d). */
  streamTicket(): Promise<StreamTicketResponse> {
    return this.http.post('/auth/stream-ticket', {});
  }
}
