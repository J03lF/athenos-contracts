//! Which tickets of a workspace changed (B5, W7-P): so open lists, boards,
//! counts and overviews stay fresh when someone else writes, without
//! reading everything again. The TypeScript in `src/generated/work/` is
//! generated from these types (see `tests/ts_bindings.rs`).
//!
//! **The core** answers what changed since a cursor:
//! `GET /work/workspaces/{id}/ticket-changes?since=<cursor>` →
//! `{ "data": TicketChangesResponse }`. Without `since` it names no
//! change and only hands out the cursor of "now", the start of a watch.
//! Members only (`403` otherwise), every project of the workspace.
//!
//! **The gateway** turns that into a live stream for the browser:
//! `GET /work/workspaces/{id}/tickets/stream?token=<stream ticket>`
//! (server-sent events, a stream ticket of `POST /auth/stream-ticket` is
//! required, the per-user stream limits apply). It asks the core every few
//! seconds **as the user who opened it**, so membership is judged on every
//! poll, and sends:
//! - [`TICKET_STREAM_READY`] once, when the watch has its cursor;
//! - [`TICKET_STREAM_CHANGED`] with a [`TicketChangedEvent`] whenever
//!   tickets changed (created, edited, moved, deleted, restored);
//! - [`TICKET_STREAM_RESYNC`] when it may have missed changes (the core
//!   was away, or more changed than one poll carries): read the sets
//!   again;
//! - [`TICKET_STREAM_CLOSED`] with a [`TicketStreamClosed`] right before
//!   it ends on its own: the sign-in expired (ask for a new stream ticket
//!   and open again) or the workspace is no longer the user's (stop).
//!
//! A change names the ticket and its version, never its content: a client
//! that holds the ticket at an older version reads it (or its set) again,
//! one that holds this version ignores it. A change may come twice
//! (polls overlap by a moment so none slips between two); the version
//! makes the second one a no-op.
//!
//! **The ticket trash (N-19).** A delete moves the ticket to the
//! workspace's trash, which raises its version: its change is
//! `deleted: true` at that version (non-null from then on; an older core,
//! which deleted for good, sent `null`). A restore is an ordinary change
//! (`deleted: false`) at a newer version still, so a client that dropped the
//! ticket reads it again, and a stream that already passed the delete does
//! not take the restore for a repeat. Removing a ticket from the trash for
//! good sends no change: it was reported deleted when it went in.
//!
//! **A ticket's thread (G-064).** What happens below a ticket without
//! changing the ticket itself (a comment written, edited or deleted, another
//! line of its activity) raises no ticket version. The core names it in
//! `thread` of the same answer, and the gateway sends it as
//! [`TICKET_STREAM_THREAD_CHANGED`] with a [`TicketThreadChangedEvent`].
//! The stream is the whole workspace's, and not everyone on it may read
//! every ticket: a [`TicketThreadChange`] names the ticket, the comment and
//! a version, **never a text, an author or what was done**. A client that
//! shows that ticket reads its comments and activity again, as itself, by
//! the ordinary routes, which judge its rights; any other client ignores
//! it. A thread change may come twice too, and reading again is harmless.
//!
//! **Not everyone reaches the whole workspace (CMP-2).** A project guest
//! gets the changes of their chosen projects only, and `reach` of the
//! answer tells one selection from another. One poller may therefore serve
//! only watchers of the same workspace *and* the same `reach`: an answer
//! with another `reach` than the channel's belongs to nobody on it. A
//! gateway that keeps to this says so with `scoped=true`; without it the
//! core refuses a project guest (`403`), so a gateway from before never
//! hands their answer to members or the members' to them. Members get the
//! same answer either way, without a `reach`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// The most changes one answer carries; `more` says whether others wait.
pub const TICKET_CHANGES_MAX: usize = 200;

/// How far each poll looks back before its cursor, in milliseconds: a
/// write whose transaction began before the last poll and committed after
/// it still has an earlier timestamp.
pub const TICKET_CHANGES_OVERLAP_MS: i64 = 3_000;

/// The longest cursor the core reads.
pub const TICKET_CHANGES_CURSOR_MAX_CHARS: usize = 64;

/// SSE event names of the gateway's ticket stream.
pub const TICKET_STREAM_READY: &str = "ready";
pub const TICKET_STREAM_CHANGED: &str = "ticket_changed";
pub const TICKET_STREAM_RESYNC: &str = "resync";
pub const TICKET_STREAM_CLOSED: &str = "closed";
/// A [`TicketThreadChangedEvent`]: comments or activity of tickets changed
/// (G-064). A gateway from before it never sends it, a client from before
/// it never listens for it.
pub const TICKET_STREAM_THREAD_CHANGED: &str = "thread_changed";

/// `GET /work/workspaces/{id}/ticket-changes`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct TicketChangesQuery {
    /// `cursor` of the answer before; absent: start watching now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// The caller keeps answers of different `reach` apart (CMP-2). Without
    /// `true` a project guest is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scoped: Option<bool>,
}

/// One ticket that changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TicketChange {
    pub ticket_id: String,
    /// Its project now; may be `null` for a deleted ticket.
    pub project_id: Option<String>,
    /// Its version now. For a deleted ticket the version its move to the
    /// trash gave it; `null` only from an older core (see the module
    /// documentation).
    pub version: Option<i64>,
    /// The ticket is gone for its readers: in the trash, or (an older core)
    /// deleted for good. Its subtasks went with it and change on their own.
    pub deleted: bool,
    /// RFC 3339: when it changed.
    pub at: String,
}

/// Something happened below a ticket that left the ticket's own version
/// alone (G-064): a comment was written, edited or deleted, or its activity
/// got a line. Ids and a version only, never content (see the module
/// documentation): whoever shows the ticket reads its thread again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TicketThreadChange {
    pub ticket_id: String,
    /// The comment written, edited or deleted; `null` for a line of the
    /// ticket's activity that belongs to no comment.
    pub comment_id: Option<String>,
    /// Rises with every change of this thread: the microseconds since the
    /// epoch of the change. The same `(ticket_id, comment_id, version)` is
    /// the same change, come twice.
    pub version: i64,
}

/// `GET /work/workspaces/{id}/ticket-changes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TicketChangesResponse {
    /// Oldest first.
    pub changes: Vec<TicketChange>,
    /// What changed below tickets (G-064), oldest first; one entry per
    /// ticket and comment, at its last change. Absent from a core before
    /// it. At most [`TICKET_CHANGES_MAX`], counted on its own; `more` is
    /// set when either list was cut.
    #[serde(default)]
    pub thread: Vec<TicketThreadChange>,
    /// Opaque; the `since` of the next ask.
    pub cursor: String,
    /// More changes than [`TICKET_CHANGES_MAX`] were waiting: ask again
    /// at once with `cursor`.
    pub more: bool,
    /// Absent: the whole workspace. Otherwise an opaque checksum of the
    /// projects the asking guest reaches (CMP-2); another value means
    /// another selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reach: Option<String>,
}

/// `ticket_changed` of the gateway's stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TicketChangedEvent {
    pub workspace_id: String,
    pub changes: Vec<TicketChange>,
}

/// `thread_changed` of the gateway's stream (G-064).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TicketThreadChangedEvent {
    pub workspace_id: String,
    pub changes: Vec<TicketThreadChange>,
}

/// Why the gateway's ticket stream ends on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum TicketStreamCloseReason {
    /// The sign-in behind the stream ticket is no longer valid: get a new
    /// stream ticket (after refreshing the session) and open again.
    Expired,
    /// The workspace is not the user's (any more): do not reopen.
    Forbidden,
}

/// `closed` of the gateway's stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TicketStreamClosed {
    pub reason: TicketStreamCloseReason,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_close_reason_is_snake_case() {
        let closed = TicketStreamClosed {
            reason: TicketStreamCloseReason::Expired,
        };
        assert_eq!(
            serde_json::to_value(closed).unwrap_or_default(),
            serde_json::json!({ "reason": "expired" })
        );
    }

    #[test]
    fn a_thread_change_carries_ids_and_a_version_and_nothing_else() {
        let change = TicketThreadChange {
            ticket_id: "t".to_string(),
            comment_id: Some("c".to_string()),
            version: 7,
        };
        let json = serde_json::to_value(change).unwrap_or_default();
        let mut keys: Vec<&str> = json
            .as_object()
            .map(|o| o.keys().map(String::as_str).collect())
            .unwrap_or_default();
        keys.sort_unstable();
        assert_eq!(keys, ["comment_id", "ticket_id", "version"]);
    }

    #[test]
    fn an_answer_of_a_core_before_the_thread_reads_as_no_thread_change() {
        let answer: TicketChangesResponse = serde_json::from_str(
            r#"{"changes":[],"cursor":"1","more":false}"#,
        )
        .unwrap_or_else(|_| TicketChangesResponse {
            changes: Vec::new(),
            thread: vec![TicketThreadChange {
                ticket_id: String::new(),
                comment_id: None,
                version: 0,
            }],
            cursor: String::new(),
            more: true,
            reach: Some(String::new()),
        });
        assert!(answer.thread.is_empty());
        assert_eq!(answer.reach, None, "the whole workspace");
        assert_eq!(answer.cursor, "1");
    }
}
