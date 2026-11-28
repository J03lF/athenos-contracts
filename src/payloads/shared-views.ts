/**
 * Shared views wire types (G-081): named ticket views a team or the whole
 * workspace keeps. Generated from
 * `rust/athenos-contracts/src/shared_views.rs` by ts-rs; the limits below
 * mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Ids are UUID strings,
 * timestamps RFC 3339.
 *
 * A view stores a question, never an answer: the filters as the Tickets
 * page writes them into its URL, the layout, the order and the schema
 * version. Opening one runs the ordinary ticket reads with the reader's own
 * rights. Personal views stay in the user's settings (`SavedView`).
 *
 * Permissions: every member reads the workspace's views; a team's are read
 * by its members and by whoever may write them. `view.share.workspace`
 * (owners and admins) writes the workspace's, `view.share.team` a team's:
 * its members above the guest tier, and whoever manages teams. A
 * non-member, or an id of another workspace, answers 403. A name its place
 * already has, the workspace's limit and an edit of an older version answer
 * 409.
 */

/** Shared views of one workspace, its teams' included. */
export const SHARED_VIEWS_PER_WORKSPACE = 100;
/** A view's name, after trimming. */
export const SHARED_VIEW_MAX_NAME_CHARS = 48;
/** The filters of one view as JSON, in UTF-8 bytes. */
export const SHARED_VIEW_FILTERS_MAX_BYTES = 8 * 1024;
/** Filter keys of one view. */
export const SHARED_VIEW_MAX_FILTER_KEYS = 32;
/** Values of one filter key. */
export const SHARED_VIEW_MAX_VALUES = 50;
/** The shape of `filters` a request names. */
export const SHARED_VIEW_SCHEMA_VERSION = 1;
/** `409` reason of a create past the limit (`details.limit`). */
export const SHARED_VIEW_LIMIT_REASON = 'shared_view_limit';
/** `409` reason of a name its place already has. */
export const SHARED_VIEW_NAME_TAKEN_REASON = 'shared_view_name_taken';

export type { CreateSharedViewRequest } from '../generated/shared_views/CreateSharedViewRequest';
export type { SharedViewFilterValue } from '../generated/shared_views/SharedViewFilterValue';
export type { SharedViewLayout } from '../generated/shared_views/SharedViewLayout';
export type { SharedViewListResponse } from '../generated/shared_views/SharedViewListResponse';
export type { SharedViewResponse } from '../generated/shared_views/SharedViewResponse';
export type { SharedViewScope } from '../generated/shared_views/SharedViewScope';
export type { SharedViewTeam } from '../generated/shared_views/SharedViewTeam';
export type { UpdateSharedViewRequest } from '../generated/shared_views/UpdateSharedViewRequest';
