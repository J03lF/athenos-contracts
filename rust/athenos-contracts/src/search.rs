//! Ticket and doc search (roadmap step 3.9, search part):
//! `GET /work/workspaces/:workspace_id/search`.
//!
//! Full text (German stemming, German and English stop words, umlauts
//! folded) plus trigram matching on titles for typos, over the tickets of
//! one workspace the caller may list (403 for a non-member), and over its
//! live docs (title above body) as a separate list. Filters and facet
//! counts are computed by the server in the same statement.
//!
//! A ticket is also found by what its comments say (CMP-8), behind the
//! tickets that say it themselves, once, with its best comment.
//!
//! Highlights travel as parts (`TextPart`), never as markup: the client
//! renders `hit` parts as it likes. A secret shape in a ticket (keys,
//! tokens, passwords, URL credentials) is masked as `***` in titles and
//! snippets, and is never a search term.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::request_forms::CommentVisibility;
use crate::work::TicketPriority;

/// Query of `GET /work/workspaces/:workspace_id/search`. Lists are
/// comma-separated; within a list any value matches, all given filters
/// must hold.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "search/", optional_fields)]
pub struct SearchTicketsQuery {
    /// The text, at most 200 characters. A ticket key (`WEB-12`) finds that
    /// ticket first; the last word matches as a prefix while it is typed.
    /// Empty: the filtered list, most recently changed first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    /// Project ids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Statuses (`open,in_progress,…`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Ticket-type keys (`bug,feature,…`).
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub ticket_type: Option<String>,
    /// User ids, `me` or `none` (unassigned).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    /// Label ids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// `true`: archived projects' tickets too. Without it they are left
    /// out, unless the query is a ticket key (a key always finds its
    /// ticket) or `project_id` names the archived project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    /// Hits per answer, 1–50 (default 20). Facets and `total` count all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// Doc hits per answer, 0–20 (default 5; 0: no docs). Docs are searched
    /// for a text without a status, type, assignee or label filter; a
    /// project filter keeps the pages of those projects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_limit: Option<usize>,
}

/// What a hit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "search/")]
pub enum SearchHitKind {
    Ticket,
    Doc,
}

/// A piece of a title or snippet; `hit` marks a word the query found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "search/")]
pub struct TextPart {
    pub text: String,
    pub hit: bool,
}

/// The comment a ticket was found by (CMP-8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "search/")]
pub struct CommentSearchMatch {
    pub id: String,
    /// Who wrote it; nobody's id when `from_customer`.
    pub author_id: String,
    pub created_at: String,
    /// `customer`: the ticket's customer reads the comment too (CMP-7).
    pub visibility: CommentVisibility,
    /// The customer wrote it.
    pub from_customer: bool,
    /// About 180 characters of its text around the first match, `…` where
    /// cut, secrets masked. Plain text: a mention reads `@Name`.
    pub snippet: Vec<TextPart>,
}

/// One ticket found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "search/")]
pub struct TicketSearchHit {
    /// Always `ticket`.
    pub kind: SearchHitKind,
    pub id: String,
    pub project_id: String,
    /// `WEB-12`.
    pub key: String,
    pub sequence: i64,
    /// Secrets masked.
    pub title: String,
    /// The title in parts, the query's words marked.
    pub title_parts: Vec<TextPart>,
    /// About 180 characters of the description around the first match,
    /// `…` where cut; empty for an empty description.
    pub snippet: Vec<TextPart>,
    /// A status key (W4-F).
    pub status: String,
    #[serde(default)]
    #[ts(optional, as = "Option<crate::workflow::StatusCategory>")]
    pub status_category: crate::workflow::StatusCategory,
    pub ticket_type: String,
    #[schema(value_type = String)]
    pub priority: TicketPriority,
    pub assignee_id: Option<String>,
    pub updated_at: String,
    /// Relevance, for ordering only: the key match, full text and title
    /// similarity, weighted. 0 for the plain filtered list.
    pub score: f64,
    /// The query was this ticket's key.
    pub matched_key: bool,
    /// The comment that holds the words, where neither the key nor the
    /// ticket's own text does: the best one, the newest of equal ones.
    /// Absent for every other hit, and from a core before CMP-8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub comment: Option<CommentSearchMatch>,
}

/// One doc (live page) found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "search/")]
pub struct DocSearchHit {
    /// Always `doc`.
    pub kind: SearchHitKind,
    pub id: String,
    /// The page's address in its workspace.
    pub slug: String,
    pub collection_id: Option<String>,
    pub project_id: Option<String>,
    /// Secrets masked.
    pub title: String,
    pub title_parts: Vec<TextPart>,
    /// About 180 characters of the body (markdown source) around the first
    /// match.
    pub snippet: Vec<TextPart>,
    pub updated_at: String,
    pub score: f64,
}

/// How many matches have a value. `value` is `null` for "none"
/// (unassigned).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "search/")]
pub struct FacetCount {
    pub value: Option<String>,
    pub count: u64,
}

/// Counts over every match (filters applied), not only the hits returned;
/// each list by count, then value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "search/")]
pub struct TicketSearchFacets {
    pub status: Vec<FacetCount>,
    pub ticket_type: Vec<FacetCount>,
    pub assignee: Vec<FacetCount>,
    pub project: Vec<FacetCount>,
    pub label: Vec<FacetCount>,
}

/// The answer of `GET /work/workspaces/:workspace_id/search`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "search/")]
pub struct TicketSearchResponse {
    /// Best first; ties by id.
    pub hits: Vec<TicketSearchHit>,
    pub facets: TicketSearchFacets,
    /// Matches in all.
    pub total: u64,
    /// Doc hits, best first; ties by id.
    pub docs: Vec<DocSearchHit>,
    /// Doc matches in all.
    pub doc_total: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_refuses_unknown_parameters_and_reads_type() {
        let q: SearchTicketsQuery =
            serde_json::from_value(serde_json::json!({ "q": "login", "type": "bug,task" }))
                .unwrap();
        assert_eq!(q.ticket_type.as_deref(), Some("bug,task"));
        assert!(serde_json::from_value::<SearchTicketsQuery>(
            serde_json::json!({ "q": "x", "workspace_id": "w" })
        )
        .is_err());
    }

    /// CMP-8 is additive: an older core's hit reads, and a hit found by its
    /// own text names no comment, not `null`.
    #[test]
    fn a_hit_names_a_comment_only_when_one_found_it() {
        let hit = serde_json::json!({
            "kind": "ticket", "id": "t", "project_id": "p", "key": "WEB-1", "sequence": 1,
            "title": "Login", "title_parts": [], "snippet": [], "status": "open",
            "status_category": "open", "ticket_type": "bug", "priority": "low",
            "assignee_id": null, "updated_at": "2026-12-24T08:00:00Z", "score": 1.0,
            "matched_key": false
        });
        let read: TicketSearchHit = serde_json::from_value(hit.clone()).unwrap();
        assert_eq!(read.comment, None);
        assert_eq!(serde_json::to_value(&read).unwrap(), hit);

        let mut found = hit;
        found["comment"] = serde_json::json!({
            "id": "c", "author_id": "u", "created_at": "2026-12-24T07:00:00Z",
            "visibility": "customer", "from_customer": true,
            "snippet": [{ "text": "Winterverkauf", "hit": true }]
        });
        let read: TicketSearchHit = serde_json::from_value(found.clone()).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), found);
    }
}
