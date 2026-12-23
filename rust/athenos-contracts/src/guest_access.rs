//! A guest's projects (CMP-2): the whole workspace, or only the projects
//! somebody chose for them.
//!
//! **Two kinds of guests.** A guest of the whole workspace is a member of
//! tier `guest`, as before. A *project guest* is no member at all: the
//! server keeps the projects chosen for them, and whoever asks for the
//! workspace's members, lists or resources without naming that case finds
//! nothing. In the permission catalogue both are the same guest
//! (`policy::GUEST_CEILING`); only the reach differs.
//!
//! **Absent, `all` and an empty selection are three things.** An absent
//! `access` says nothing about projects (an owner, an admin, a member; or a
//! core from before CMP-2), [`GuestProjectScope::All`] is the deliberate
//! choice of every project, and [`GuestProjectScope::Selected`] with no id
//! is a guest whose projects are all gone: they see an empty workspace,
//! never all of it. A request never sends an empty selection (400).
//!
//! The TypeScript in `src/generated/workspace/` is generated from these
//! types (see `tests/ts_bindings.rs`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// The most projects one guest may be given by name.
pub const GUEST_PROJECTS_MAX: usize = 200;

/// `details.reason` of the 400 for an invitation of a guest without
/// `access`: the server asks for the choice, it never guesses "all".
pub const GUEST_PROJECTS_REQUIRED_REASON: &str = "guest_projects_required";

/// `details.reason` of the 400 when a chosen project is none of the
/// workspace's, or in its trash.
pub const GUEST_PROJECT_UNKNOWN_REASON: &str = "guest_project_unknown";

/// `details.reason` of the 400 when somebody who is no guest is given
/// projects (their role reads the whole workspace).
pub const GUEST_ROLE_REQUIRED_REASON: &str = "guest_role_required";

/// How much of the workspace a guest reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "workspace/")]
pub enum GuestProjectScope {
    /// Every project of the workspace, the ones made later too.
    All,
    /// Only the projects named.
    Selected,
}

/// A guest's projects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "workspace/")]
pub struct GuestAccess {
    pub scope: GuestProjectScope,
    /// With `selected`: the projects, at most [`GUEST_PROJECTS_MAX`], each
    /// once, sorted by id in an answer. In a request at least one; in an
    /// answer none is left when every chosen project was purged. Empty with
    /// `all`.
    #[serde(default)]
    pub project_ids: Vec<String>,
}

impl GuestAccess {
    /// Every project.
    pub fn all() -> Self {
        Self {
            scope: GuestProjectScope::All,
            project_ids: Vec::new(),
        }
    }

    /// Only these projects.
    pub fn selected(project_ids: Vec<String>) -> Self {
        Self {
            scope: GuestProjectScope::Selected,
            project_ids,
        }
    }
}

/// `PUT /workspaces/:id/members/:user_id/projects`: which projects a guest
/// reaches. Who may change a member's role may do this; 400
/// ([`GUEST_ROLE_REQUIRED_REASON`]) for somebody who is no guest.
///
/// From `all` to `selected` the person leaves the workspace's teams, their
/// favourites go, and they no longer watch tickets outside the chosen
/// projects. The answer is the person's `WorkspaceMemberResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "workspace/")]
pub struct SetGuestAccessRequest {
    pub access: GuestAccess,
    /// What the page started from (`WorkspaceMemberResponse.access`). When
    /// it is no longer so, nothing changes and the answer is 409.
    pub expected: GuestAccess,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_access_is_a_scope_with_its_projects() {
        assert_eq!(
            serde_json::to_value(GuestAccess::selected(vec!["p".to_string()])).expect("json"),
            json!({ "scope": "selected", "project_ids": ["p"] })
        );
        assert_eq!(
            serde_json::from_value::<GuestAccess>(json!({ "scope": "all" })).expect("all"),
            GuestAccess::all()
        );
    }

    #[test]
    fn an_access_without_a_scope_or_with_another_key_is_refused() {
        // An empty selection must never be read as "all".
        assert!(serde_json::from_value::<GuestAccess>(json!({ "project_ids": [] })).is_err());
        assert!(
            serde_json::from_value::<GuestAccess>(json!({ "scope": "all", "projects": [] }))
                .is_err()
        );
        assert!(serde_json::from_value::<SetGuestAccessRequest>(
            json!({ "access": { "scope": "all" } })
        )
        .is_err());
    }
}
