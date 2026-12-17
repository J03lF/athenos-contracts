/**
 * Favourites wire types (G-089): what a person stars to find it again from
 * the side bar and the command palette. Generated from
 * `rust/athenos-contracts/src/favorites.rs` by ts-rs; the limits below
 * mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Ids are UUID strings (a
 * saved view's id is its own text), timestamps RFC 3339.
 *
 * A favourite is one person's, in one workspace: a ticket, a project, a
 * page of the docs, a shared view or one of the person's own saved views.
 * Every member keeps their own, guests included. The server lists only
 * what the person may still read and what is still there. At most
 * `FAVORITES_PER_WORKSPACE` per person and workspace (`409`,
 * `details.reason` `FAVORITE_LIMIT_REASON`); a target of another workspace
 * or one the person cannot read is a `404`. Every write answers the list.
 */

/** Favourites one person keeps in one workspace. */
export const FAVORITES_PER_WORKSPACE = 50;
/** A saved view's id: 1 to 64 letters, digits, `-` and `_`. */
export const FAVORITE_SAVED_VIEW_ID_MAX_CHARS = 64;
/** `409` reason of a favourite past the limit (`details.limit`). */
export const FAVORITE_LIMIT_REASON = 'favorite_limit';

export type { CreateFavoriteRequest } from '../generated/favorites/CreateFavoriteRequest';
export type { FavoriteKind } from '../generated/favorites/FavoriteKind';
export type { FavoriteListResponse } from '../generated/favorites/FavoriteListResponse';
export type { FavoriteResponse } from '../generated/favorites/FavoriteResponse';
export type { ReorderFavoritesRequest } from '../generated/favorites/ReorderFavoritesRequest';
