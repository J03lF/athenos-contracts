/**
 * Code connections of a workspace and a ticket's development links (G-021):
 * a plain GitHub webhook tells Athenos about branches, commits and pull
 * requests that name a ticket key. Generated from
 * `rust/athenos-contracts/src/code_links.rs` by ts-rs; the limits and names
 * below mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Ids are UUID strings,
 * timestamps RFC 3339.
 *
 * Owners and admins manage the connections (`workspace.settings.edit`,
 * reads included); a ticket's links are read by whoever reads the ticket.
 * The secret of a connection is shown once, when it is minted (create,
 * rotate). Athenos never calls GitHub, and of a delivery it keeps the
 * links only, never the payload.
 */
export type { CodeConnectionCreatedResponse } from '../generated/code_links/CodeConnectionCreatedResponse';
export type { CodeConnectionResponse } from '../generated/code_links/CodeConnectionResponse';
export type { CodeConnectionSecretResponse } from '../generated/code_links/CodeConnectionSecretResponse';
export type { CodeDeliveriesResponse } from '../generated/code_links/CodeDeliveriesResponse';
export type { CodeDeliveryResponse } from '../generated/code_links/CodeDeliveryResponse';
export type { CodeHookEvent } from '../generated/code_links/CodeHookEvent';
export type { CodeHookOutcome } from '../generated/code_links/CodeHookOutcome';
export type { CodeHookReceipt } from '../generated/code_links/CodeHookReceipt';
export type { CodeHookRefusal } from '../generated/code_links/CodeHookRefusal';
export type { CodeLinkKind } from '../generated/code_links/CodeLinkKind';
export type { CodeLinkResponse } from '../generated/code_links/CodeLinkResponse';
export type { CodeLinkState } from '../generated/code_links/CodeLinkState';
export type { CodeProvider } from '../generated/code_links/CodeProvider';
export type { CreateCodeConnectionRequest } from '../generated/code_links/CreateCodeConnectionRequest';
export type { DeleteCodeConnectionResponse } from '../generated/code_links/DeleteCodeConnectionResponse';
export type { TicketCodeLinksResponse } from '../generated/code_links/TicketCodeLinksResponse';
export type { UpdateCodeConnectionRequest } from '../generated/code_links/UpdateCodeConnectionRequest';
export type { WorkspaceCodeConnectionsResponse } from '../generated/code_links/WorkspaceCodeConnectionsResponse';

/** The most code connections a workspace may hold. */
export const CODE_CONNECTION_MAX_PER_WORKSPACE = 10;
/** A connection's name, after trimming. */
export const CODE_CONNECTION_NAME_MAX_CHARS = 80;
/** The largest webhook body taken, in bytes. */
export const CODE_HOOK_MAX_BYTES = 1024 * 1024;
/** Deliveries per connection and minute. */
export const CODE_HOOK_PER_MINUTE = 120;
/** Deliveries the settings list per connection. */
export const CODE_DELIVERY_LOG_SIZE = 50;
/** Links a ticket lists. */
export const CODE_LINKS_PER_TICKET = 100;
/** The prefix of a connection's secret. */
export const CODE_HOOK_SECRET_PREFIX = 'athook_';
