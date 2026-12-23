import type {
  AccessKeyCreatedResponse,
  AccessKeyListResponse,
  AccessKeyRevokedResponse,
  CreateAccessKeyRequest,
} from '../payloads/access-keys';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

/**
 * Access keys API surface (CMP-18): the caller's own keys for scripts. Only
 * with a session; a key never reads, makes or revokes one.
 */
export class AccessKeysApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  /** The caller's keys, newest first, the revoked ones left out. */
  list(workspaceId?: string): Promise<AccessKeyListResponse> {
    const query = workspaceId ? `?workspace_id=${encodeURIComponent(workspaceId)}` : '';
    return this.http
      .get<ApiEnvelope<AccessKeyListResponse>>(`/user/access-keys${query}`)
      .then(unwrap);
  }

  /** Make a key with the current password. The answer holds it, once. */
  create(body: CreateAccessKeyRequest): Promise<AccessKeyCreatedResponse> {
    return this.http
      .post<ApiEnvelope<AccessKeyCreatedResponse>>('/user/access-keys', body)
      .then(unwrap);
  }

  /** Close a key for good, from the next request on. */
  revoke(keyId: string): Promise<AccessKeyRevokedResponse> {
    return this.http
      .delete<ApiEnvelope<AccessKeyRevokedResponse>>(`/user/access-keys/${keyId}`)
      .then(unwrap);
  }
}
