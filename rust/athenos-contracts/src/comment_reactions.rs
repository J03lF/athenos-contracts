//! Reactions to a ticket's comments (CMP-16): five fixed signs, so that
//! "agreed" and "looks fine" need no comment of their own.
//!
//! `PUT` and `DELETE /work/tickets/:id/comments/:comment_id/reactions/:reaction`
//! set and take back the caller's own; both answer `204` and both may be
//! sent twice. Whoever may comment on the ticket may react (`comment.create`).
//! They are read with the comments ([`crate::work::TicketCommentResponse`]).
//!
//! A reaction is for the people of the project: the customer of a request
//! never sees one on their status page, whoever wrote the comment. Only the
//! comment's author hears of it, by a notice
//! ([`crate::notices::NOTICE_COMMENT_REACTION`]) and never by mail; it is no
//! line of the ticket's history and makes nobody watch.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// The most names one reaction carries; `count` says how many there are.
pub const COMMENT_REACTION_NAMES_MAX: usize = 10;

/// The signs a comment can be answered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum CommentReactionKind {
    ThumbsUp,
    Check,
    Heart,
    Eyes,
    Thanks,
}

impl CommentReactionKind {
    /// In the order a client offers and shows them.
    pub const ALL: [Self; 5] = [
        Self::ThumbsUp,
        Self::Check,
        Self::Heart,
        Self::Eyes,
        Self::Thanks,
    ];

    /// As in the path, on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ThumbsUp => "thumbs_up",
            Self::Check => "check",
            Self::Heart => "heart",
            Self::Eyes => "eyes",
            Self::Thanks => "thanks",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

/// One sign under a comment: how many people set it, and who.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct CommentReactionSummary {
    pub reaction: CommentReactionKind,
    /// Everybody who set it, the reader included.
    pub count: u32,
    /// The reader is one of them.
    pub mine: bool,
    /// The others, who set it first standing first; at most
    /// [`COMMENT_REACTION_NAMES_MAX`].
    pub names: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_sign_has_one_name_in_the_path_on_the_wire_and_in_the_database() {
        for kind in CommentReactionKind::ALL {
            assert_eq!(serde_json::to_value(kind).unwrap(), json!(kind.as_str()));
            assert_eq!(CommentReactionKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(CommentReactionKind::parse("party"), None);
        assert_eq!(CommentReactionKind::parse("Check"), None);
    }
}
