//! Favourites contracts (G-089): what a person stars to find it again
//! from the side bar and the command palette. The gateway parses request
//! bodies with these types before forwarding; the TypeScript in
//! `src/generated/favorites/` is generated from them (see
//! `tests/ts_bindings.rs`). Request bodies refuse unknown fields.
//!
//! Every response is wrapped as `{ "data": … }`. Ids and timestamps travel
//! as strings (UUID, RFC 3339).
//!
//! A favourite is one person's, in one workspace: a ticket, a project, a
//! page of the docs, a shared view of the workspace or a team, or one of
//! the person's own saved views (which live in their settings, so its id
//! is the view's own text, not a UUID). Every member keeps their own,
//! guests included.
//!
//! The server filters: a list names only what the person may still read
//! and what is still there (a ticket not in the trash, a page not
//! archived, a team's view only for whoever reads it, a saved view their
//! settings still hold). A favourite goes with its target, with the
//! person's membership and with the workspace.
//!
//! Server rules: at most [`FAVORITES_PER_WORKSPACE`] per person and
//! workspace (`409` with `details.reason` [`FAVORITE_LIMIT_REASON`] and
//! `details.limit`); starring what is a favourite already answers the list
//! as it is; a target that is not the workspace's, or that the person
//! cannot read, is a `404`. New favourites go to the end; the order is
//! the person's (`PUT`). Every write answers the whole list.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// Favourites one person keeps in one workspace.
pub const FAVORITES_PER_WORKSPACE: usize = 50;
/// A saved view's id, as the web makes it (a UUID, or `view-…`): 1 to 64
/// letters, digits, `-` and `_`.
pub const FAVORITE_SAVED_VIEW_ID_MAX_CHARS: usize = 64;
/// `409` reason of a favourite past [`FAVORITES_PER_WORKSPACE`]
/// (`details.limit`).
pub const FAVORITE_LIMIT_REASON: &str = "favorite_limit";

/// What a favourite points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "favorites/")]
pub enum FavoriteKind {
    Ticket,
    Project,
    /// A page of the docs.
    Doc,
    /// A shared view of the workspace or of a team.
    SharedView,
    /// One of the person's own saved views (their settings).
    SavedView,
}

impl FavoriteKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            FavoriteKind::Ticket => "ticket",
            FavoriteKind::Project => "project",
            FavoriteKind::Doc => "doc",
            FavoriteKind::SharedView => "shared_view",
            FavoriteKind::SavedView => "saved_view",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "ticket" => Some(FavoriteKind::Ticket),
            "project" => Some(FavoriteKind::Project),
            "doc" => Some(FavoriteKind::Doc),
            "shared_view" => Some(FavoriteKind::SharedView),
            "saved_view" => Some(FavoriteKind::SavedView),
            _ => None,
        }
    }
}

/// Whether `id` is a saved view's id as a favourite takes it: 1 to
/// [`FAVORITE_SAVED_VIEW_ID_MAX_CHARS`] ASCII letters, digits, `-` and
/// `_`.
pub fn is_saved_view_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= FAVORITE_SAVED_VIEW_ID_MAX_CHARS
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A favourite with what the side bar shows of its target.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "favorites/")]
pub struct FavoriteResponse {
    pub id: String,
    pub kind: FavoriteKind,
    /// The ticket's, project's, page's or shared view's id; a saved
    /// view's own id.
    pub target_id: String,
    /// The ticket's title, the project's name, the page's title, the
    /// view's name, as they are now.
    pub title: String,
    /// A ticket's key (`WEB-12`), a project's key.
    pub key: Option<String>,
    /// A ticket's project, a page's project, a shared view's project.
    pub project_id: Option<String>,
    /// A page's slug: its address.
    pub slug: Option<String>,
    /// A project's colour.
    pub color: Option<String>,
    /// A project's picture (`/work/projects/{id}/picture?v=…`).
    pub picture_url: Option<String>,
    pub created_at: String,
}

/// `GET /work/workspaces/:id/favorites`, and the answer of every write:
/// the caller's favourites there, in their order.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "favorites/")]
pub struct FavoriteListResponse {
    pub favorites: Vec<FavoriteResponse>,
    /// [`FAVORITES_PER_WORKSPACE`].
    pub limit: usize,
}

/// `POST /work/workspaces/:id/favorites`: star a target. A target that is
/// a favourite already answers the list as it is.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "favorites/")]
pub struct CreateFavoriteRequest {
    pub kind: FavoriteKind,
    /// A UUID; for a saved view its own id ([`is_saved_view_id`]).
    pub target_id: String,
}

/// `PUT /work/workspaces/:id/favorites`: the caller's order. The named
/// favourites come first, in this order (each once, at most
/// [`FAVORITES_PER_WORKSPACE`]); the others follow in theirs. An id that
/// is not the caller's is left out.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "favorites/")]
pub struct ReorderFavoritesRequest {
    pub ids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_kind_reads_as_it_is_written() {
        for kind in [
            FavoriteKind::Ticket,
            FavoriteKind::Project,
            FavoriteKind::Doc,
            FavoriteKind::SharedView,
            FavoriteKind::SavedView,
        ] {
            assert_eq!(FavoriteKind::parse(kind.as_str()), Some(kind));
            assert_eq!(
                serde_json::to_value(kind).expect("kind"),
                json!(kind.as_str())
            );
        }
        assert_eq!(FavoriteKind::parse("view"), None);
    }

    #[test]
    fn a_saved_view_id_is_short_and_plain() {
        assert!(is_saved_view_id("0f9c6a52-6c8e-4c39-9b1e-2a4f5d6e7f80"));
        assert!(is_saved_view_id("view-lq2x1z-ab12cd"));
        assert!(is_saved_view_id(&"a".repeat(64)));
        for bad in ["", "a b", "view/1", "ä", "x\n", &"a".repeat(65)] {
            assert!(!is_saved_view_id(bad), "{bad:?}");
        }
    }

    #[test]
    fn requests_refuse_unknown_fields() {
        let ok: CreateFavoriteRequest =
            serde_json::from_value(json!({ "kind": "doc", "target_id": "x" })).expect("create");
        assert_eq!(ok.kind, FavoriteKind::Doc);
        assert!(serde_json::from_value::<CreateFavoriteRequest>(
            json!({ "kind": "doc", "target_id": "x", "position": 1 })
        )
        .is_err());
        assert!(serde_json::from_value::<ReorderFavoritesRequest>(
            json!({ "ids": [], "workspace_id": "x" })
        )
        .is_err());
    }
}
