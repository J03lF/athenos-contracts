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
/** A page of the docs mentions the reader, who was not in its text before. */
export const NOTICE_DOC_MENTIONED = 'doc_mentioned';
/**
 * Somebody reacted to the reader's comment; `metadata.reaction` is the sign
 * they set last (`CommentReactionKind`).
 */
export const NOTICE_COMMENT_REACTION = 'comment_reaction';
/** The time has come that the reader asked to be reminded of a ticket at (CMP-10). */
export const NOTICE_TICKET_REMINDER = 'ticket_reminder';
/**
 * A ticket waits longer in one status than its project allows (CMP-5).
 * `metadata`: `since` (RFC 3339), `status` (the key), `days`.
 */
export const NOTICE_TICKET_WAITING = 'ticket_waiting';

/** How far ahead a reminder may lie, in days. */
export const REMINDER_MAX_DAYS = 366;

/**
 * The key of `preferences` with the groups of notices the person does not
 * want (`NOTICE_GROUP_DOCS`, …); absent or empty, they get all.
 */
export const NOTICES_OFF = 'notices_off';
/** `NOTICES_OFF`: a mention in the docs. */
export const NOTICE_GROUP_DOCS = 'docs';
/** `NOTICES_OFF`: a reaction to a comment of theirs. */
export const NOTICE_GROUP_REACTIONS = 'reactions';

export type { CreateReminderRequest } from '../generated/work/CreateReminderRequest';
export type { InboxNotice } from '../generated/work/InboxNotice';
export type { NoticeDoc } from '../generated/work/NoticeDoc';
export type { NoticeTicket } from '../generated/work/NoticeTicket';
