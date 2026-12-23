/**
 * Notices wire types (CMP-15): one line in one person's inbox about
 * something that happened to them, beside the entries and the digests.
 * Generated from `rust/athenos-contracts/src/notices.rs` by ts-rs; the
 * kinds below mirror the constants there.
 *
 * They come with `GET /work/inbox?with_notices=true` (`WorkClient
 * .inboxWithNotices`), newest first, and are read and archived by the same
 * `inbox_state` rules as an entry (`id` and `created_at`). `kind` and
 * `subject_type` are open: leave out a notice whose kind you do not know.
 */

/** Somebody put the reader on a ticket's watch list. */
export const NOTICE_WATCH_ADDED = 'watch_added';

export type { InboxNotice } from '../generated/work/InboxNotice';
export type { NoticeDoc } from '../generated/work/NoticeDoc';
export type { NoticeTicket } from '../generated/work/NoticeTicket';
