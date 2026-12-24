//! Text templates contracts (CMP-12): the snippets and the ticket templates
//! of a workspace. The gateway parses request bodies with these types
//! before forwarding; the TypeScript in `src/generated/text_templates/` is
//! generated from them (see `tests/ts_bindings.rs`). Request bodies refuse
//! unknown fields.
//!
//! Every response is wrapped as `{ "data": … }`. Ids and timestamps travel
//! as strings (UUID, RFC 3339).
//!
//! A **snippet** is a text a comment or a ticket's description takes at the
//! caret. A **ticket template** is what a new ticket starts from: a
//! description (`body`) and [`TextTemplateFields`]. Using one copies it: a
//! ticket or a comment never points at the template it came from, and
//! changing or deleting the template changes neither.
//!
//! Server rules: a name of 1 to [`TEXT_TEMPLATE_MAX_NAME_CHARS`] characters
//! on one line, unique per workspace and kind ignoring case; a snippet
//! holds text, at most [`SNIPPET_MAX_CHARS`] characters (a comment's
//! limit), and no `fields`; a ticket template's description at most
//! [`TICKET_TEMPLATE_BODY_MAX_BYTES`] bytes (a ticket type's template), it
//! may be empty; at most [`TEXT_TEMPLATES_PER_KIND`] per workspace and
//! kind. References to inline images are taken out of a body as it is
//! saved: a picture shows only in the ticket it hangs on.
//!
//! `fields` are checked by shape only. A type or a label deleted since is
//! no error: whoever uses the template leaves it out.
//!
//! Permissions (`crate::policy`): every member reads the list. A guest, of
//! the workspace or of single projects, reads an empty one: a snippet may
//! hold what is only said inside. `ticket_types.manage` writes (owners and
//! admins, or a role that carries it). A non-member answers 403.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::limits::COMMENT_MAX_CHARS;
use crate::work::TicketPriority;

/// Templates of one kind in one workspace.
pub const TEXT_TEMPLATES_PER_KIND: usize = 100;
/// A template's name, after trimming.
pub const TEXT_TEMPLATE_MAX_NAME_CHARS: usize = 60;
/// A snippet, in characters: what a comment takes.
pub const SNIPPET_MAX_CHARS: usize = COMMENT_MAX_CHARS;
/// A ticket template's description, in UTF-8 bytes: what a ticket type's
/// template takes.
pub const TICKET_TEMPLATE_BODY_MAX_BYTES: usize = 8 * 1024;
/// Labels of one ticket template.
pub const TICKET_TEMPLATE_MAX_LABELS: usize = 50;

/// `409` reason of a create past [`TEXT_TEMPLATES_PER_KIND`]
/// (`details.limit`).
pub const TEXT_TEMPLATE_LIMIT_REASON: &str = "text_template_limit";
/// `409` reason of a name another template of the kind has.
pub const TEXT_TEMPLATE_NAME_TAKEN_REASON: &str = "text_template_name_taken";

/// What a template is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "text_templates/")]
pub enum TextTemplateKind {
    /// A text put into a comment or a description.
    Snippet,
    /// What a new ticket starts from.
    Ticket,
}

impl TextTemplateKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            TextTemplateKind::Snippet => "snippet",
            TextTemplateKind::Ticket => "ticket",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "snippet" => Some(TextTemplateKind::Snippet),
            "ticket" => Some(TextTemplateKind::Ticket),
            _ => None,
        }
    }
}

/// What a ticket template sets besides the description. An absent part is
/// one the template says nothing about: the new ticket keeps its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "text_templates/", optional_fields)]
pub struct TextTemplateFields {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The key of a ticket type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub priority: Option<TicketPriority>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_points: Option<i32>,
    /// At most [`TICKET_TEMPLATE_MAX_LABELS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub label_ids: Vec<String>,
}

/// A snippet or a ticket template.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "text_templates/")]
pub struct TextTemplateResponse {
    pub id: String,
    pub workspace_id: String,
    pub kind: TextTemplateKind,
    pub name: String,
    /// Markdown: the snippet, or the ticket's description.
    pub body: String,
    /// Empty for a snippet.
    pub fields: TextTemplateFields,
    /// Rises with every write: an edit names the one it was made from.
    pub version: i64,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
}

/// `GET /work/workspaces/:id/text-templates`: both kinds, by name; empty
/// for a guest.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "text_templates/")]
pub struct TextTemplateListResponse {
    pub templates: Vec<TextTemplateResponse>,
    /// [`TEXT_TEMPLATES_PER_KIND`].
    pub limit: usize,
    /// Whether the caller may add, change and delete templates.
    pub can_manage: bool,
}

/// `POST /work/workspaces/:id/text-templates`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "text_templates/", optional_fields)]
pub struct CreateTextTemplateRequest {
    pub kind: TextTemplateKind,
    pub name: String,
    pub body: String,
    /// Only for `ticket`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<TextTemplateFields>,
}

/// `PATCH /work/workspaces/:id/text-templates/:template_id`: the named
/// parts change, on the version the edit was made from. Another version is
/// a `409` `ATH-RES-003` with the template as it is now
/// (`details.current`), and nothing is written. The kind does not change.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "text_templates/", optional_fields)]
pub struct UpdateTextTemplateRequest {
    /// `version` of the template as the client last read it.
    pub expected_version: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// All of them, in place of those there were; only for `ticket`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<TextTemplateFields>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_kind_reads_as_it_is_written() {
        for kind in [TextTemplateKind::Snippet, TextTemplateKind::Ticket] {
            assert_eq!(TextTemplateKind::parse(kind.as_str()), Some(kind));
            assert_eq!(serde_json::to_value(kind).ok(), Some(json!(kind.as_str())));
        }
        assert_eq!(TextTemplateKind::parse("Snippet"), None);
    }

    #[test]
    fn a_snippet_is_created_without_fields() {
        let body = json!({ "kind": "snippet", "name": "Gruss", "body": "Guten Tag" });
        let parsed: CreateTextTemplateRequest =
            serde_json::from_value(body.clone()).expect("a snippet");
        assert_eq!(parsed.fields, None);
        assert_eq!(serde_json::to_value(&parsed).ok(), Some(body));
    }

    #[test]
    fn fields_say_only_what_the_template_sets() {
        assert_eq!(
            serde_json::to_value(TextTemplateFields::default()).ok(),
            Some(json!({}))
        );
        let full = json!({
            "title": "Neues Konto",
            "ticket_type": "task",
            "priority": "critical",
            "story_points": 3,
            "label_ids": ["6f1c7a52-6f0a-4a55-9e0b-8a1f2f9f0a01"],
        });
        let parsed: TextTemplateFields = serde_json::from_value(full.clone()).expect("all of them");
        assert_eq!(parsed.priority, Some(TicketPriority::Critical));
        assert_eq!(serde_json::to_value(&parsed).ok(), Some(full));
    }

    #[test]
    fn requests_refuse_what_they_do_not_know() {
        let unknown = [
            json!({ "kind": "snippet", "name": "a", "body": "b", "workspace_id": "x" }),
            json!({ "kind": "mail", "name": "a", "body": "b" }),
            json!({ "kind": "ticket", "name": "a", "body": "b", "fields": { "due_date": "x" } }),
            json!({ "kind": "ticket", "name": "a", "body": "b", "fields": { "priority": "crit" } }),
        ];
        for body in unknown {
            assert!(
                serde_json::from_value::<CreateTextTemplateRequest>(body.clone()).is_err(),
                "{body}"
            );
        }
        // The kind of a template stays what it is.
        let kind = json!({ "expected_version": 1, "kind": "ticket" });
        assert!(serde_json::from_value::<UpdateTextTemplateRequest>(kind).is_err());
        // An edit without its version is none.
        let blind = json!({ "name": "a" });
        assert!(serde_json::from_value::<UpdateTextTemplateRequest>(blind).is_err());
    }
}
