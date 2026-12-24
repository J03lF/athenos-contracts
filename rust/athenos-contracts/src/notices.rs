//! Notices: one line in one person's inbox about something that happened
//! to them (CMP-15 and what follows it), beside the entries the activity
//! feed gives and the digests. A notice is never mailed.
//!
//! `GET /work/inbox?with_notices=true` answers them as
//! [`crate::work::InboxResponse::notices`].
//!
//! A person sets some of them for themselves (CMP-10): a reminder of a
//! ticket, or a notice that comes again later. Until then it is in no inbox,
//! only in the list of what is still to come:
//!
//! - `POST /work/reminders`: [`CreateReminderRequest`], answers the
//!   [`InboxNotice`] that will show, its `created_at` the time it does.
//! - `GET /work/reminders`: the caller's own still to come, the next one
//!   first ([`crate::work::PerUserListQuery`] without `limit`).
//! - `DELETE /work/reminders/:id`: takes one back; `204`.

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use ts_rs::TS;
use utoipa::ToSchema;

/// [`InboxNotice::kind`]: somebody put the reader on a ticket's watch list
/// (`PUT /work/tickets/:id/watchers/:user_id`).
pub const NOTICE_WATCH_ADDED: &str = "watch_added";
/// [`InboxNotice::kind`]: a page of the docs mentions the reader, who was
/// not in its text before (DAY-20).
pub const NOTICE_DOC_MENTIONED: &str = "doc_mentioned";
/// [`InboxNotice::kind`]: somebody reacted to the reader's comment (CMP-16).
/// One per comment and person; `metadata.reaction` is the sign they set
/// last (`crate::comment_reactions::CommentReactionKind`), as it is now:
/// taken back, the notice is gone.
pub const NOTICE_COMMENT_REACTION: &str = "comment_reaction";
/// [`InboxNotice::kind`]: the time has come that the reader asked to be
/// reminded of a ticket at (`POST /work/reminders`, CMP-10).
pub const NOTICE_TICKET_REMINDER: &str = "ticket_reminder";
/// [`InboxNotice::kind`]: a ticket waits longer in one status than its
/// project allows (`crate::automations`, CMP-5). `metadata`: `since` (RFC
/// 3339, when it entered the status), `status` (the key) and `days` (whole
/// ones, when the notice was written). Nobody did it.
pub const NOTICE_TICKET_WAITING: &str = "ticket_waiting";

/// The key of the person's `preferences` with the groups of notices they
/// do not want, a list of [`NOTICE_GROUP_DOCS`] and what follows it; absent
/// or empty, they get all. The server asks it when it writes a notice, so
/// one that is there stays. A kind of no group cannot be switched off.
pub const NOTICES_OFF: &str = "notices_off";
/// [`NOTICES_OFF`]: a mention in the docs.
pub const NOTICE_GROUP_DOCS: &str = "docs";
/// [`NOTICES_OFF`]: a reaction to a comment of theirs.
pub const NOTICE_GROUP_REACTIONS: &str = "reactions";

/// One notice. Read and archived like an entry: the `inbox_state` rules by
/// its `id` and `created_at`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct InboxNotice {
    pub id: String,
    /// What happened ([`NOTICE_WATCH_ADDED`], …). Open: a later server
    /// knows more kinds, and a client leaves out the ones it does not.
    pub kind: String,
    /// Who did it; `null` when nobody did (a reminder), or their account
    /// is gone.
    pub actor_id: Option<String>,
    /// Their display name, resolved by the server.
    pub actor_name: Option<String>,
    /// What it is about: `ticket`, `comment`, `doc` or `event`. Open like
    /// `kind`.
    pub subject_type: String,
    pub subject_id: String,
    /// The subject's title as it is now; of something that is gone, as it
    /// was.
    pub title: String,
    /// The ticket a `ticket` or `comment` notice opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticket: Option<NoticeTicket>,
    /// The page a `doc` notice opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doc: Option<NoticeDoc>,
    /// What the kind adds; `null` when it adds nothing.
    #[ts(type = "Record<string, unknown> | null")]
    #[schema(value_type = Option<Object>)]
    pub metadata: Option<JsonValue>,
    /// RFC 3339: since when it shows. What `inbox_state` compares.
    pub created_at: String,
}

/// How far ahead a reminder may lie, in days: a year, a leap year too.
pub const REMINDER_MAX_DAYS: i64 = 366;

/// `POST /work/reminders` (CMP-10): show the caller something again at
/// `remind_at`, in the future and at most [`REMINDER_MAX_DAYS`] ahead. Of
/// `ticket_id` and `notice_id` exactly one; else, and for a notice that
/// cannot wait (an event about to begin), `400`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/", optional_fields)]
pub struct CreateReminderRequest {
    /// RFC 3339.
    pub remind_at: String,
    /// A ticket the caller reads; `404` else. A person has one reminder of
    /// a ticket still to come: a new one takes its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_id: Option<String>,
    /// A notice in the caller's inbox, which comes again under a new id; the
    /// one there stays as it is, for the client to archive. `404` for any
    /// other id, also a digest's or an entry's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice_id: Option<String>,
}

/// The ticket of a notice, as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct NoticeTicket {
    pub id: String,
    pub key: String,
    pub project_id: String,
}

/// The page of a notice, as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct NoticeDoc {
    pub id: String,
    pub slug: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a client reads of a kind it knows, and a notice without a
    /// ticket names none.
    #[test]
    fn a_notice_on_the_wire() {
        let notice = InboxNotice {
            id: "n1".into(),
            kind: NOTICE_WATCH_ADDED.into(),
            actor_id: Some("u1".into()),
            actor_name: Some("Lea Frei".into()),
            subject_type: "ticket".into(),
            subject_id: "t1".into(),
            title: "Login".into(),
            ticket: Some(NoticeTicket {
                id: "t1".into(),
                key: "WEB-7".into(),
                project_id: "p1".into(),
            }),
            doc: None,
            metadata: None,
            created_at: "2026-12-23T08:00:00Z".into(),
        };
        let wire = serde_json::to_value(&notice).expect("serialise");
        assert_eq!(wire["kind"], "watch_added");
        assert_eq!(wire["ticket"]["key"], "WEB-7");
        assert!(wire.get("doc").is_none(), "{wire}");
        assert!(wire["metadata"].is_null() && wire.get("metadata").is_some());
        assert_eq!(
            serde_json::from_value::<InboxNotice>(wire).expect("read back"),
            notice
        );
    }

    /// One of the two is named, the other left out, and nothing else goes.
    #[test]
    fn a_reminder_on_the_wire() {
        let wire = serde_json::json!({
            "remind_at": "2026-12-24T08:00:00+01:00",
            "ticket_id": "t1",
        });
        let asked: CreateReminderRequest =
            serde_json::from_value(wire.clone()).expect("deserialise");
        assert_eq!(asked.ticket_id.as_deref(), Some("t1"));
        assert_eq!(asked.notice_id, None);
        assert_eq!(serde_json::to_value(&asked).expect("serialise"), wire);
        let more = serde_json::json!({ "remind_at": "2026-12-24", "user_id": "u2" });
        assert!(serde_json::from_value::<CreateReminderRequest>(more).is_err());
    }
}
