/**
 * Access keys for scripts (CMP-18): what a person hands a script instead of
 * their session. Generated from `rust/athenos-contracts/src/access_keys.rs`
 * by ts-rs; the limits and reasons below mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Ids are UUID strings,
 * timestamps RFC 3339.
 *
 * A key belongs to one person and one workspace and never carries more than
 * the person may do there now. The server keeps its hash and the last
 * characters (`hint`); the whole key is in the answer that made it
 * (`AccessKeyCreatedResponse.secret`) and nowhere else. Making one needs the
 * current password (`401` `ATH-ACCOUNT-003` when it is wrong) and the
 * workspace's switch (`WorkspaceSettings.access_keys_enabled`, off at
 * first). Changing or resetting the password ends every key; signing out
 * everywhere deletes them.
 */

/** What every access key begins with. */
export const ACCESS_KEY_PREFIX = 'athk_';
/** Valid keys one person keeps in one workspace. */
export const ACCESS_KEYS_PER_WORKSPACE = 10;
/** A key's name: 1 to this many characters, trimmed. */
export const ACCESS_KEY_NAME_MAX_CHARS = 60;
/** How long a key may last, in days. */
export const ACCESS_KEY_EXPIRY_DAYS = [30, 90, 365] as const;
/** The days proposed. */
export const ACCESS_KEY_DEFAULT_EXPIRY_DAYS = 90;
/** Requests per minute and key (`429` with `Retry-After`). */
export const ACCESS_KEY_REQUESTS_PER_MINUTE = 120;

/** `403` reason: the route is not open to keys. */
export const ACCESS_KEY_ROUTE_REASON = 'access_key_route';
/** `403` reason: the route writes and the key only reads. */
export const ACCESS_KEY_SCOPE_REASON = 'access_key_scope';
/** `409` reason: the person's keys there are at the limit (`details.limit`). */
export const ACCESS_KEY_LIMIT_REASON = 'access_key_limit';
/** `409` reason: the workspace has not switched access keys on. */
export const ACCESS_KEYS_OFF_REASON = 'access_keys_off';
/** `409` reason: the account has no password yet; the person sets one first. */
export const ACCESS_KEY_PASSWORD_MISSING_REASON = 'password_missing';

export type { AccessKeyCreatedResponse } from '../generated/access_keys/AccessKeyCreatedResponse';
export type { AccessKeyIdentityResponse } from '../generated/access_keys/AccessKeyIdentityResponse';
export type { AccessKeyListResponse } from '../generated/access_keys/AccessKeyListResponse';
export type { AccessKeyResponse } from '../generated/access_keys/AccessKeyResponse';
export type { AccessKeyRevokedResponse } from '../generated/access_keys/AccessKeyRevokedResponse';
export type { AccessKeyScope } from '../generated/access_keys/AccessKeyScope';
export type { AccessKeyState } from '../generated/access_keys/AccessKeyState';
export type { CreateAccessKeyRequest } from '../generated/access_keys/CreateAccessKeyRequest';
