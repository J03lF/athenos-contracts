//! Notices: one line in one person's inbox about something that happened
//! to them (CMP-15 and what follows it), beside the entries the activity
//! feed gives and the digests. A notice is never mailed.
//!
//! `GET /work/inbox?with_notices=true` answers them as
//! [`crate::work::InboxResponse::notices`].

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
}
