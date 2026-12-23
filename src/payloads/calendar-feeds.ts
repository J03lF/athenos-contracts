/**
 * A person's calendar link (CMP-19): their events and due dates to read in
 * a calendar app of their own. Generated from
 * `rust/athenos-contracts/src/calendar_feeds.rs` by ts-rs; the reason below
 * mirrors the constant there.
 *
 * Every response is wrapped as `{ data: … }`. Ids are UUID strings,
 * timestamps RFC 3339.
 *
 * One link per person and workspace, and whoever has it reads along without
 * signing in. The server keeps its hash; its address is in the answer that
 * made it (`CalendarFeedCreatedResponse.path`, below `/api/v1`) and nowhere
 * else, and making it again ends the one before. Making one needs the
 * current password (`401` `ATH-ACCOUNT-003` when it is wrong, `409`
 * `password_missing` for an account without one) and the workspace's switch
 * (`WorkspaceSettings.calendar_feed_enabled`, off at first). Changing or
 * resetting the password ends every link; signing out everywhere deletes
 * them.
 */

/** `409` reason: the workspace has not switched calendar links on. */
export const CALENDAR_FEED_OFF_REASON = 'calendar_feed_off';

export type { CalendarFeedCreatedResponse } from '../generated/calendar_feeds/CalendarFeedCreatedResponse';
export type { CalendarFeedElsewhere } from '../generated/calendar_feeds/CalendarFeedElsewhere';
export type { CalendarFeedRemovedResponse } from '../generated/calendar_feeds/CalendarFeedRemovedResponse';
export type { CalendarFeedResponse } from '../generated/calendar_feeds/CalendarFeedResponse';
export type { CalendarFeedState } from '../generated/calendar_feeds/CalendarFeedState';
export type { CalendarFeedStatusResponse } from '../generated/calendar_feeds/CalendarFeedStatusResponse';
export type { CreateCalendarFeedRequest } from '../generated/calendar_feeds/CreateCalendarFeedRequest';
