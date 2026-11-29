//! Shared views contracts (G-081): named ticket views a team or the whole
//! workspace keeps. The gateway parses request bodies with these types
//! before forwarding; the TypeScript in `src/generated/shared_views/` is
//! generated from them (see `tests/ts_bindings.rs`). Request bodies refuse
//! unknown fields.
//!
//! Every response is wrapped as `{ "data": … }`. Ids and timestamps travel
//! as strings (UUID, RFC 3339).
//!
//! A view stores a question, never an answer: the filters as the Tickets
//! page writes them into its URL (`filters`), the layout, the order and
//! the schema version. Opening a view runs the ordinary ticket reads with
//! the reader's own rights, so a view can never show a ticket its reader
//! may not read. A personal view stays where it was (the user's settings).
//!
//! Server rules: a name of 1 to [`SHARED_VIEW_MAX_NAME_CHARS`] characters
//! on one line, unique per place (the workspace's views, or one team's)
//! ignoring case; `filters` in the shape of [`SharedViewFilters`], checked
//! by [`validate_shared_view_filters`]; at most
//! [`SHARED_VIEWS_PER_WORKSPACE`] views per workspace, the teams' included.
//! A view of a team goes with the team, a view of a project with the
//! project.
//!
//! Permissions (`crate::policy`): every member reads the workspace's
//! views; a team's views are read by its members and by whoever may write
//! them. `view.share.workspace` (owners and admins) writes the
//! workspace's, `view.share.team` a team's: its members above the guest
//! tier, and whoever manages teams. A non-member, or an id of another
//! workspace, answers 403.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::Patch;

/// Shared views of one workspace, its teams' included.
pub const SHARED_VIEWS_PER_WORKSPACE: usize = 100;
/// A view's name, after trimming: it has to fit a row of the side bar.
pub const SHARED_VIEW_MAX_NAME_CHARS: usize = 48;
/// The filters of one view as JSON, in UTF-8 bytes.
pub const SHARED_VIEW_FILTERS_MAX_BYTES: usize = 8 * 1024;
/// Filter keys of one view.
pub const SHARED_VIEW_MAX_FILTER_KEYS: usize = 32;
/// A filter key: a lower-case letter, then letters, digits and `_`.
pub const SHARED_VIEW_MAX_KEY_CHARS: usize = 32;
/// Values of one filter key.
pub const SHARED_VIEW_MAX_VALUES: usize = 50;
/// The order of a view, as the list stores it (`key:dir`,
/// `field:<key>:dir`).
pub const SHARED_VIEW_MAX_SORT_CHARS: usize = 140;
/// The shape of `filters` this contract describes. A request names it; a
/// number the server does not know is a `400`.
pub const SHARED_VIEW_SCHEMA_VERSION: u32 = 1;

/// `409` reason of a create past [`SHARED_VIEWS_PER_WORKSPACE`]
/// (`details.limit`).
pub const SHARED_VIEW_LIMIT_REASON: &str = "shared_view_limit";
/// `409` reason of a name its place already has.
pub const SHARED_VIEW_NAME_TAKEN_REASON: &str = "shared_view_name_taken";

/// Whose view it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "shared_views/")]
pub enum SharedViewScope {
    /// One team's: `team_id` names it.
    Team,
    /// The whole workspace's.
    Workspace,
}

impl SharedViewScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            SharedViewScope::Team => "team",
            SharedViewScope::Workspace => "workspace",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "team" => Some(SharedViewScope::Team),
            "workspace" => Some(SharedViewScope::Workspace),
            _ => None,
        }
    }
}

/// How the Tickets page shows the view.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "shared_views/")]
pub enum SharedViewLayout {
    #[default]
    List,
    Kanban,
    Table,
}

impl SharedViewLayout {
    pub const fn as_str(self) -> &'static str {
        match self {
            SharedViewLayout::List => "list",
            SharedViewLayout::Kanban => "kanban",
            SharedViewLayout::Table => "table",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "list" => Some(SharedViewLayout::List),
            "kanban" => Some(SharedViewLayout::Kanban),
            "table" => Some(SharedViewLayout::Table),
            _ => None,
        }
    }
}

/// One filter's value: a text, or several (schema version 1 takes both
/// from the start, so filters with several values need no conversion).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(untagged)]
#[ts(export_to = "shared_views/")]
pub enum SharedViewFilterValue {
    One(String),
    Many(Vec<String>),
}

impl SharedViewFilterValue {
    fn texts(&self) -> &[String] {
        match self {
            SharedViewFilterValue::One(text) => std::slice::from_ref(text),
            SharedViewFilterValue::Many(texts) => texts,
        }
    }
}

/// The filters of a view: the Tickets page's URL keys (`status`,
/// `assignee`, `q`, `group`, …) with their values. The server checks the
/// shape ([`validate_shared_view_filters`]), the page reads each value
/// against its own vocabulary and drops what it does not know.
pub type SharedViewFilters = BTreeMap<String, SharedViewFilterValue>;

/// Why `filters` was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedViewFilterError {
    TooManyKeys,
    Key,
    NoValue,
    TooManyValues,
    Text,
    TooLarge,
}

impl SharedViewFilterError {
    /// The refusal in words, for the `400`.
    pub const fn message(self) -> &'static str {
        match self {
            SharedViewFilterError::TooManyKeys => "filters hold at most 32 keys",
            SharedViewFilterError::Key => {
                "a filter key is a lower-case letter followed by at most 31 letters, digits or '_'"
            }
            SharedViewFilterError::NoValue => "a filter value must not be empty",
            SharedViewFilterError::TooManyValues => "a filter holds at most 50 values",
            SharedViewFilterError::Text => "a filter value must not hold control characters",
            SharedViewFilterError::TooLarge => "filters must not exceed 8 KiB as JSON",
        }
    }
}

fn is_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && key.len() <= SHARED_VIEW_MAX_KEY_CHARS
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The shape of `filters` (schema version 1): at most
/// [`SHARED_VIEW_MAX_FILTER_KEYS`] keys, each a lower-case name; each
/// value one non-empty text or 1 to [`SHARED_VIEW_MAX_VALUES`] of them,
/// without control characters; the whole at most
/// [`SHARED_VIEW_FILTERS_MAX_BYTES`] as JSON.
pub fn validate_shared_view_filters(
    filters: &SharedViewFilters,
) -> Result<(), SharedViewFilterError> {
    if filters.len() > SHARED_VIEW_MAX_FILTER_KEYS {
        return Err(SharedViewFilterError::TooManyKeys);
    }
    // The bytes first: nothing below walks more than the limit holds.
    let bytes = serde_json::to_vec(filters).map_or(usize::MAX, |json| json.len());
    if bytes > SHARED_VIEW_FILTERS_MAX_BYTES {
        return Err(SharedViewFilterError::TooLarge);
    }
    for (key, value) in filters {
        if !is_key(key) {
            return Err(SharedViewFilterError::Key);
        }
        let texts = value.texts();
        if texts.is_empty() {
            return Err(SharedViewFilterError::NoValue);
        }
        if texts.len() > SHARED_VIEW_MAX_VALUES {
            return Err(SharedViewFilterError::TooManyValues);
        }
        for text in texts {
            if text.is_empty() {
                return Err(SharedViewFilterError::NoValue);
            }
            if text.chars().any(char::is_control) {
                return Err(SharedViewFilterError::Text);
            }
        }
    }
    Ok(())
}

/// Whether `sort` is an order as the list stores it: `key:asc|desc`, or
/// `field:<key>:asc|desc` for a custom field; each key a lower-case name of
/// at most 64 characters.
pub fn is_shared_view_sort(sort: &str) -> bool {
    fn name(part: &str) -> bool {
        let mut chars = part.chars();
        chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && part.len() <= 64
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    }
    let parts: Vec<&str> = sort.split(':').collect();
    let dir = |d: &str| d == "asc" || d == "desc";
    match parts.as_slice() {
        ["field", key, d] => name(key) && dir(d),
        [key, d] => *key != "field" && name(key) && dir(d),
        _ => false,
    }
}

/// A team as a view names it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "shared_views/")]
pub struct SharedViewTeam {
    pub id: String,
    pub name: String,
}

/// A shared view.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "shared_views/")]
pub struct SharedViewResponse {
    pub id: String,
    pub workspace_id: String,
    pub scope: SharedViewScope,
    /// The team of a team's view; `None` for the workspace's.
    pub team_id: Option<String>,
    /// Its name, for the list's headings; `None` for the workspace's.
    pub team_name: Option<String>,
    /// The project whose Tickets tab shows the view; `None`: the
    /// workspace's Tickets page.
    pub project_id: Option<String>,
    pub name: String,
    pub filters: SharedViewFilters,
    pub layout: SharedViewLayout,
    /// The order (`key:dir`, `field:<key>:dir`); `None`: the reader's own.
    pub sort: Option<String>,
    /// The shape of `filters` ([`SHARED_VIEW_SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// Rises with every write: an edit names the one it was made from.
    pub version: i64,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
    /// Whether the caller may rename, change or delete it.
    pub can_edit: bool,
}

/// `GET /work/workspaces/:id/shared-views`: every view the caller reads,
/// the workspace's first, then by name.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "shared_views/")]
pub struct SharedViewListResponse {
    pub views: Vec<SharedViewResponse>,
    /// What `limit` is compared with. The views the caller reads; for a
    /// caller who may add a view, the count of a full workspace once it is
    /// full. So `total >= limit` says "full" to whoever could add one, and
    /// nothing else is told of views the caller does not read (how many
    /// other teams keep, when one comes or goes).
    pub total: usize,
    /// [`SHARED_VIEWS_PER_WORKSPACE`].
    pub limit: usize,
    /// Whether the caller may add a view of the workspace.
    pub can_share_workspace: bool,
    /// The teams the caller may add a view to, by name.
    pub shareable_teams: Vec<SharedViewTeam>,
}

/// `POST /work/workspaces/:id/shared-views`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "shared_views/", optional_fields)]
pub struct CreateSharedViewRequest {
    pub name: String,
    pub scope: SharedViewScope,
    /// Required for `team`, refused for `workspace`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    /// A project of the workspace, for a view of its Tickets tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub filters: SharedViewFilters,
    /// Defaults to `list`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<SharedViewLayout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    /// [`SHARED_VIEW_SCHEMA_VERSION`].
    pub schema_version: u32,
}

/// `PATCH /work/shared-views/:id`: the named parts change, on the version
/// the edit was made from. Another version is a `409` `ATH-RES-003` with
/// the view as it is now (`details.current`), and nothing is written. The
/// place of a view (scope, team, project) does not change.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "shared_views/")]
pub struct UpdateSharedViewRequest {
    /// `version` of the view as the client last read it.
    pub expected_version: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub filters: Option<SharedViewFilters>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub layout: Option<SharedViewLayout>,
    /// `null` clears the order.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    #[schema(value_type = Option<String>)]
    pub sort: Patch<String>,
    /// With `filters`: [`SHARED_VIEW_SCHEMA_VERSION`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub schema_version: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn filters(value: serde_json::Value) -> SharedViewFilters {
        serde_json::from_value(value).unwrap_or_default()
    }

    #[test]
    fn filters_take_one_value_or_several() {
        let f = filters(json!({ "status": "open", "label": ["bug", "ui"], "q": "login" }));
        assert_eq!(f.len(), 3);
        assert_eq!(validate_shared_view_filters(&f), Ok(()));
        assert_eq!(
            serde_json::to_value(&f).ok(),
            Some(json!({ "label": ["bug", "ui"], "q": "login", "status": "open" }))
        );
        assert_eq!(
            validate_shared_view_filters(&SharedViewFilters::new()),
            Ok(())
        );
        // Anything but a text or texts is no filter.
        for bad in [
            json!({ "a": 1 }),
            json!({ "a": { "b": "c" } }),
            json!({ "a": [1] }),
        ] {
            assert!(serde_json::from_value::<SharedViewFilters>(bad).is_err());
        }
    }

    #[test]
    fn filters_are_refused_by_shape() {
        use SharedViewFilterError as E;
        let cases = [
            (json!({ "Status": "x" }), E::Key),
            (json!({ "1a": "x" }), E::Key),
            (json!({ "": "x" }), E::Key),
            (json!({ "a-b": "x" }), E::Key),
            (json!({ "a".repeat(33): "x" }), E::Key),
            (json!({ "a": "" }), E::NoValue),
            (json!({ "a": [] }), E::NoValue),
            (json!({ "a": ["x", ""] }), E::NoValue),
            (json!({ "a": "x\ny" }), E::Text),
            (json!({ "a": vec!["x"; 51] }), E::TooManyValues),
            (json!({ "a": "x".repeat(8200) }), E::TooLarge),
        ];
        for (value, expected) in cases {
            assert_eq!(
                validate_shared_view_filters(&filters(value.clone())),
                Err(expected),
                "{value}"
            );
        }
        let many: SharedViewFilters = (0..33)
            .map(|i| (format!("k{i}"), SharedViewFilterValue::One("x".into())))
            .collect();
        assert_eq!(validate_shared_view_filters(&many), Err(E::TooManyKeys));
        // Exactly at the limit is fine: {"a":"…"} is 8 bytes of frame.
        let edge = filters(json!({ "a": "x".repeat(SHARED_VIEW_FILTERS_MAX_BYTES - 8) }));
        assert_eq!(validate_shared_view_filters(&edge), Ok(()));
    }

    #[test]
    fn a_sort_is_a_key_and_a_direction() {
        for good in ["due:asc", "priority:desc", "field:story_points:asc"] {
            assert!(is_shared_view_sort(good), "{good}");
        }
        for bad in [
            "",
            "due",
            "due:up",
            "Due:asc",
            "field:asc",
            "field::asc",
            "field:x:y:asc",
            "due:asc:desc",
            "a b:asc",
        ] {
            assert!(!is_shared_view_sort(bad), "{bad}");
        }
    }

    #[test]
    fn requests_refuse_unknown_fields_and_tell_a_cleared_sort_from_none() {
        let create = json!({
            "name": "Bugs", "scope": "team", "team_id": "t", "filters": { "type": "bug" },
            "schema_version": 1,
        });
        assert!(serde_json::from_value::<CreateSharedViewRequest>(create.clone()).is_ok());
        let mut extra = create;
        extra["owner"] = json!("x");
        assert!(serde_json::from_value::<CreateSharedViewRequest>(extra).is_err());

        let absent: UpdateSharedViewRequest =
            serde_json::from_value(json!({ "expected_version": 3 })).expect("update");
        assert!(absent.sort.is_absent());
        let cleared: UpdateSharedViewRequest =
            serde_json::from_value(json!({ "expected_version": 3, "sort": null })).expect("update");
        assert!(!cleared.sort.is_absent());
        assert!(serde_json::from_value::<UpdateSharedViewRequest>(json!({ "name": "x" })).is_err());
        assert!(serde_json::from_value::<UpdateSharedViewRequest>(
            json!({ "expected_version": 1, "scope": "workspace" })
        )
        .is_err());
    }
}
