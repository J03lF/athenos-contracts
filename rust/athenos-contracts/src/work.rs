//! Work contracts: projects, tickets, comments, links, watchers, the inbox,
//! sprints, releases (milestones), labels, work logs and reports.
//!
//! These are the wire types of `/work/*`. The core reads requests and
//! builds responses with them, the gateway parses request bodies with them
//! before forwarding, and the TypeScript in `src/generated/work/` is
//! generated from them (see `tests/ts_bindings.rs`). The domain-to-wire
//! mappers stay in the core.
//!
//! Every response travels in the core's `{ "data": … }` envelope (the label
//! routes excepted); the types here are what sits inside it.
//!
//! Conventions:
//! - Request bodies reject unknown fields, so a field the contract does not
//!   know is a 400 at the edge instead of being dropped on the way.
//! - A PATCH field that can be cleared is a [`Patch`]: absent = unchanged,
//!   `null` = clear, a value = set.
//! - Ids are UUID strings, timestamps RFC 3339 strings, dates `YYYY-MM-DD`.
//! - Status, priority and relation fields in requests are strings the core
//!   parses (it accepts a few legacy spellings and any case); the
//!   TypeScript names the documented vocabulary.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::de::{Deserializer, Error as _};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use ts_rs::TS;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::comment_reactions::CommentReactionSummary;
use crate::edit::{SetOps, TextHash};
use crate::request_forms::CommentVisibility;
use crate::Patch;

// ============================================================
// Vocabulary
// ============================================================

/// The built-in ticket statuses and the legacy `closed` (W4-F): the keys
/// tickets have always carried. A ticket's `status` is a **string** now —
/// the key of one of its workspace's statuses ([`crate::workflow`]), these
/// or one the workspace added — and what it means is its
/// `status_category`. `closed` is legacy: still read (as `done`), never
/// written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum TicketStatus {
    Open,
    InProgress,
    InReview,
    Blocked,
    Done,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum TicketPriority {
    Low,
    Medium,
    High,
    Critical,
}

/// How a project stands: "Im Plan", "Gefährdet", "Blockiert". Since W9-H
/// the tickets decide it (`ProjectStats::health`) unless someone set it by
/// hand ([`ProjectHealthMode::Manual`]).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum ProjectHealth {
    OnTrack,
    AtRisk,
    Blocked,
}

/// Whether a project's health follows its tickets (W9-H): `auto` (every
/// project starts so) or `manual`, set by hand by someone who may edit the
/// project, until someone switches it back.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum ProjectHealthMode {
    #[default]
    Auto,
    Manual,
}

/// Whether a project takes work. An archived project (UX-020) is left out
/// of pickers, lists and counts, and it and everything in it is read-only:
/// a write answers `409` [`PROJECT_ARCHIVED_CODE`]. The one edit it takes
/// is `status: active` (restore); archiving completes its running sprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum ProjectStatus {
    Active,
    Archived,
}

/// The tabs of a project its team may do without (LOOK-16): a project can
/// hide them from its tab bar, for everybody in it alike. The overview, the
/// tickets and the settings are always there, so they have no name here.
/// Ordered as the tab bar shows them; `releases` is the milestones' tab.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum ProjectTab {
    Board,
    Backlog,
    Roadmap,
    Releases,
    Sprints,
    Reports,
    Members,
}

/// The code of the `409` a write into an archived project answers.
pub const PROJECT_ARCHIVED_CODE: &str = "ATH-RES-004";

/// The i18n key a client renders for [`PROJECT_ARCHIVED_CODE`].
pub const PROJECT_ARCHIVED_MESSAGE_KEY: &str = "errors.project_archived";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum SprintStatus {
    Upcoming,
    Active,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum MilestoneStatus {
    Open,
    Released,
}

/// How one ticket relates to another. Reads from the perspective of the
/// ticket that was asked about: `blocks` means *this* ticket blocks the
/// other one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum LinkRelation {
    Blocks,
    BlockedBy,
    Related,
    Duplicates,
    DuplicatedBy,
    ChildOf,
    ParentOf,
}

/// Why an inbox entry reached the reader.
///
/// Ordered by how directly it concerns them: when several apply the
/// strongest wins, because "assigned to you" explains an entry better than
/// "you watch this" even when both are true.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "work/")]
pub enum InboxReason {
    Assigned,
    Reported,
    Watching,
    Mentioned,
    /// The ticket entered a queue whose target role the reader holds
    /// (custom roles C1, [`crate::queues`]).
    Queue,
}

// ============================================================
// Query strings
// ============================================================

/// `GET /work/tickets`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct ListTicketsQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Only this workspace's tickets (403 for a non-member). Project and
    /// ticket keys are unique per workspace only, so a client showing one
    /// workspace should pass it, otherwise two tenants' `WR-1` can sit side
    /// by side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    // The list parameters below (step 3.9) make the answer a
    // `listing::Page`; see `crate::listing`. Lists are comma-separated.
    /// Status keys (`open,in_progress,qa,…`; `done` includes the legacy
    /// `closed`). A key no workspace has matches nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Status categories (`open,in_progress,blocked,done`; W4-F): tickets
    /// whose status means one of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// `me`, `none` (unassigned) or user ids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    /// `me` or user ids: tickets these people reported (B1, W7-P).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reporter: Option<String>,
    /// Ticket ids, at most [`crate::listing::TICKET_LIST_MAX_IDS`]: only
    /// these (B4, W7-P). An id the reader cannot see, or that is gone, is
    /// simply not in the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<String>,
    /// Priorities (`low,medium,high,critical`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    /// Ticket-type keys.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub ticket_type: Option<String>,
    /// Label ids: tickets carrying any of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Project ids: only the tickets of these, among the ones the reader
    /// sees at the place asked for (never beyond it). A project named here
    /// counts when it is archived too, as `project_id` does; an id the
    /// reader does not reach, or that is gone, narrows to nothing and is
    /// not told apart (DND-10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects: Option<String>,
    /// Ticket ids: only the direct subtasks of these (an epic's children).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Sprint ids, `none` (in no sprint), or both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprint: Option<String>,
    /// Release (milestone) ids, `none` (in no release), or both (DND-10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    /// Effective due date before this instant (RFC 3339, exclusive).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_before: Option<String>,
    /// Effective due date at or after this instant (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_after: Option<String>,
    /// `true`: only tickets without an effective due date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_due: Option<bool>,
    /// `true`: `due_before`, `due_after` and `no_due` read the ticket's
    /// **own** due date, not the one it inherits from its sprint (B3,
    /// W7-P; the calendar). The order `sort=due` stays effective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_due: Option<bool>,
    /// Changed at or after this instant (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_since: Option<String>,
    /// Created at or after this instant (RFC 3339; DND-10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_since: Option<String>,
    /// Finished at or after this instant (RFC 3339; DND-10): `resolved_at`,
    /// the rule the dashboard counts the week's finished tickets by. A
    /// ticket reopened since has none, so it is not in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_since: Option<String>,
    /// `true`: only tickets that do not move (PLAN-4): their status means
    /// `blocked`, or at least one ticket they wait for is still open (the
    /// ticket's own `open_blocker_count` is not 0). Says nothing about
    /// finished tickets; `category` leaves those out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<bool>,
    /// `true`: only tickets without story points (PLAN-4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unestimated: Option<bool>,
    /// Text in the key (`WEB-12`), title or description, as a substring;
    /// umlauts and case folded. At most 100 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<crate::listing::TicketSort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<crate::listing::SortOrder>,
    /// `summary` (default) or `full`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<crate::listing::TicketFields>,
    /// Tickets per page, 1–200 (default 50).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// `meta.next_cursor` of the page before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// `true`: `meta.total` counts every match (one more statement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<bool>,
    /// Facets to count (B6, W7-P), comma-separated
    /// [`crate::listing::TicketFacet`] names: `meta.facets` then holds
    /// the counts per value (one more statement for all of them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facets: Option<String>,
    /// Custom-field conditions (CF5): a JSON array of
    /// [`crate::listing::CustomFieldFilter`], at most 10, at most 4000
    /// characters. Needs `workspace_id` or `project_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cf: Option<String>,
    /// The custom field `sort=field` orders by (its key).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_field: Option<String>,
    /// Keys of the custom fields whose values a summary carries
    /// (`TicketSummary.custom_values`), at most 20, comma-separated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cf_keys: Option<String>,
}

impl ListTicketsQuery {
    /// Whether the query asks for a page: any parameter beyond the scope.
    /// Without one, the answer is the whole list (the old call).
    pub fn is_paged(&self) -> bool {
        self.status.is_some()
            || self.category.is_some()
            || self.assignee.is_some()
            || self.reporter.is_some()
            || self.ids.is_some()
            || self.priority.is_some()
            || self.ticket_type.is_some()
            || self.label.is_some()
            || self.projects.is_some()
            || self.parent.is_some()
            || self.sprint.is_some()
            || self.milestone.is_some()
            || self.due_before.is_some()
            || self.due_after.is_some()
            || self.no_due.is_some()
            || self.own_due.is_some()
            || self.updated_since.is_some()
            || self.created_since.is_some()
            || self.resolved_since.is_some()
            || self.blocked.is_some()
            || self.unestimated.is_some()
            || self.q.is_some()
            || self.sort.is_some()
            || self.order.is_some()
            || self.fields.is_some()
            || self.limit.is_some()
            || self.cursor.is_some()
            || self.count.is_some()
            || self.facets.is_some()
            || self.cf.is_some()
            || self.sort_field.is_some()
            || self.cf_keys.is_some()
    }
}

/// `GET /work/projects`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct ListProjectsQuery {
    /// Only this workspace's projects (403 for a non-member).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
}

/// The per-user list `GET /work/activity` (the inbox: [`InboxQuery`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct PerUserListQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// Only this workspace (403 for a non-member).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
}

/// `GET /work/inbox` (W5-A): the per-user list's parameters, `with_digests`
/// for the caller's digests and `with_notices` for their notices beside the
/// entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct InboxQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// Only this workspace (403 for a non-member).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    /// `true`: the answer carries `digests` (one more statement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with_digests: Option<bool>,
    /// `true`: the answer carries `notices` (one more statement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with_notices: Option<bool>,
}

/// The per-user aggregates: `GET /work/stats` and `GET /work/my-tickets`.
/// Without `workspace_id`: every workspace the caller is a member of.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct WorkScopeQuery {
    /// Only this workspace (403 for a non-member).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
}

/// `GET /work/projects/:id/reports`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct ProjectReportQuery {
    /// Draw this sprint's burndown instead of the default one (the running
    /// sprint, else the last completed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprint_id: Option<String>,
}

// ============================================================
// Projects
// ============================================================

/// A project, as every `/work/projects` route returns it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct ProjectResponse {
    pub id: String,
    /// The workspace the project belongs to. `null` for projects created
    /// before projects carried a workspace; those are invisible to
    /// workspace-scoped features (the activity feed, custom field
    /// definitions).
    pub workspace_id: Option<String>,
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    /// Hex colour `#RRGGBB`. When `null` the frontend derives a stable
    /// colour from the key.
    pub color: Option<String>,
    /// The health set by hand; it counts only while `health_mode` is
    /// `manual`. What every view shows is `ProjectStats::health.status`.
    pub health: ProjectHealth,
    /// `auto`: the tickets decide the health; `manual`: `health` does.
    pub health_mode: ProjectHealthMode,
    /// Who set the health by hand (`null` in `auto` mode, or when unknown).
    pub health_set_by: Option<String>,
    /// RFC 3339: when it was set by hand (`null` in `auto` mode).
    pub health_set_at: Option<String>,
    /// 0..1: completion ratio, manually set or derived from tickets.
    pub progress: f32,
    pub lead_id: Option<String>,
    /// The team a new ticket of this project gets when the composer names
    /// none (custom fields CF0, E1). `null`: the creator's only team, if
    /// they are in exactly one.
    pub default_team_id: Option<String>,
    /// Who created the project. With the lead and the workspace's managers,
    /// the people who may edit its settings and overview. `null` for older
    /// projects whose creator the audit trail no longer records.
    pub created_by: Option<String>,
    pub status: ProjectStatus,
    /// Values for the workspace's `applies_to = project` field
    /// definitions, keyed by each definition's stable `key`. Always an
    /// object; `{}` when the workspace defines no project fields.
    #[ts(type = "Record<string, unknown>")]
    pub custom_values: JsonValue,
    /// Rises with every write to the project. Orders answers (a client
    /// drops one older than what it holds); it decides no conflict.
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
    /// The project's picture (PROJ-PIC) as an API path relative to the
    /// gateway's API root, with its version:
    /// `/work/projects/{id}/picture?v={sha256 hex}` (see
    /// [`project_picture_url`]); `null` without one, and from a core older
    /// than the picture. Not a public URL: fetch it with the session's
    /// token. A picture follows the profile picture's rules
    /// ([`crate::user::AVATAR_CONTENT_TYPES`],
    /// [`crate::limits::AVATAR_MAX_BYTES`], the `AVATAR_REASON_*` of a
    /// refusal).
    #[serde(default)]
    pub picture_url: Option<String>,
    /// The tabs this project's tab bar leaves out (LOOK-16), each once and in
    /// the bar's order; empty shows every tab, and so does a core older than
    /// the field. Only the tab goes: what it shows stays, stays reachable by
    /// its address and comes back with it.
    #[serde(default)]
    pub hidden_tabs: Vec<ProjectTab>,
}

/// `picture_url` of `project_id`'s picture with `sha256` (lower-case hex,
/// the whole hash: it is the picture's cache key); the core's SQL writes
/// the same text (`'/work/projects/' || id || '/picture?v=' || sha256`).
/// The gateway's `PUT /work/projects/{id}/picture` (the raw picture) hands
/// it to the core as [`crate::user::UploadAvatarRequest`], and its
/// `GET /work/projects/{id}/picture` reads the core's
/// [`crate::user::AvatarFileResponse`]: the same wire as a profile
/// picture's.
pub fn project_picture_url(project_id: &str, sha256: &str) -> String {
    format!("/work/projects/{project_id}/picture?v={sha256}")
}

/// `POST /work/projects`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CreateProjectRequest {
    pub key: String,
    pub name: String,
    /// Always send this. A project without a workspace records no activity
    /// and gets none of the workspace's custom fields; the field is optional
    /// only so older clients keep working.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Hex colour `#RRGGBB`; overrides the deterministic palette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// `PATCH /work/projects/:id`.
///
/// Only the fields present are applied, so a patch that mentions nothing is
/// rejected rather than treated as "clear everything". `key` is not
/// editable: it prefixes every ticket ever raised in the project.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateProjectRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// `null` clears the description.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub description: Patch<String>,
    /// `#RRGGBB`, or `null` to fall back to the derived palette colour.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub color: Patch<String>,
    /// Sets the health by hand: the project's `health_mode` becomes
    /// `manual`, with who and when (W9-H).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ProjectHealth>")]
    pub health: Option<String>,
    /// `auto` hands the health back to the tickets ("Wieder automatisch");
    /// not together with `health`. `manual` only together with `health`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ProjectHealthMode>")]
    pub health_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ProjectStatus>")]
    pub status: Option<String>,
    /// `null` leaves the project without a lead.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub lead_id: Patch<String>,
    /// A team of the project's workspace; `null`: none.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub default_team_id: Patch<String>,
    /// The tabs the tab bar leaves out, all of them (LOOK-16); `[]` shows
    /// every tab. Order and repeats do not matter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hidden_tabs: Option<Vec<ProjectTab>>,
    /// Per changed field, the value the change is based on (step 3.7). A
    /// field whose stored value differs is a `409` `ATH-RES-003`; the other
    /// fields of the project are not touched either way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<ProjectExpected>,
}

/// The base of a project edit: the values the client saw, per field it
/// changes. Same keys as [`UpdateProjectRequest`]; `null` means "was empty".
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct ProjectExpected {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub description: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub color: Patch<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ProjectHealth>")]
    pub health: Option<String>,
    /// The mode seen. Setting the health by hand or switching back to
    /// `auto` changes the mode, so its base goes with either.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ProjectHealthMode>")]
    pub health_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ProjectStatus>")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub lead_id: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub default_team_id: Patch<String>,
    /// The hidden tabs seen, as the project answered them; `[]`: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hidden_tabs: Option<Vec<ProjectTab>>,
}

/// `PATCH /work/projects/:id/custom-values` and
/// `PATCH /work/tickets/:id/custom-values`.
///
/// With `expected` the write is **partial** (custom fields CF1): only the
/// keys `expected` names are validated and written; a key absent from
/// `custom_values` or `null` there is emptied. A required field cannot be
/// emptied (for a ticket: required at create, or at close once closed),
/// every other field stays writable whatever else is missing, so an
/// existing ticket is never blocked. Without `expected` (stage A) the
/// object is the whole bucket, checked against the fields that apply.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateCustomValuesRequest {
    /// Missing or `null` is treated as `{}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = false, type = "Record<string, unknown>")]
    pub custom_values: Option<JsonValue>,
    /// Per key the client changes, the value it saw (`null`: the key was
    /// empty). With `expected`, only these keys are read and written: a key whose
    /// stored value moved is a `409` `ATH-RES-003` (`field` =
    /// `custom_values.<key>`), and every other key of `custom_values` is
    /// read as context, not as a change, so another person's edit of it
    /// survives. A multi-value key (an array) is merged as a set: what the
    /// client added to its base is added, what it removed is removed.
    /// Without `expected` (stage A) every key that differs is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "Record<string, unknown>")]
    pub expected: Option<JsonValue>,
}

// ============================================================
// Tickets
// ============================================================

/// A ticket, as the ticket routes, the board and `my-tickets` return it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct TicketResponse {
    pub id: String,
    pub project_id: String,
    /// Per-project monotonic counter. Combined with the project's `key` it
    /// produces the human-readable ticket key (e.g. `WEB-128`).
    pub sequence: i64,
    pub title: String,
    pub description: String,
    /// A ticket-type key of the workspace (`task`, `bug`, `feature`,
    /// `support`, `epic` or one the workspace added).
    pub ticket_type: String,
    /// The key of one of the workspace's statuses (W4-F): a built-in one
    /// (`open`, `in_progress`, `in_review`, `blocked`, `done`, the strings
    /// they always were), one the workspace added, or the legacy `closed`.
    pub status: String,
    /// What the status means: `open`, `in_progress`, `blocked` or `done`
    /// (legacy `closed` is `done`). Derived by the server in every read.
    #[serde(default)]
    #[ts(optional, as = "Option<crate::workflow::StatusCategory>")]
    pub status_category: crate::workflow::StatusCategory,
    pub priority: TicketPriority,
    pub assignee_id: Option<String>,
    pub reporter_id: String,
    pub sla_policy_id: Option<String>,
    /// Set when this ticket is a subtask. The subtask tree is built from
    /// this field, not from the link table, so a subtask has exactly one
    /// parent by construction and the server rejects cycles.
    pub parent_ticket_id: Option<String>,
    pub sprint_id: Option<String>,
    pub milestone_id: Option<String>,
    /// The team the ticket belongs to (custom fields CF0, E1); a team of
    /// the workspace, across projects. Its fields follow it.
    pub team_id: Option<String>,
    /// Fields hung onto this ticket alone ("+ Feld"), by definition id.
    pub adhoc_field_ids: Vec<String>,
    /// Planning estimate, 0..1000.
    pub story_points: Option<i32>,
    pub triage_category: Option<String>,
    pub triage_reason: Option<String>,
    pub triaged_at: Option<String>,
    pub first_response_at: Option<String>,
    pub resolved_at: Option<String>,
    pub due_date: Option<String>,
    /// When work on the ticket is planned to begin (W7-R, the roadmap):
    /// RFC 3339, like `due_date`. `null` when it has none; absent from an
    /// older core.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub start_date: Option<String>,
    pub sla_breached: bool,
    /// Custom field values keyed by `FieldDefinition.key`. Validated against
    /// the workspace's definitions before persistence; unknown keys are
    /// dropped. Always an object, `{}` when empty.
    #[ts(type = "Record<string, unknown>")]
    pub custom_values: JsonValue,
    /// Position within the board column, ordered inside (project, status).
    /// `null` for tickets written before ranking existed: sort a column by
    /// this value and place the nulls last, newest first.
    pub board_rank: Option<i64>,
    /// Who had the ticket when it last entered a queue (custom roles C1):
    /// "Zurückschicken" returns it to them. `null` when it never entered
    /// one, or entered unassigned.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub handoff_from: Option<String>,
    /// Who moved the ticket into its status (W4-G, the four-eyes rule
    /// `not_entered_by`): its reporter for a new ticket, `null` when nobody
    /// moved it since W4-G.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub status_entered_by: Option<String>,
    /// The deadline the ticket has: its own due date, else its running or
    /// planned sprint's end (`listing::EffectiveDue`). Computed by the
    /// server in every read; `null` without either.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub effective_due: Option<crate::listing::EffectiveDue>,
    /// Its attachments and its comments', not counting the trash (W4-B).
    #[serde(default)]
    #[ts(optional, as = "Option<u32>")]
    pub attachment_count: u32,
    /// How many tickets it is still `blocked_by` (G-052): linked so, not in
    /// the trash and not in a `done` category. Computed by the server in
    /// every read; a hint for a mark and a question before a move, never a
    /// lock. Absent from an older core (read as `0`).
    #[serde(default)]
    #[ts(optional, as = "Option<u32>")]
    pub open_blocker_count: u32,
    /// Rises with every write to the ticket (also a background job's).
    /// Orders answers: a client drops one older than what it holds. It
    /// decides no conflict; `expected` does.
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// `POST /work/tickets`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CreateTicketRequest {
    pub project_id: String,
    pub title: String,
    pub description: String,
    /// `low`, `medium`, `high` or `critical`.
    pub priority: String,
    /// A live ticket-type key of the project's workspace. Absent = the
    /// workspace's default type. Required custom fields and defaults follow
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticket_type: Option<String>,
    /// Planning estimate. Required when the workspace's `require_estimate`
    /// setting is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_points: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_policy_id: Option<String>,
    /// RFC 3339 timestamp, in the years `PLAN_YEAR_MIN` to
    /// `PLAN_YEAR_MAX`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    /// Makes the new ticket a subtask of this one, in the same request, so a
    /// subtask is never briefly a top-level ticket. The parent must exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_ticket_id: Option<String>,
    /// Custom field values keyed by `FieldDefinition.key`; defaults to `{}`.
    /// Validated against the fields that apply to the new ticket (its team,
    /// type, project and `adhoc_field_ids`): 400 for type mismatches or
    /// missing fields required at create.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "Record<string, unknown>")]
    pub custom_values: Option<JsonValue>,
    /// A team of the workspace. Absent: the project's default team, else
    /// the creator's only team; `null`: no team.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub team_id: Patch<String>,
    /// Active ticket fields to hang onto the new ticket alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub adhoc_field_ids: Option<Vec<String>>,
    /// `true`: before it creates anything, the core scans the title and the
    /// description for secrets, as a check's `fast` phase does, and refuses
    /// a draft with one with `422`
    /// [`crate::ticket_check::SECRETS_FOUND_CODE`]
    /// ([`crate::ticket_check::SecretsFoundDetails`]); the scan's switches
    /// apply (platform flag, workspace, the person's preference), and with
    /// the scan off for the person nothing is scanned. Absent or `false`:
    /// no scan, as before (the backlog's quick add, API clients). The
    /// composer's backstop behind its save gate (P10, E10); after the person
    /// chose to save anyway it sends the create again without it.
    ///
    /// Behind the same capability signal as a check's `phase`
    /// ([`crate::ticket_check::TicketCheckResponse::phases`]): an edge or a
    /// core before P10 refuses the field (`400 ATH-VAL-002`, nothing is
    /// created), and the client then creates without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub check_secrets: Option<bool>,
}

/// Content patch for a ticket: `PATCH /work/tickets/:id`, and the `patch`
/// of a bulk edit.
///
/// Only the keys present are touched. For the nullable fields that matters
/// twice over: **omit** a key to leave it alone, send `null` to clear it.
/// `{ title }` alone does not wipe the due date; `{ due_date: null }` does.
///
/// Status and assignee are deliberately absent: they have their own
/// endpoints because they carry workflow side effects (SLA stamps,
/// notifications) that a content edit should not trigger. Custom values
/// have their own endpoint too, which validates them against the ticket's
/// type.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateTicketRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticket_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<TicketPriority>")]
    pub priority: Option<String>,
    /// RFC 3339 timestamp, or `null` to clear. A new date lies in the
    /// years `PLAN_YEAR_MIN` to `PLAN_YEAR_MAX` (400).
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub due_date: Patch<String>,
    /// The planned start (W7-R), RFC 3339, or `null` to clear. Not after
    /// the due date the ticket has with this patch applied, and in the same
    /// years as a due date (400).
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub start_date: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub story_points: Patch<i32>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub parent_ticket_id: Patch<String>,
    /// The release the ticket ships in; `null` takes it out of any.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub milestone_id: Patch<String>,
    /// A team of the ticket's workspace; `null` takes it out of any. Values
    /// stay; the fields follow the new team (custom fields CF0).
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub team_id: Patch<String>,
    /// Not editable here: the core answers 400 and names the custom-values
    /// endpoint. Declared so the refusal can say so; not part of the
    /// TypeScript.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(skip)]
    pub custom_values: Option<JsonValue>,
}

impl UpdateTicketRequest {
    /// `true` when the patch names no field.
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// The content patch of a ticket edit (`TicketEdit.patch`). The wire type
/// keeps its name, `UpdateTicketRequest`, so clients built against it still
/// compile.
pub type TicketPatch = UpdateTicketRequest;

/// The base of a ticket edit: per field the client changes, the value it
/// saw before the change (step 3.7, `CONFLICTS.md`).
///
/// One shape for every ticket edit endpoint (content patch, status, move,
/// assign, triage, bulk), keyed by the ticket's own field names as
/// `TicketResponse` has them. A key that is absent is not checked; `null`
/// means "was empty". The description is a long text and is expected as
/// the [`TextHash`] of the text the client started from.
///
/// The server checks only fields the request changes. When one of them no
/// longer holds its expected value, nothing is written and the answer is a
/// `409` `ATH-RES-003` naming that field.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct TicketExpected {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<TextHash>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticket_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<TicketPriority>")]
    pub priority: Option<String>,
    /// A status key as the client saw it (legacy `closed` included).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub assignee_id: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub due_date: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub start_date: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub story_points: Patch<i32>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub parent_ticket_id: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub milestone_id: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub team_id: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub sla_policy_id: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub triage_category: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub triage_reason: Patch<String>,
    /// The project the client saw the ticket in: the base of a move to
    /// another project (`POST /work/tickets/:id/project`, bulk `project_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
}

/// A ticket edit: `PATCH /work/tickets/:id` (step 3.7).
///
/// `patch` names the fields to change, `expected` their base. Labels and
/// watchers are sets and change by operations: two people adding labels at
/// once both keep theirs, so they need no base. `watchers` takes only the
/// caller's own id, as `PUT|DELETE …/watchers/me` do.
///
/// Stage A also accepts the old body, the bare [`UpdateTicketRequest`],
/// as an edit without `expected` ([`UpdateTicketBody`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct TicketEdit {
    /// May be left out for an edit of labels or watchers only.
    #[serde(default, skip_serializing_if = "UpdateTicketRequest::is_empty")]
    #[ts(optional, as = "Option<UpdateTicketRequest>")]
    pub patch: TicketPatch,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
    /// Label ids of the ticket's workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub labels: Option<SetOps<String>>,
    /// User ids; only the caller's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub watchers: Option<SetOps<String>>,
}

/// The keys that mark a body as a [`TicketEdit`] rather than the stage-A
/// bare patch. None of them is a field of [`UpdateTicketRequest`].
const TICKET_EDIT_KEYS: [&str; 4] = ["patch", "expected", "labels", "watchers"];

/// The body of `PATCH /work/tickets/:id`: a [`TicketEdit`], or during rollout
/// stage A the bare [`UpdateTicketRequest`] older clients send (an edit
/// without `expected`). Both shapes reject unknown fields; which one a body
/// is follows from its keys. Not exported to TypeScript: clients send a
/// `TicketEdit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum UpdateTicketBody {
    Edit(Box<TicketEdit>),
    Legacy(Box<UpdateTicketRequest>),
}

impl UpdateTicketBody {
    /// The edit either shape asks for.
    pub fn into_edit(self) -> TicketEdit {
        match self {
            Self::Edit(edit) => *edit,
            Self::Legacy(patch) => TicketEdit {
                patch: *patch,
                ..TicketEdit::default()
            },
        }
    }
}

impl<'de> Deserialize<'de> for UpdateTicketBody {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = serde_json::Map::<String, JsonValue>::deserialize(deserializer)?;
        let edit = TICKET_EDIT_KEYS.iter().any(|key| map.contains_key(*key));
        let value = JsonValue::Object(map);
        if edit {
            TicketEdit::deserialize(value).map(|edit| Self::Edit(Box::new(edit)))
        } else {
            UpdateTicketRequest::deserialize(value).map(|patch| Self::Legacy(Box::new(patch)))
        }
        .map_err(D::Error::custom)
    }
}

/// One patch applied to a selection of tickets: `POST /work/tickets/bulk`.
///
/// The same patch shape as a single edit, so a field the one accepts cannot
/// quietly be ignored by the other.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct BulkUpdateTicketsRequest {
    pub ticket_ids: Vec<String>,
    #[serde(default)]
    pub patch: UpdateTicketRequest,
    /// Taken apart from the patch and applied through the status endpoint's
    /// own path: a status change stamps SLA timers and clears a resolution
    /// date, and writing it as a plain field would skip all of that. A
    /// status key of each ticket's workspace (W4-F): a ticket whose
    /// workspace lacks it, or hides it in the ticket's project, lands in
    /// `failed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub status: Option<String>,
    /// The base per ticket, keyed by ticket id: each ticket is checked and
    /// written on its own, so a stale one lands in `conflicts` and the rest
    /// are written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<BTreeMap<String, TicketExpected>>,
    /// The assignee of every ticket; `null` unassigns. Through the assign
    /// endpoint's own path (a member, never a guest; its base is
    /// `expected.<id>.assignee_id`).
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub assignee_id: Patch<String>,
    /// Label operations on every ticket (ids of the tickets' workspace). A
    /// set: no base, no conflict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub labels: Option<SetOps<String>>,
    /// Move every ticket to this project of the same workspace, as
    /// `POST /work/tickets/:id/project` does (base:
    /// `expected.<id>.project_id`). Nothing else may change with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
    /// An owner's or admin's reason to move past a blocking WIP limit
    /// (W4-G, `status_rules`); every other caller is refused as without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub wip_override: Option<crate::status_rules::WipOverride>,
}

/// One custom field set on a selection: `POST /work/tickets/bulk/fields`
/// (CF5, "Feld setzen").
///
/// One statement writes every ticket whose base holds, the way the bulk
/// edit answers: `updated`, `conflicts` (`fields: ["custom_values.<key>"]`)
/// and `failed` (the field does not apply to the ticket, a required field
/// would be emptied, …). The field must be one of the tickets' workspace.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct BulkSetFieldRequest {
    pub ticket_ids: Vec<String>,
    /// The field's key.
    pub key: String,
    /// The new value as `custom_values` holds it; `null` empties the
    /// field. Absent with `ops`.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    #[ts(optional, type = "unknown")]
    pub value: Patch<JsonValue>,
    /// A multiple choice or several people: what to add and remove on
    /// every ticket, as a set (no base needed, no conflict).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ops: Option<SetOps<String>>,
    /// Per ticket id, the value the client saw (`null`: empty). A ticket
    /// whose value moved since is a conflict and keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "Record<string, unknown>")]
    pub expected: Option<BTreeMap<String, JsonValue>>,
}

/// Why one ticket in a bulk edit did not move.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct BulkUpdateFailure {
    pub ticket_id: String,
    /// The error code the single edit would have answered
    /// (`ATH-RES-001`, `ATH-AUTH-002`, `ATH-VAL-001`, …).
    pub code: String,
    pub message: String,
    /// The `details.reason` the single edit would have answered (W4-K):
    /// an approval (`approval_not_allowed`, `approval_four_eyes`,
    /// `approval_target_not_allowed`), a blocking WIP limit
    /// (`wip_limit_reached`), a status the ticket's workspace or project
    /// does not take (`status_unknown`, `status_archived`,
    /// `status_hidden`), … Absent when the refusal names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
    /// The rest of that refusal's `details` (`status`, `to`, `limit`,
    /// `current`, `scope`, `place`, `assignee_id`, `fields`, …), without
    /// `reason`. Only a client error carries any; absent when empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "Record<string, unknown>")]
    pub details: Option<JsonValue>,
}

impl BulkUpdateFailure {
    /// The failure of `ticket_id` from a refusal's code, sentence and
    /// `details` (a 4xx's; a server error passes `None`): `reason` taken
    /// out of the details when it is a string, the rest kept when there is
    /// any.
    pub fn from_refusal(
        ticket_id: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
        details: Option<&JsonValue>,
    ) -> Self {
        let mut rest = details.and_then(JsonValue::as_object).cloned();
        let reason = rest.as_mut().and_then(|map| match map.remove("reason") {
            Some(JsonValue::String(reason)) => Some(reason),
            Some(other) => {
                map.insert("reason".to_string(), other);
                None
            }
            None => None,
        });
        Self {
            ticket_id: ticket_id.into(),
            code: code.into(),
            message: message.into(),
            reason,
            details: rest.filter(|map| !map.is_empty()).map(JsonValue::Object),
        }
    }
}

/// One ticket of a bulk edit whose base no longer held: nothing of it was
/// written. `fields` as in the `409` of a single edit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct BulkUpdateConflict {
    pub ticket_id: String,
    pub fields: Vec<String>,
}

/// What a bulk edit did, per ticket.
///
/// Deliberately not all-or-nothing: a selection of fifty where one has been
/// deleted under the user moves the other forty-nine and names the one that
/// did not. `updated` replaces what the client holds, `conflicts` are the
/// tickets someone else changed in the meantime (re-read and decide),
/// `failed` is what to tell the user about. Always HTTP 200.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct BulkUpdateTicketsResponse {
    pub updated: Vec<TicketResponse>,
    pub conflicts: Vec<BulkUpdateConflict>,
    pub failed: Vec<BulkUpdateFailure>,
    /// For a move to another project: per moved ticket its keys and what
    /// was cleared (the moved tickets are in `updated` too).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<TicketProjectMove>>")]
    pub moved: Vec<TicketProjectMove>,
    /// What WIP limits warn about (W4-G), per ticket. A ticket a blocking
    /// limit, an approval rule or a missing right refused is in `failed`
    /// (`ATH-RES-002`, the reason in the message).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::status_rules::TicketWarning>>")]
    pub warnings: Vec<crate::status_rules::TicketWarning>,
}

/// `POST /work/tickets/:id/project`: move a ticket to another project of
/// the same workspace (UX-008).
///
/// It needs `ticket.edit` on the ticket and `ticket.create` in the target.
/// The ticket gets the target's next number; its old key keeps finding it
/// (a key lookup, the search). Comments, history, watchers, links, labels,
/// the assignee, the parent and the subtasks stay. Sprint and release
/// belong to the old project and are cleared (`cleared` names them).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct MoveTicketProjectRequest {
    pub project_id: String,
    /// The base: `project_id` as the client saw it. Another move in the
    /// meantime is a `409` `ATH-RES-003` naming `project_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
}

/// What a move to another project did.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct TicketProjectMove {
    pub ticket_id: String,
    /// `WEB-12`: the key before the move; it still finds the ticket.
    pub previous_key: String,
    /// `APP-3`: the key now.
    pub key: String,
    /// The fields the move cleared because they belong to the old project:
    /// `sprint_id`, `milestone_id`.
    pub cleared: Vec<String>,
}

/// The answer of `POST /work/tickets/:id/project`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct MoveTicketProjectResponse {
    pub ticket: TicketResponse,
    pub moved: TicketProjectMove,
}

/// What a ticket delete took with it. `DELETE /work/tickets/:id` moves the
/// ticket and its subtasks to the workspace's trash (N-19, see
/// [`TICKET_TRASH_RETENTION_DAYS`]); an older core deleted them for good.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct DeletedTicketResponse {
    pub id: String,
    /// Subtasks moved along with the ticket, at any depth.
    pub subtasks: usize,
    /// When the core removes the ticket for good: the delete plus
    /// [`TICKET_TRASH_RETENTION_DAYS`]. `null` from an older core, absent
    /// from one older still.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub purge_after: Option<DateTime<Utc>>,
}

/// Several tickets to the trash at once: `POST /work/tickets/bulk/delete`
/// (DND-17), 1 to 200 of them.
///
/// Each one as `DELETE /work/tickets/:id` would: the same right per ticket,
/// its subtasks along, back from the trash like any other.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct BulkDeleteTicketsRequest {
    pub ticket_ids: Vec<String>,
}

/// What a bulk delete did, per ticket. Always HTTP 200, unless not one of
/// the tickets is the caller's to delete.
///
/// Every ticket asked for that is not in `failed` is in the trash: named in
/// `deleted`, or gone along with a ticket above it that is.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct BulkDeleteTicketsResponse {
    /// The tickets deleted on their own, each a row of the trash.
    pub deleted: Vec<DeletedTicketResponse>,
    /// The ones still there, with the refusal of their single delete.
    pub failed: Vec<BulkUpdateFailure>,
}

// ============================================================
// Ticket trash (N-19)
// ============================================================
//
// Deleting a ticket moves it, with its subtasks, to its workspace's trash.
// Nothing reads it there but the trash itself: lists, counts, search, key
// lookups and the inbox leave it out, every per-ticket route refuses it
// exactly like an id nobody has (the core's `403`, no existence oracle),
// and the change feed reports it as `deleted` (`crate::ticket_changes`). The
// workspace's owners and admins (`ticket.restore`, `ticket.purge`) list the
// trash, restore a ticket from it, or remove one for good at once; after
// [`TICKET_TRASH_RETENTION_DAYS`] the core removes it for good by itself.
// A trashed ticket keeps its number, so a restore never collides.
//
// - `GET /work/workspaces/:workspace_id/ticket-trash` ([`TicketTrashQuery`])
//   answers a [`TicketTrashPage`] of [`TrashedTicketResponse`] rows: the
//   tickets deleted on their own (roots), newest deletion first.
// - `POST /work/tickets/:id/restore` brings a root back with the subtasks
//   deleted with it ([`RestoredTicketResponse`]).
// - `POST /work/tickets/:id/purge` removes a root and its subtasks for good
//   ([`PurgedTicketResponse`]).
//
// Both writes take a root only; anything else is a `409` with
// `details.reason` [`TICKET_NOT_IN_TRASH_REASON`],
// [`TICKET_NOT_TRASH_ROOT_REASON`] or (restore)
// [`TICKET_PARENT_IN_TRASH_REASON`]. An archived project is read-only, its
// trash included: a restore or a purge there is the `409`
// [`PROJECT_ARCHIVED_CODE`] (the purge after the retention still runs).

/// Days a deleted ticket stays in its workspace's trash before the core
/// removes it for good (N-19). The one place the number lives: the core's
/// purge and `purge_after` read it, the web's texts read the generated
/// `work/ticket-trash-constants.ts`.
pub const TICKET_TRASH_RETENTION_DAYS: i64 = 30;

/// `409` reason (`details.reason`): the ticket is not in the trash.
pub const TICKET_NOT_IN_TRASH_REASON: &str = "not_in_trash";
/// `409` reason: the ticket is in the trash as a subtask of another
/// deleted ticket; restore or purge that one.
pub const TICKET_NOT_TRASH_ROOT_REASON: &str = "not_trash_root";
/// `409` reason of a restore: the ticket's parent is in the trash itself
/// (deleted on its own); restore the parent first.
pub const TICKET_PARENT_IN_TRASH_REASON: &str = "parent_in_trash";

/// `GET /work/workspaces/:workspace_id/ticket-trash`: one page of the
/// trash, newest deletion first.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct TicketTrashQuery {
    /// Rows per page: 1 to [`crate::listing::TICKET_PAGE_MAX_LIMIT`]
    /// (more is clamped), default
    /// [`crate::listing::TICKET_PAGE_DEFAULT_LIMIT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// The `meta.next_cursor` of the page before; opaque, at most
    /// [`crate::listing::TICKET_CURSOR_MAX_CHARS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// A ticket in its workspace's trash: a row of
/// `GET /work/workspaces/:workspace_id/ticket-trash`. Only tickets deleted
/// on their own are rows; the subtasks they took along are `subtasks`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TrashedTicketResponse {
    pub id: String,
    /// `WEB-12`: the ticket keeps its number in the trash.
    pub key: String,
    pub title: String,
    pub project_id: String,
    pub project_key: String,
    pub project_name: String,
    pub deleted_at: DateTime<Utc>,
    /// Who deleted it; `null` when that is not known.
    #[schema(value_type = Option<String>)]
    pub deleted_by: Option<Uuid>,
    /// Their name; `null` when that is not known.
    pub deleted_by_name: Option<String>,
    /// When the core removes it for good: `deleted_at` plus
    /// [`TICKET_TRASH_RETENTION_DAYS`].
    pub purge_after: DateTime<Utc>,
    /// Subtasks deleted along with it, at any depth; a restore brings them
    /// back too.
    pub subtasks: i64,
}

/// The answer of `GET /work/workspaces/:workspace_id/ticket-trash`: the page
/// itself (`{ "data": [...], "meta": { "next_cursor", "limit" } }`), like
/// the paged ticket list, with no envelope around it.
pub type TicketTrashPage = crate::listing::Page<TrashedTicketResponse>;

/// The answer of `POST /work/tickets/:id/restore`: the ticket back at a new
/// version (the change feed reports it as an ordinary change), with the
/// subtasks deleted along with it. A sprint completed in the meantime is
/// cleared; WIP limits are not applied to a restore.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct RestoredTicketResponse {
    #[schema(value_type = Object)]
    pub ticket: TicketResponse,
    /// Subtasks restored with it, at any depth.
    pub subtasks: i64,
}

/// The answer of `POST /work/tickets/:id/purge`: the ticket removed from
/// the trash for good, with its subtasks, comments and attachments. Its own
/// type rather than [`DeletedTicketResponse`]: nothing brings it back, so
/// there is no `purge_after` to report.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct PurgedTicketResponse {
    pub id: String,
    /// Subtasks removed for good with it, at any depth.
    pub subtasks: i64,
}

// ============================================================
// Project trash (G-047)
// ============================================================
//
// Deleting a project moves it, with its live tickets, to its workspace's
// trash, for the ticket trash's retention ([`TICKET_TRASH_RETENTION_DAYS`],
// no period of its own). Nothing reads it there but the trash: the project
// lists, the side bar, pickers, counts, the calendar, the roadmap,
// favourites and every per-project route leave it out (a route refuses it
// like an id nobody has, `404`), and its tickets are in the trash with it
// (the change feed reports them `deleted`, `crate::ticket_changes`). They
// are no rows of the ticket trash: the project's row stands for them, and
// a ticket of a trashed project is neither listed there nor restored on
// its own. A project keeps its key in the trash, so a new project cannot
// take it and a restore never collides.
//
// - `DELETE /work/projects/:id` (`project.delete`: the workspace's owners
//   and admins, an archived project too) answers a
//   [`DeletedProjectResponse`].
// - `GET /work/workspaces/:workspace_id/project-trash` (`ticket.restore`)
//   answers `{ "data": [TrashedProjectResponse] }`, newest deletion first,
//   at most [`PROJECT_TRASH_LIST_MAX`] rows.
// - `POST /work/projects/:id/restore` (`ticket.restore`) brings the project
//   back with the tickets that went with it ([`RestoredProjectResponse`]);
//   tickets deleted on their own before stay in the ticket trash.
// - `POST /work/projects/:id/purge` (`ticket.purge`) removes it for good
//   with everything that hangs off it: its tickets (also those in the
//   ticket trash), sprints, releases, picture, queues, rules and views
//   ([`PurgedProjectResponse`]). After the retention the core does so by
//   itself.
//
// A restore or purge of a project that is not in the trash is a `409` with
// `details.reason` [`TICKET_NOT_IN_TRASH_REASON`].

/// The most rows `GET /work/workspaces/:workspace_id/project-trash`
/// answers: the newest deletions. Projects are few, and the retention
/// empties the trash.
pub const PROJECT_TRASH_LIST_MAX: usize = 200;

/// The answer of `DELETE /work/projects/:id`: the project is in the
/// workspace's trash now, with its tickets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct DeletedProjectResponse {
    pub id: String,
    /// The live tickets that went into the trash with it.
    pub tickets: i64,
    pub deleted_at: DateTime<Utc>,
    /// When the core removes it for good: `deleted_at` plus
    /// [`TICKET_TRASH_RETENTION_DAYS`].
    pub purge_after: DateTime<Utc>,
}

/// A project in its workspace's trash: a row of
/// `GET /work/workspaces/:workspace_id/project-trash`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TrashedProjectResponse {
    pub id: String,
    /// `WEB`: the project keeps its key in the trash.
    pub key: String,
    pub name: String,
    /// Hex colour `#RRGGBB`, as on the project; `null`: derived from the key.
    pub color: Option<String>,
    /// It was archived when it went into the trash, and comes back so.
    pub archived: bool,
    pub deleted_at: DateTime<Utc>,
    /// Who deleted it; `null` when that is not known.
    #[schema(value_type = Option<String>)]
    pub deleted_by: Option<Uuid>,
    /// Their name; `null` when that is not known.
    pub deleted_by_name: Option<String>,
    /// When the core removes it for good: `deleted_at` plus
    /// [`TICKET_TRASH_RETENTION_DAYS`].
    pub purge_after: DateTime<Utc>,
    /// The tickets that went into the trash with it; a restore brings them
    /// back.
    pub tickets: i64,
}

/// The answer of `POST /work/projects/:id/restore`: the project back at a
/// new version, with the tickets that went into the trash with it (each at
/// a new version, so the change feed reports them as ordinary changes). A
/// sprint completed in the meantime is cleared from its tickets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct RestoredProjectResponse {
    #[schema(value_type = Object)]
    pub project: ProjectResponse,
    /// The tickets restored with it.
    pub tickets: i64,
}

/// The answer of `POST /work/projects/:id/purge`: the project removed for
/// good, with everything that hung off it. There is no undo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct PurgedProjectResponse {
    pub id: String,
    /// The tickets removed for good with it, those of the ticket trash
    /// included.
    pub tickets: i64,
}

/// `PATCH /work/tickets/:id/status`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateTicketStatusRequest {
    /// A status key of the ticket's workspace (W4-F): live (not archived)
    /// and not hidden in the ticket's project, else `400` with
    /// `details.reason` `status_unknown`, `status_archived` or
    /// `status_hidden`. Older spellings still work (`prog`, `review`;
    /// `closed` and `resolved` set `done`).
    pub status: String,
    /// The base of the change (step 3.7): for `status`, the status the
    /// client saw. See [`TicketExpected`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
    /// An owner's or admin's reason to move past a blocking WIP limit
    /// (W4-G). The status rules are `status_rules`: an approval refused is
    /// `409` `approval_*`, a blocking limit `409` `wip_limit_reached`; the
    /// answer carries `warnings` when a limit warns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub wip_override: Option<crate::status_rules::WipOverride>,
}

/// A board drag: `PATCH /work/tickets/:id/move`.
///
/// Status and position travel together because that is what the gesture
/// means; splitting them would let a column change persist while the
/// position failed, leaving the card visibly in the wrong place.
///
/// The place is named by the cards shown directly above and below it
/// (`after`, `before`): a board shows a part of the project (a sprint, a
/// filter, the pages it has read, several projects), so a number counted
/// in what it shows means another place in the whole column (DND-1). Both
/// may be named, and either alone at an end of the column; the one above
/// decides while it is there. A neighbour that is gone, or that the caller
/// cannot read, is passed over without a word. With neither (nothing else
/// shown in the column, a finished column, which is ordered by when work
/// finished) the ticket keeps the place it has in the project's order.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct MoveTicketRequest {
    /// Target column. Same vocabulary as `UpdateTicketStatusRequest.status`.
    pub status: String,
    /// The older way to name the place: zero-based within the whole column
    /// of the project, counted after the ticket has been removed from
    /// wherever it was. Clamped by the core (a negative index is the top),
    /// so a stale view lands the card at an end instead of failing. Not
    /// together with `after` or `before`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub index: Option<i64>,
    /// The ticket shown directly above the new place. It may be another
    /// project's of the same workspace (a board of several projects).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<String>,
    /// The ticket shown directly below the new place, as `after`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<String>,
    /// The base of the column change: `status` as the client saw it. The
    /// position needs none (the last drag wins).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
    /// As in [`UpdateTicketStatusRequest`] (W4-G).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub wip_override: Option<crate::status_rules::WipOverride>,
}

/// `PATCH /work/tickets/:id/rank` (G-087): put the ticket directly in front
/// of or after another ticket of its project.
///
/// A project has one order. The board shows it per column, the backlog per
/// sprint; a board move (`MoveTicketRequest`) writes the same order. The
/// place is named by a neighbour, not by an index, so it means the same in
/// every list that shows the two tickets. Name exactly one of `before` and
/// `after`. A neighbour that is not a ticket of the same project any more
/// is a `409`. Like a position on the board it needs no base: the last drag
/// wins.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct RankTicketRequest {
    /// The ticket this one goes directly in front of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<String>,
    /// The ticket this one goes directly after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<String>,
}

/// `PATCH /work/tickets/:id/assign`. `null` (or a missing key) unassigns.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct AssignTicketRequest {
    #[serde(default)]
    pub assignee_id: Option<String>,
    /// The base: `assignee_id` as the client saw it (`null`: unassigned).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
    /// An owner's or admin's reason to assign past a blocking WIP limit
    /// per person on the ticket's status (W4-K): the new assignee counts
    /// one more there. A limit that warns answers `warnings`, one that
    /// blocks `409` `wip_limit_reached`, as a status write does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub wip_override: Option<crate::status_rules::WipOverride>,
}

/// Triage a ticket: `PATCH /work/tickets/:id/triage`. Allowed to any member
/// of its workspace except guests.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct TriageTicketRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<TicketPriority>")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_policy_id: Option<String>,
    /// The base: the ticket's `triage_category` and `triage_reason` (both
    /// always written by a triage) and, when sent, `priority` and
    /// `sla_policy_id`, as the client saw them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
}

/// Ticket and project counts for the dashboard: `GET /work/stats`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct WorkStatsResponse {
    pub open_tickets: usize,
    pub in_progress_tickets: usize,
    pub total_projects: usize,
}

/// One entry of `GET /work/activity`: a recent change from the audit trail.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct WorkActivityEntryResponse {
    pub actor_initials: String,
    pub actor_name: Option<String>,
    /// The audit verb (`work.ticket.created`, …). No server prose beside
    /// it any more (BE-17, 3.10): the client names it in the reader's
    /// language.
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    #[ts(type = "Record<string, unknown> | null")]
    pub details: Option<JsonValue>,
    pub created_at: String,
}

// ============================================================
// Inbox
// ============================================================

/// One inbox entry: something that happened, on a ticket the reader is
/// involved in.
///
/// Shaped like an activity event with the ticket attached, so the same
/// renderer serves both surfaces. The reader's own actions are never
/// included.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct InboxEntryResponse {
    /// The activity event's id.
    pub id: String,
    pub actor_id: Option<String>,
    /// Display name of the actor, resolved by the server. `null` for system
    /// events and deleted accounts.
    pub actor_name: Option<String>,
    /// An activity verb (`ActivityAction`).
    pub action: String,
    pub detail: Option<String>,
    #[ts(type = "Record<string, unknown> | null")]
    pub metadata: Option<JsonValue>,
    /// RFC 3339.
    pub created_at: String,
    pub reason: InboxReason,
    pub ticket: TicketResponse,
}

/// `GET /work/inbox` (W5-A): the entries, and with `with_digests=true`
/// the caller's digests of the same workspaces (each counts as one more
/// unread entry until it is read: the same `inbox_state` rules as an
/// entry, by its `id` and `created_at`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct InboxResponse {
    pub data: Vec<InboxEntryResponse>,
    /// Absent unless asked for; newest first, only digests with tickets of
    /// the workspaces the inbox shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub digests: Option<Vec<crate::notifications::InboxDigest>>,
    /// Absent unless asked for (`with_notices=true`); newest first, the
    /// caller's notices of the workspaces the inbox shows, each about
    /// something they may still read. Each counts as one more unread entry,
    /// like a digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notices: Option<Vec<crate::notices::InboxNotice>>,
}

// ============================================================
// Comments
// ============================================================

// `GET /work/tickets/:id/comments` ([`TicketCommentsQuery`]) answers a
// [`TicketCommentPage`]: the newest [`COMMENT_PAGE_DEFAULT_LIMIT`] comments
// of the ticket (G-164), in the order a thread reads (oldest of the page
// first). `meta.next_cursor` is the way to the comments before them: sent
// back as `cursor` it answers the page of older ones, `null` once the
// ticket's first comment is in the page. The answer keeps the `data` array
// it always had, so a client that reads only `data` sees the newest page.

/// Comments per page when the query names none (G-164).
pub const COMMENT_PAGE_DEFAULT_LIMIT: u32 = 50;
/// The most comments one page holds; a larger `limit` is clamped.
pub const COMMENT_PAGE_MAX_LIMIT: u32 = 200;
/// The longest cursor of the comment list the server hands out or reads
/// (`<microseconds>_<id>`).
pub const COMMENT_CURSOR_MAX_CHARS: usize = 64;

/// `GET /work/tickets/:id/comments`: one page of the ticket's comments,
/// the newest ones first asked for, older ones by `cursor`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct TicketCommentsQuery {
    /// Comments per page: 1 to [`COMMENT_PAGE_MAX_LIMIT`] (more is
    /// clamped), default [`COMMENT_PAGE_DEFAULT_LIMIT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// The `meta.next_cursor` of the page before: the comments older than
    /// that page's. Opaque, at most [`COMMENT_CURSOR_MAX_CHARS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// The answer of `GET /work/tickets/:id/comments`: the page itself
/// (`{ "data": [...], "meta": { "next_cursor", "limit" } }`). `data` is
/// oldest first; `meta.next_cursor` leads to the comments before `data[0]`
/// and is `null` when there are none.
pub type TicketCommentPage = crate::listing::Page<TicketCommentResponse>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct TicketCommentResponse {
    pub id: String,
    pub ticket_id: String,
    pub author_id: String,
    /// `true` when the author deleted their account (W13): the roster no
    /// longer knows them, and the client names them "Deleted person" in
    /// the reader's language instead of "Unknown user". Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub author_deleted: Option<bool>,
    pub body: String,
    /// RFC 3339.
    pub created_at: String,
    /// RFC 3339; when the author last changed the text, `null` if never.
    pub edited_at: Option<String>,
    /// `customer` when the customer reads it on their status page (CMP-7);
    /// absent for every other comment, which is `internal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<CommentVisibility>,
    /// `true` when the customer wrote it on their status page (CMP-7):
    /// `author_id` is then no person. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from_customer: Option<bool>,
    /// How people reacted (CMP-16), each sign once, those in use only;
    /// absent when nobody did, and in the answer of writing or editing the
    /// comment, which does not read them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<CommentReactionSummary>>", optional)]
    pub reactions: Vec<CommentReactionSummary>,
}

/// `POST /work/tickets/:id/comments` and
/// `PATCH /work/tickets/:id/comments/:comment_id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct AddTicketCommentRequest {
    pub body: String,
    /// Who reads it beside the project (CMP-7), `internal` when absent.
    /// `customer` only on a customer request (`400`, `details.reason`
    /// `not_a_customer_request`) and with `ticket.edit` (`403`). A `PATCH`
    /// with it is `422` `ATH-COMMENT-001`: a comment never changes sides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<CommentVisibility>,
}

// ============================================================
// Links and watchers
// ============================================================

/// One link on a ticket, with the ticket on the other end already
/// resolved.
///
/// The server writes the symmetric counterpart too, so the other ticket
/// shows the inverse without a second request. Parent/child hierarchy does
/// **not** come through here; it lives on `TicketResponse.parent_ticket_id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct TicketLinkResponse {
    pub relation: LinkRelation,
    pub ticket: TicketResponse,
    pub created_at: String,
    pub created_by: Option<String>,
}

/// `POST /work/tickets/:id/links`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CreateTicketLinkRequest {
    pub to_ticket_id: String,
    #[ts(as = "LinkRelation")]
    pub relation: String,
}

/// `DELETE /work/tickets/:id/links/:relation/:to_id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct TicketLinkDeletedResponse {
    pub deleted: bool,
}

// ============================================================
// Close as a duplicate (G-042)
// ============================================================

/// `409` (`details.reason`) of a close as a duplicate: the ticket is
/// finished already (a status of the category `done`). A finished ticket
/// is linked as a duplicate by hand (`POST …/links`, `duplicates`).
pub const DUPLICATE_CLOSED_REASON: &str = "duplicate_closed";
/// `409`: the original is, along its own `duplicates` links, a duplicate
/// of this ticket; closing would close the circle.
pub const DUPLICATE_CYCLE_REASON: &str = "duplicate_cycle";
/// `409`: the ticket's project offers no live status of the category
/// `done` to close it in.
pub const DUPLICATE_NO_STATUS_REASON: &str = "duplicate_no_status";

/// `POST /work/tickets/:id/close-as-duplicate` (G-042): the ticket of the
/// path is a duplicate of `original_id`, a ticket of the same workspace
/// (not itself, and not one that is already a duplicate of it along the
/// `duplicates` links, `409` [`DUPLICATE_CYCLE_REASON`]). In one statement
/// the core links the two (`duplicates`, and `duplicated_by` back), moves
/// the duplicate into the first live status of the category `done` its
/// project offers (the status write's rules: `ticket.close`, the fields
/// required at close, the status rules) and adds its watchers who may
/// read the original to the original's, without a line or a notice per
/// person: one feed line on each ticket. Comments and files stay with the
/// duplicate. `ticket.edit` on the duplicate and a read of the original.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CloseAsDuplicateRequest {
    pub original_id: String,
    /// The base of the change: for `status`, the status the client saw
    /// (`409 ATH-RES-003` when it changed meanwhile). See
    /// [`TicketExpected`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
}

/// The answer of a close as a duplicate: the duplicate as it is now, its
/// link to the original (with the original in full, as a link list shows
/// it), and what an undo needs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct CloseAsDuplicateResponse {
    pub ticket: TicketResponse,
    pub link: TicketLinkResponse,
    /// The status the duplicate had before (an undo's `status`).
    pub previous_status: String,
    /// Whether the close made the link; `false` when the two were linked
    /// as duplicates already (an undo's `unlink`).
    pub link_created: bool,
}

/// `POST /work/tickets/:id/close-as-duplicate/undo` (G-042): takes a close
/// as a duplicate back in one statement. The ticket goes back to `status`
/// (the status write's rules; `expected.status` the status the close
/// left it in), the link to `original_id` goes when `unlink` says so, and
/// the watchers the close added to the original go, never one who watched
/// the original before. Answers the ticket like a status write.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UndoCloseAsDuplicateRequest {
    pub original_id: String,
    /// The status to go back to (the close's `previous_status`).
    pub status: String,
    /// Remove the link (the close's `link_created`).
    pub unlink: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<TicketExpected>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct TicketWatcherResponse {
    pub user_id: String,
    /// `null` when the user record is gone; fall back to the id.
    pub display_name: Option<String>,
    pub email: Option<String>,
    pub added_at: String,
}

/// The watcher list plus whether the caller is on it, so the list and the
/// watch toggle come from one request instead of two.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct TicketWatcherListResponse {
    pub watchers: Vec<TicketWatcherResponse>,
    pub watching: bool,
    /// How many watch the ticket (`watchers.len()`, W4-H).
    pub count: usize,
}

/// Response of the watch / unwatch toggle.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct WatchStateResponse {
    pub watching: bool,
}

// ============================================================
// Sprints
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct SprintResponse {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub goal: Option<String>,
    /// `YYYY-MM-DD`
    pub start_date: String,
    /// `YYYY-MM-DD`
    pub end_date: String,
    pub goal_points: Option<i32>,
    pub status: SprintStatus,
    /// What the sprint held when it was completed (UX-005): a completed
    /// sprint's history reads this, not today's tickets. `null` while it
    /// runs or is planned, and for sprints completed before it was kept.
    pub completed_stats: Option<SprintCompletionStats>,
    /// Rises with every write to the sprint; orders answers, decides no
    /// conflict.
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// A completed sprint's numbers, frozen at completion.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct SprintCompletionStats {
    pub total_tickets: i64,
    pub done_tickets: i64,
    pub total_points: i64,
    pub done_points: i64,
    /// Unfinished tickets that left the sprint at completion.
    pub carried_over: i64,
    /// The sprint they went to; `null`: the backlog.
    pub carried_to: Option<String>,
    /// RFC 3339.
    pub completed_at: String,
}

/// `POST /work/projects/:id/sprints`. A sprint lasts at most
/// `SPRINT_MAX_DAYS` (366, both days counted) and lies in the years
/// `PLAN_YEAR_MIN` to `PLAN_YEAR_MAX` (2000 to 2100); anything else is a
/// `400`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CreateSprintRequest {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// `YYYY-MM-DD`
    pub start_date: NaiveDate,
    /// `YYYY-MM-DD`
    pub end_date: NaiveDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_points: Option<i32>,
}

/// Rename a sprint, change its goal or move its dates:
/// `POST /work/sprints/:id/update`.
///
/// Tickets without an own due date follow the end by themselves (their
/// deadline is the sprint's end, derived, never stored);
/// `move_due_ticket_ids` names tickets of this sprint whose own due date
/// moves by as many days as the end does; one that would leave the years
/// `PLAN_YEAR_MIN` to `PLAN_YEAR_MAX` stays where it is.
///
/// New dates keep the limits of a new sprint ([`CreateSprintRequest`]).
///
/// The answer is the sprint in `data` and, beside it in the envelope,
/// `moved_tickets`: how many own due dates moved.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateSprintRequest {
    /// A new name (a planned or running sprint; UX-025).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// A new goal; `null` clears it.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub goal: Patch<String>,
    /// The story points the sprint aims for, 1 to
    /// `SPRINT_GOAL_POINTS_MAX`; `null` clears them (PLAN-7).
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub goal_points: Patch<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub end_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub move_due_ticket_ids: Vec<String>,
    /// The base of every field that changes (step 3.7). One someone else
    /// changed in the meantime is a `409` `ATH-RES-003`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<SprintExpected>,
}

/// The values a sprint edit is based on.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct SprintExpected {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub goal: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub goal_points: Patch<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub end_date: Option<NaiveDate>,
}

/// Where a completed sprint's unfinished tickets go:
/// `POST /work/sprints/:id/complete`. Another sprint of the same project
/// that is not completed, or (absent or `null`) the backlog. The body
/// itself is optional.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CompleteSprintRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_open_to: Option<String>,
}

/// `POST /work/sprints/:id/assign` and `/unassign`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct AssignTicketsRequest {
    pub ticket_ids: Vec<String>,
}

/// The answer of `POST /work/sprints/:id/assign` and `/unassign` from a
/// core with P10 (speed plan 2026-11-18): `200` with this in `data`, so the
/// client takes the tickets over instead of reading them again. A core
/// before P10 answers `204` without a body; the client then reads the
/// tickets itself, as before.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct AssignTicketsResponse {
    /// The tickets of `ticket_ids` as they are after the write, each once,
    /// in the order of the request. An unassign leaves a ticket that is no
    /// longer in this sprint where it is (the statement matches on both
    /// ids): it comes back unchanged, so `sprint_id` says what happened.
    pub tickets: Vec<TicketResponse>,
}

/// `GET /work/sprints/:id/burndown`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct SprintBurnDownResponse {
    pub sprint_id: String,
    pub total_points: i32,
    pub done_points: i32,
    pub total_tickets: usize,
    pub done_tickets: usize,
    /// 0..100.
    pub completion_pct: f32,
}

// ============================================================
// Releases (milestones)
// ============================================================

/// How far a release is along.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct MilestoneProgress {
    pub tickets: usize,
    pub done: usize,
    pub points: i64,
    pub done_points: i64,
}

/// A release (Jira's version) with how far along it is.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct MilestoneResponse {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub description: Option<String>,
    /// `YYYY-MM-DD`, or `null` when no date is set.
    pub due_date: Option<String>,
    pub status: MilestoneStatus,
    /// The day it was published, `YYYY-MM-DD` (PLAN-14): set once when it is
    /// released, kept by every later edit, gone when it is reopened. `null`
    /// while it is open; absent from an older core, whose readers fall back
    /// to `updated_at`.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub released_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub progress: MilestoneProgress,
}

/// `POST /work/projects/:id/milestones`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CreateMilestoneRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// `YYYY-MM-DD`, in the years `PLAN_YEAR_MIN` to `PLAN_YEAR_MAX`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
}

/// `PATCH /work/milestones/:id`. An absent key leaves that part as it is;
/// `null` clears it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateMilestoneRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub description: Patch<String>,
    /// `YYYY-MM-DD`, or `null` to clear. A new day lies in the years
    /// `PLAN_YEAR_MIN` to `PLAN_YEAR_MAX`.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub due_date: Patch<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<MilestoneStatus>")]
    pub status: Option<String>,
    /// The day it was published, `YYYY-MM-DD` (PLAN-14): corrects the day of
    /// a released release, or names it together with `status: released`. A
    /// `400` for an open release and for a day still ahead. Never cleared:
    /// reopening takes it away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub released_at: Option<String>,
}

// ============================================================
// Labels
// ============================================================

/// The label routes answer without the `{ "data": … }` envelope.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct LabelResponse {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub color: Option<String>,
    pub created_at: String,
}

/// `POST /work/workspaces/:id/labels`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct CreateLabelRequest {
    pub name: String,
    /// `#RRGGBB`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Rename and/or recolour a label: `PATCH /work/labels/:id`. An absent key
/// leaves that part as it is; `color: null` clears the colour back to the
/// theme's default.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateLabelRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// `#RRGGBB`, or `null` to clear.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub color: Patch<String>,
}

/// One label on one ticket.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct LabelAssignmentResponse {
    pub ticket_id: String,
    pub label_id: String,
}

/// Replace a ticket's labels: `POST /work/tickets/:id/labels/set`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct SetLabelsRequest {
    pub label_ids: Vec<String>,
    /// Ignored: the workspace is the ticket's own. Still accepted, because
    /// clients sent it while the server trusted it for the activity scope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
}

// ============================================================
// Work logs
// ============================================================

/// Time someone booked on a ticket.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct WorkLogResponse {
    pub id: String,
    pub ticket_id: String,
    pub user_id: String,
    pub minutes: i32,
    /// RFC 3339: when the stretch of work began.
    pub started_at: String,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct WorkLogListResponse {
    pub total_minutes: i64,
    /// Newest first.
    pub entries: Vec<WorkLogResponse>,
}

/// `POST /work/tickets/:id/worklogs`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct AddWorkLogRequest {
    pub minutes: i32,
    /// RFC 3339; defaults to the stretch that just ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `PATCH /work/worklogs/:id` (G-112): change a booking's minutes, the
/// moment its work began, or its note. A field that is not sent stays;
/// `note: null` clears the note.
///
/// One's own booking with `time.log`, anyone's with `time.moderate`
/// (`time.edit`). The booking stays its booker's, whoever edits it.
///
/// `started_at` follows the rule of a new booking: never a later day,
/// never before the year 2000. It is only checked when it changes.
///
/// A field someone else changed since `expected` was read is a `409`
/// `ATH-RES-003` whose `details.current` is the booking as it is now
/// ([`WorkLogResponse`]); nothing is written. An edit that changes
/// nothing answers the booking and writes no line.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct UpdateWorkLogRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minutes: Option<i32>,
    /// RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started_at: Option<String>,
    /// A new note; `null` clears it.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub note: Patch<String>,
    /// The base of the fields that change (step 3.7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected: Option<WorkLogExpected>,
}

/// What a booking's edit is based on: the values the client read, per
/// field it changes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "work/")]
pub struct WorkLogExpected {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minutes: Option<i32>,
    /// RFC 3339, as the booking carried it (compared as a moment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started_at: Option<String>,
    /// The note read; `null` for "there was none".
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub note: Patch<String>,
}

// ---- My time (G-113) ----
//
// `GET /work/workspaces/:workspace_id/worklogs/mine` ([`MyWorkLogsQuery`])
// answers a [`MyWorkLogsPage`]: the caller's own bookings of the workspace
// whose work began in `[from, to)`, newest start first, keyset-paged. Every
// member reads their own (`403` otherwise); nobody reads another person's
// here. A booking on a ticket in the trash is left out, as the ticket is.

/// Bookings per page of "my time" when the query names none.
pub const MY_WORK_LOGS_DEFAULT_LIMIT: u32 = 100;
/// The most bookings one page of "my time" holds; more is clamped.
pub const MY_WORK_LOGS_MAX_LIMIT: u32 = 200;
/// The longest stretch one query of "my time" spans (`to - from`), in
/// days: a week grid asks for seven, a month for at most 31. Longer is a
/// `400`.
pub const MY_WORK_LOGS_MAX_DAYS: i64 = 92;
/// The longest cursor of "my time" the server hands out or reads.
pub const MY_WORK_LOGS_CURSOR_MAX_CHARS: usize = 128;

/// `GET /work/workspaces/:workspace_id/worklogs/mine`: the caller's own
/// bookings whose work began in `[from, to)`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct MyWorkLogsQuery {
    /// RFC 3339: the first moment of the stretch (the start of the first
    /// day in the reader's time zone).
    pub from: String,
    /// RFC 3339: the first moment after the stretch; later than `from`, by
    /// at most [`MY_WORK_LOGS_MAX_DAYS`] days.
    pub to: String,
    /// Bookings per page: 1 to [`MY_WORK_LOGS_MAX_LIMIT`] (more is
    /// clamped), default [`MY_WORK_LOGS_DEFAULT_LIMIT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// The `meta.next_cursor` of the page before, with the same `from`
    /// and `to`; opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// One of the caller's bookings with the ticket it is on: a row of
/// `GET /work/workspaces/:workspace_id/worklogs/mine`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct MyWorkLogResponse {
    /// The booking, as the ticket's own list answers it.
    pub log: WorkLogResponse,
    /// `WEB-12`.
    pub ticket_key: String,
    pub ticket_title: String,
    pub project_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct MyWorkLogsMeta {
    /// The cursor of the next page; `null` on the last one.
    pub next_cursor: Option<String>,
    /// The page size the server applied (after clamping).
    pub limit: u32,
    /// The minutes of every booking in `[from, to)`, whatever the page.
    pub total_minutes: i64,
}

/// The answer of `GET /work/workspaces/:workspace_id/worklogs/mine`: the
/// page itself, like the paged ticket list, with no envelope around it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct MyWorkLogsPage {
    /// Newest start first, then the higher id first.
    pub data: Vec<MyWorkLogResponse>,
    pub meta: MyWorkLogsMeta,
}

// ============================================================
// Reports
// ============================================================

/// One day of a sprint's burndown.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct BurndownPointResponse {
    /// `YYYY-MM-DD`
    pub date: String,
    /// Points still open at the end of the day; `null` for days still ahead.
    pub remaining: Option<i64>,
    /// The straight line from the sprint's scope to zero.
    pub ideal: f64,
    /// Tickets still open at the end of the day, for a sprint whose tickets
    /// carry no points (PLAN-15); `null` as the points are, absent from an
    /// older core.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub remaining_tickets: Option<i64>,
    /// The straight line from the sprint's tickets to zero; absent from an
    /// older core.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub ideal_tickets: Option<f64>,
}

/// One completed sprint, for velocity.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct VelocityEntryResponse {
    pub sprint_id: String,
    pub name: String,
    /// Points in the sprint when it started (PLAN-1); for a sprint started
    /// before that was recorded, when it closed; `null` if neither was.
    pub committed: Option<i64>,
    pub completed: i64,
    /// Tickets in the sprint, read as `committed` is (PLAN-15); absent from
    /// an older core.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub committed_tickets: Option<i64>,
    /// Tickets done in the sprint; absent from an older core.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub completed_tickets: Option<i64>,
}

/// One day of the project's flow.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct FlowPointResponse {
    /// `YYYY-MM-DD`
    pub date: String,
    pub created: usize,
    pub resolved: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct StatusShareResponse {
    /// A status key (W4-F).
    pub status: String,
    #[serde(default)]
    #[ts(optional, as = "Option<crate::workflow::StatusCategory>")]
    pub category: crate::workflow::StatusCategory,
    pub count: usize,
    pub points: i64,
}

/// The sprint a report's burndown is drawn for.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct ReportSprintResponse {
    pub id: String,
    pub name: String,
    /// `YYYY-MM-DD`
    pub start_date: String,
    /// `YYYY-MM-DD`
    pub end_date: String,
    pub status: SprintStatus,
}

/// What the report's sprint was planned with, held and got done (PLAN-1).
/// For a completed sprint the figures its completion recorded, whatever
/// became of its tickets since; for a running one, its tickets now.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/")]
pub struct ReportScopeResponse {
    /// Points in the sprint when it started; `null` for a sprint started
    /// before that was recorded, and for one not started yet.
    pub committed_points: Option<i64>,
    /// Tickets in the sprint when it started; `null` as the points are.
    pub committed_tickets: Option<i64>,
    pub total_points: i64,
    pub total_tickets: i64,
    pub done_points: i64,
    pub done_tickets: i64,
}

/// Burndown, velocity and flow for a project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "work/")]
pub struct ProjectReportResponse {
    /// The sprint the burndown is drawn for, or `null` when there is none.
    pub sprint: Option<ReportSprintResponse>,
    /// That sprint's scope and what got done of it (PLAN-1); `null` without
    /// a sprint, absent from an older core.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub scope: Option<ReportScopeResponse>,
    pub burndown: Vec<BurndownPointResponse>,
    pub velocity: Vec<VelocityEntryResponse>,
    /// The last 28 days, oldest first.
    pub flow: Vec<FlowPointResponse>,
    pub statuses: Vec<StatusShareResponse>,
}

// ============================================================
// Flow metrics (G-122)
// ============================================================

/// The periods the flow metrics are read for, in days, ending today; the
/// first is the default. Any other is a 400.
pub const FLOW_METRICS_PERIODS: [u16; 3] = [30, 90, 180];

/// `GET /work/projects/:id/reports/flow-metrics`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "work/", optional_fields)]
pub struct FlowMetricsQuery {
    /// The period in days, ending today: one of [`FLOW_METRICS_PERIODS`]
    /// (30, 90 or 180); absent is the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u16>,
}

/// How long the tickets finished in the period took: the median and the
/// 85th percentile, each the smallest of their durations that at least
/// half (85 in 100) of them did not exceed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct DurationStatsResponse {
    /// The finished tickets the figures are taken over.
    pub count: usize,
    /// Seconds; `null` without a ticket to measure.
    pub median_secs: Option<i64>,
    /// Seconds; `null` without a ticket to measure.
    pub p85_secs: Option<i64>,
}

/// One calendar week (Monday to Sunday, UTC) of the period: the tickets
/// finished in it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct ThroughputWeekResponse {
    /// `YYYY-MM-DD`: its first day in the period (the Monday, or the
    /// period's first day for the first week).
    pub from: String,
    /// `YYYY-MM-DD`: its last day in the period (the Sunday, or today for
    /// the running week).
    pub to: String,
    pub count: usize,
}

/// The project's tickets by status category at the end of one day (UTC):
/// those created by then, in the category their status had.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct CumulativeFlowDayResponse {
    /// `YYYY-MM-DD`
    pub date: String,
    pub open: usize,
    pub in_progress: usize,
    pub blocked: usize,
    pub done: usize,
}

/// A project's flow over a period, computed from its tickets and their
/// status changes: how long finished work took from its first start
/// (cycle time) and from its creation (lead time), how much finished per
/// week, and how the work stood per status category each day.
///
/// A ticket counts as finished when it is in a `done` status now and got
/// there in the period; its start is its first entry into an
/// `in_progress` status, and a ticket that never was in one has a lead
/// time but no cycle time.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, TS)]
#[ts(export_to = "work/")]
pub struct FlowMetricsResponse {
    /// The period's length in days.
    pub days: u16,
    /// `YYYY-MM-DD`: the period's first day (UTC).
    pub from: String,
    /// `YYYY-MM-DD`: its last day, today (UTC).
    pub to: String,
    /// From the first entry into an `in_progress` status to done.
    pub cycle_time: DurationStatsResponse,
    /// From the creation to done.
    pub lead_time: DurationStatsResponse,
    /// Every week the period touches, oldest first.
    pub throughput: Vec<ThroughputWeekResponse>,
    /// Every day of the period, oldest first.
    pub cumulative_flow: Vec<CumulativeFlowDayResponse>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A sprint edit that names no points leaves them; `null` clears them,
    /// for the value and for its base (PLAN-7).
    #[test]
    fn a_sprint_edit_tells_no_points_from_points_cleared() {
        let read = |body: serde_json::Value| {
            serde_json::from_value::<UpdateSprintRequest>(body).expect("an update")
        };
        let rename = read(json!({ "name": "Sprint 9" }));
        assert_eq!(rename.goal_points, Patch::Absent);
        assert_eq!(
            serde_json::to_value(&rename).expect("json"),
            json!({ "name": "Sprint 9" })
        );
        let cleared = json!({ "goal_points": null, "expected": { "goal_points": 34 } });
        assert_eq!(read(cleared.clone()).goal_points, Patch::Null);
        assert_eq!(
            serde_json::to_value(read(cleared.clone())).expect("json"),
            cleared
        );
        assert_eq!(
            read(json!({ "goal_points": 20 })).goal_points,
            Patch::Value(20)
        );
    }

    #[test]
    fn a_ticket_list_is_paged_by_every_filter_and_by_no_scope() {
        let paged = |query: serde_json::Value| {
            serde_json::from_value::<ListTicketsQuery>(query)
                .expect("a list query")
                .is_paged()
        };
        assert!(!paged(json!({})));
        assert!(!paged(json!({ "project_id": "p", "workspace_id": "w" })));
        for name in [
            "projects",
            "parent",
            "sprint",
            "milestone",
            "created_since",
            "resolved_since",
        ] {
            assert!(paged(json!({ name: "x" })), "{name} asks for a page");
        }
        for name in ["blocked", "unestimated"] {
            assert!(paged(json!({ name: true })), "{name} asks for a page");
        }
    }

    #[test]
    fn project_picture_url_has_the_form_the_core_writes() {
        let sha = "ab".repeat(32);
        assert_eq!(
            project_picture_url("p", &sha),
            format!("/work/projects/p/picture?v={sha}")
        );
    }

    /// The tabs a project hides (LOOK-16): a project from a core older than
    /// them shows every tab, a patch that does not name them says nothing,
    /// `[]` shows them all again, and a tab nobody may hide is refused.
    #[test]
    fn a_projects_hidden_tabs_read_and_write() {
        let older = json!({
            "id": "p", "workspace_id": "w", "key": "WEB", "name": "Web",
            "description": null, "color": null, "health": "on_track",
            "health_mode": "auto", "health_set_by": null, "health_set_at": null,
            "progress": 0.0, "lead_id": null, "default_team_id": null,
            "created_by": null, "status": "active", "custom_values": {},
            "version": 3, "created_at": "2026-12-16T00:00:00Z",
            "updated_at": "2026-12-16T00:00:00Z"
        });
        let project: ProjectResponse = serde_json::from_value(older).unwrap();
        assert_eq!(project.hidden_tabs, vec![]);
        let hides = ProjectResponse {
            hidden_tabs: vec![ProjectTab::Backlog, ProjectTab::Sprints],
            ..project
        };
        let wire = serde_json::to_value(&hides).unwrap();
        assert_eq!(wire["hidden_tabs"], json!(["backlog", "sprints"]));
        assert_eq!(
            serde_json::from_value::<ProjectResponse>(wire).unwrap(),
            hides
        );

        let unsaid = serde_json::to_value(UpdateProjectRequest::default()).unwrap();
        assert_eq!(unsaid, json!({}));
        let all: UpdateProjectRequest = serde_json::from_value(json!({
            "hidden_tabs": [], "expected": { "hidden_tabs": ["reports"] }
        }))
        .unwrap();
        assert_eq!(all.hidden_tabs, Some(vec![]));
        assert_eq!(
            all.expected.unwrap().hidden_tabs,
            Some(vec![ProjectTab::Reports])
        );
        for always_there in ["overview", "tickets", "settings"] {
            assert!(serde_json::from_value::<UpdateProjectRequest>(
                json!({ "hidden_tabs": [always_there] })
            )
            .is_err());
        }
    }

    /// A project from a core older than the picture has no `picture_url`:
    /// it reads as none. One without a picture says so as `null`.
    #[test]
    fn a_project_without_a_picture_reads_and_says_none() {
        let older = json!({
            "id": "p", "workspace_id": "w", "key": "WEB", "name": "Web",
            "description": null, "color": null, "health": "on_track",
            "health_mode": "auto", "health_set_by": null, "health_set_at": null,
            "progress": 0.0, "lead_id": null, "default_team_id": null,
            "created_by": null, "status": "active", "custom_values": {},
            "version": 3, "created_at": "2026-12-16T00:00:00Z",
            "updated_at": "2026-12-16T00:00:00Z"
        });
        let project: ProjectResponse = serde_json::from_value(older).unwrap();
        assert_eq!(project.picture_url, None);
        assert_eq!(
            serde_json::to_value(&project).unwrap()["picture_url"],
            json!(null)
        );
        let with = ProjectResponse {
            picture_url: Some(project_picture_url("p", &"cd".repeat(32))),
            ..project
        };
        let back: ProjectResponse =
            serde_json::from_value(serde_json::to_value(&with).unwrap()).unwrap();
        assert_eq!(back, with);
    }

    #[test]
    fn a_comment_page_keeps_the_data_array_and_names_the_way_to_older_ones() {
        let page = TicketCommentPage {
            data: vec![TicketCommentResponse {
                id: "c".into(),
                ticket_id: "t".into(),
                author_id: "u".into(),
                author_deleted: None,
                body: "Hi".into(),
                created_at: "2026-10-29T00:00:00Z".into(),
                edited_at: None,
                visibility: None,
                from_customer: None,
                reactions: Vec::new(),
            }],
            meta: crate::listing::PageMeta {
                next_cursor: Some("1_0".into()),
                limit: COMMENT_PAGE_DEFAULT_LIMIT,
                total: None,
                facets: None,
            },
        };
        let json = serde_json::to_value(&page).unwrap();
        // What a client of before the paging reads: `data`, an array.
        assert_eq!(json["data"][0]["id"], json!("c"));
        assert_eq!(json["meta"], json!({ "next_cursor": "1_0", "limit": 50 }));
        // The query: both parts optional, nothing sent for what is absent.
        let query: TicketCommentsQuery = serde_json::from_value(json!({})).unwrap();
        assert_eq!(query, TicketCommentsQuery::default());
        assert_eq!(serde_json::to_value(&query).unwrap(), json!({}));
    }

    #[test]
    fn the_flow_metrics_name_their_period_and_measure_in_seconds() {
        // The default period first, and none past the 180 days a read spans.
        assert_eq!(FLOW_METRICS_PERIODS[0], 30);
        assert!(FLOW_METRICS_PERIODS.iter().all(|d| (1..=180).contains(d)));
        let query: FlowMetricsQuery = serde_json::from_value(json!({})).unwrap();
        assert_eq!(query.days, None);
        assert_eq!(serde_json::to_value(&query).unwrap(), json!({}));
        let metrics = FlowMetricsResponse {
            days: 30,
            from: "2026-11-16".into(),
            to: "2026-12-15".into(),
            cycle_time: DurationStatsResponse {
                count: 0,
                median_secs: None,
                p85_secs: None,
            },
            lead_time: DurationStatsResponse {
                count: 2,
                median_secs: Some(3600),
                p85_secs: Some(7200),
            },
            throughput: vec![ThroughputWeekResponse {
                from: "2026-11-16".into(),
                to: "2026-11-22".into(),
                count: 2,
            }],
            cumulative_flow: vec![CumulativeFlowDayResponse {
                date: "2026-11-16".into(),
                open: 1,
                in_progress: 2,
                blocked: 0,
                done: 3,
            }],
        };
        let wire = serde_json::to_value(&metrics).unwrap();
        // No ticket measured: the figures are null, never 0 seconds.
        assert_eq!(
            wire["cycle_time"],
            json!({ "count": 0, "median_secs": null, "p85_secs": null })
        );
        assert_eq!(wire["lead_time"]["p85_secs"], json!(7200));
        assert_eq!(
            wire["cumulative_flow"][0],
            json!({ "date": "2026-11-16", "open": 1, "in_progress": 2, "blocked": 0, "done": 3 })
        );
        let back: FlowMetricsResponse = serde_json::from_value(wire).unwrap();
        assert_eq!(back, metrics);
    }

    #[test]
    fn a_comment_names_a_deleted_author_only_when_there_is_one() {
        let mut comment = TicketCommentResponse {
            id: "c".into(),
            ticket_id: "t".into(),
            author_id: "u".into(),
            author_deleted: None,
            body: "Hi".into(),
            created_at: "2026-10-29T00:00:00Z".into(),
            edited_at: None,
            visibility: None,
            from_customer: None,
            reactions: Vec::new(),
        };
        let plain = serde_json::to_value(&comment).unwrap();
        assert!(plain.get("author_deleted").is_none());
        comment.author_deleted = Some(true);
        let deleted = serde_json::to_value(&comment).unwrap();
        assert_eq!(deleted["author_deleted"], serde_json::json!(true));
        let back: TicketCommentResponse = serde_json::from_value(plain).unwrap();
        assert_eq!(back.author_deleted, None);
    }

    #[test]
    fn a_comment_says_who_reads_it_only_when_a_customer_does() {
        let mut comment = TicketCommentResponse {
            id: "c".into(),
            ticket_id: "t".into(),
            author_id: "u".into(),
            author_deleted: None,
            body: "Hi".into(),
            created_at: "2026-10-29T00:00:00Z".into(),
            edited_at: None,
            visibility: None,
            from_customer: None,
            reactions: Vec::new(),
        };
        let plain = serde_json::to_value(&comment).unwrap();
        assert!(plain.get("visibility").is_none());
        assert!(plain.get("from_customer").is_none());
        comment.visibility = Some(CommentVisibility::Customer);
        comment.from_customer = Some(true);
        let seen = serde_json::to_value(&comment).unwrap();
        assert_eq!(seen["visibility"], json!("customer"));
        assert_eq!(seen["from_customer"], json!(true));
        // A request without it reads as before and is sent as before.
        let request: AddTicketCommentRequest =
            serde_json::from_value(json!({ "body": "Hi" })).unwrap();
        assert_eq!(request.visibility, None);
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({ "body": "Hi" })
        );
        assert!(serde_json::from_value::<AddTicketCommentRequest>(
            json!({ "body": "Hi", "visibility": "public" })
        )
        .is_err());
    }

    #[test]
    fn a_comment_carries_reactions_only_when_there_are_some() {
        use crate::comment_reactions::CommentReactionKind;

        let plain = json!({
            "id": "c", "ticket_id": "t", "author_id": "u", "body": "Hi",
            "created_at": "2026-10-29T00:00:00Z", "edited_at": null
        });
        let mut comment: TicketCommentResponse = serde_json::from_value(plain.clone()).unwrap();
        assert_eq!(comment.reactions, Vec::new());
        assert_eq!(serde_json::to_value(&comment).unwrap(), plain);
        comment.reactions.push(CommentReactionSummary {
            reaction: CommentReactionKind::ThumbsUp,
            count: 2,
            mine: true,
            names: vec!["Lea Frei".into()],
        });
        assert_eq!(
            serde_json::to_value(&comment).unwrap()["reactions"],
            json!([{ "reaction": "thumbs_up", "count": 2, "mine": true, "names": ["Lea Frei"] }])
        );
    }

    #[test]
    fn create_ticket_carries_story_points() {
        let body = json!({
            "project_id": "p", "title": "t", "description": "", "priority": "low",
            "story_points": 5
        });
        let req: CreateTicketRequest = serde_json::from_value(body.clone()).expect("create");
        assert_eq!(req.story_points, Some(5));
        // Forwarded as sent: no `null`s for the fields that were left out.
        assert_eq!(serde_json::to_value(&req).expect("serialise"), body);
    }

    #[test]
    fn requests_refuse_unknown_fields() {
        assert!(serde_json::from_value::<CreateTicketRequest>(json!({
            "project_id": "p", "title": "t", "description": "", "priority": "low",
            "storypoints": 5
        }))
        .is_err());
        assert!(
            serde_json::from_value::<UpdateTicketRequest>(json!({ "sprint_id": "s" })).is_err()
        );
        assert!(serde_json::from_value::<BulkUpdateTicketsRequest>(json!({
            "ticket_ids": [], "patch": { "titel": "x" }
        }))
        .is_err());
    }

    #[test]
    fn a_bulk_failure_names_the_reason_of_its_refusal() {
        let details = json!({
            "reason": "wip_limit_reached", "status": "qa", "limit": 2, "current": 2,
            "scope": "column", "place": "project", "assignee_id": null
        });
        let failure =
            BulkUpdateFailure::from_refusal("t1", "ATH-RES-002", "at the limit", Some(&details));
        assert_eq!(failure.reason.as_deref(), Some("wip_limit_reached"));
        let rest = failure.details.clone().expect("details");
        assert_eq!(rest["limit"], 2);
        assert!(rest.get("reason").is_none());
        let wire = serde_json::to_value(&failure).expect("serialise");
        assert_eq!(wire["reason"], "wip_limit_reached");
        assert_eq!(wire["details"]["status"], "qa");

        // A refusal without details (a missing ticket) says nothing more,
        // and an older answer without the two fields still reads.
        let plain = BulkUpdateFailure::from_refusal("t2", "ATH-RES-001", "not found", None);
        assert_eq!(
            serde_json::to_value(&plain).expect("serialise"),
            json!({ "ticket_id": "t2", "code": "ATH-RES-001", "message": "not found" })
        );
        let older: BulkUpdateFailure = serde_json::from_value(
            json!({ "ticket_id": "t3", "code": "ATH-RES-002", "message": "m" }),
        )
        .expect("older");
        assert_eq!((older.reason, older.details), (None, None));

        // Only `reason` alone: no empty `details`.
        let only = BulkUpdateFailure::from_refusal(
            "t4",
            "ATH-VAL-001",
            "hidden",
            Some(&json!({ "reason": "status_hidden" })),
        );
        assert_eq!(only.reason.as_deref(), Some("status_hidden"));
        assert_eq!(only.details, None);
    }

    #[test]
    fn an_assignment_may_carry_a_wip_override() {
        let req: AssignTicketRequest = serde_json::from_value(json!({
            "assignee_id": "u", "wip_override": { "reason": "Release tomorrow" }
        }))
        .expect("assign");
        assert_eq!(
            req.wip_override.map(|w| w.reason).as_deref(),
            Some("Release tomorrow")
        );
        assert!(serde_json::from_value::<AssignTicketRequest>(json!({
            "assignee_id": "u", "wip_override": { "reason": "x", "force": true }
        }))
        .is_err());
    }

    #[test]
    fn update_ticket_tells_absent_from_null() {
        let req: UpdateTicketRequest =
            serde_json::from_value(json!({ "title": "x", "due_date": null })).expect("patch");
        assert_eq!(req.due_date, Patch::Null);
        assert_eq!(req.story_points, Patch::Absent);
        assert_eq!(
            serde_json::to_value(&req).expect("serialise"),
            json!({ "title": "x", "due_date": null })
        );
    }

    #[test]
    fn a_ticket_edit_carries_patch_expected_and_set_ops() {
        let body = json!({
            "patch": { "title": "New", "due_date": null },
            "expected": { "title": "Old", "due_date": "2026-10-01T00:00:00Z" },
            "labels": { "add": ["l1"], "remove": ["l2"] }
        });
        let parsed: UpdateTicketBody = serde_json::from_value(body.clone()).expect("edit");
        let UpdateTicketBody::Edit(edit) = &parsed else {
            panic!("read as the legacy shape: {parsed:?}");
        };
        assert_eq!(edit.patch.title.as_deref(), Some("New"));
        assert_eq!(edit.patch.due_date, Patch::Null);
        let expected = edit.expected.as_ref().expect("expected");
        assert_eq!(expected.title.as_deref(), Some("Old"));
        assert_eq!(expected.story_points, Patch::Absent);
        assert_eq!(edit.labels.as_ref().map(|l| l.add.len()), Some(1));
        // Forwarded by the gateway exactly as sent.
        assert_eq!(serde_json::to_value(&parsed).expect("serialise"), body);
    }

    #[test]
    fn the_bare_patch_is_still_an_edit_without_expected() {
        let body = json!({ "title": "x", "story_points": 3 });
        let parsed: UpdateTicketBody = serde_json::from_value(body.clone()).expect("legacy");
        assert!(matches!(parsed, UpdateTicketBody::Legacy(_)));
        assert_eq!(serde_json::to_value(&parsed).expect("serialise"), body);
        let edit = parsed.into_edit();
        assert_eq!(edit.patch.story_points, Patch::Value(3));
        assert!(edit.expected.is_none());
    }

    #[test]
    fn both_edit_shapes_refuse_unknown_fields() {
        for body in [
            json!({ "titel": "x" }),
            json!({ "patch": { "titel": "x" } }),
            json!({ "patch": {}, "expected": { "titel": "x" } }),
            json!({ "patch": {}, "force": true }),
            json!({ "title": "x", "expected": { "title": "y" } }),
            json!({ "labels": { "put": ["a"] } }),
            json!({ "expected": { "description": "not-a-hash" } }),
        ] {
            assert!(
                serde_json::from_value::<UpdateTicketBody>(body.clone()).is_err(),
                "accepted {body}"
            );
        }
    }

    #[test]
    fn a_bulk_edit_carries_a_base_per_ticket() {
        let req: BulkUpdateTicketsRequest = serde_json::from_value(json!({
            "ticket_ids": ["a", "b"],
            "patch": { "priority": "high" },
            "expected": { "a": { "priority": "low" } }
        }))
        .expect("bulk");
        let expected = req.expected.expect("expected");
        assert_eq!(expected["a"].priority.as_deref(), Some("low"));
        assert!(!expected.contains_key("b"));
    }

    #[test]
    fn move_accepts_a_negative_index() {
        let req: MoveTicketRequest =
            serde_json::from_value(json!({ "status": "open", "index": -1 })).expect("move");
        assert_eq!(req.index, Some(-1));
    }

    /// DND-1: the place by the cards around it, or none named at all; an
    /// older client's body is written back as it came.
    #[test]
    fn a_move_names_the_cards_around_its_place() {
        let body = json!({ "status": "open", "after": "a", "before": "b" });
        let req: MoveTicketRequest = serde_json::from_value(body.clone()).expect("neighbours");
        assert_eq!(req.index, None);
        assert_eq!(req.after.as_deref(), Some("a"));
        assert_eq!(req.before.as_deref(), Some("b"));
        assert_eq!(serde_json::to_value(&req).expect("json"), body);

        for body in [
            json!({ "status": "done" }),
            json!({ "status": "open", "index": 2 }),
        ] {
            let req: MoveTicketRequest = serde_json::from_value(body.clone()).expect("move");
            assert_eq!(serde_json::to_value(&req).expect("json"), body);
        }
        assert!(serde_json::from_value::<MoveTicketRequest>(
            json!({ "status": "open", "above": "a" })
        )
        .is_err());
    }

    #[test]
    fn enums_use_the_wire_spelling() {
        assert_eq!(
            serde_json::to_value(TicketStatus::InProgress).expect("status"),
            json!("in_progress")
        );
        assert_eq!(
            serde_json::to_value(ProjectHealth::AtRisk).expect("health"),
            json!("at_risk")
        );
        assert_eq!(
            serde_json::to_value(LinkRelation::DuplicatedBy).expect("relation"),
            json!("duplicated_by")
        );
    }

    /// PLAN-14: a release says the day it was published; an older core leaves
    /// it out, which reads as not known, and an edit without it says nothing
    /// about it.
    #[test]
    fn a_release_says_the_day_it_was_published() {
        let mut wire = json!({
            "id": "m", "project_id": "p", "title": "1.9", "description": null,
            "due_date": "2026-11-28", "status": "released", "released_at": "2026-11-30",
            "created_at": "2026-10-01T08:00:00Z", "updated_at": "2026-12-22T09:00:00Z",
            "progress": { "tickets": 2, "done": 2, "points": 5, "done_points": 5 }
        });
        let read: MilestoneResponse = serde_json::from_value(wire.clone()).expect("release");
        assert_eq!(read.released_at.as_deref(), Some("2026-11-30"));
        assert_eq!(serde_json::to_value(&read).expect("serialise"), wire);
        wire.as_object_mut().expect("object").remove("released_at");
        let older: MilestoneResponse = serde_json::from_value(wire).expect("older release");
        assert_eq!(older.released_at, None);

        let edit: UpdateMilestoneRequest =
            serde_json::from_value(json!({ "released_at": "2026-11-29" })).expect("edit");
        assert_eq!(edit.released_at.as_deref(), Some("2026-11-29"));
        let other: UpdateMilestoneRequest =
            serde_json::from_value(json!({ "title": "1.9.0" })).expect("edit");
        assert_eq!(
            serde_json::to_value(&other).expect("serialise"),
            json!({ "title": "1.9.0" })
        );
    }

    /// PLAN-1: a report says what its sprint was planned with, held and got
    /// done; an older core leaves it out, which reads as not known.
    #[test]
    fn a_report_says_what_its_sprint_held() {
        let mut wire = json!({
            "sprint": {
                "id": "s", "name": "Sprint 7", "start_date": "2026-12-07",
                "end_date": "2026-12-18", "status": "completed"
            },
            "scope": {
                "committed_points": 45, "committed_tickets": 14,
                "total_points": 56, "total_tickets": 17,
                "done_points": 11, "done_tickets": 5
            },
            "burndown": [], "velocity": [], "flow": [], "statuses": []
        });
        let read: ProjectReportResponse = serde_json::from_value(wire.clone()).expect("report");
        assert_eq!(
            read.scope.as_ref().and_then(|s| s.committed_points),
            Some(45)
        );
        assert_eq!(serde_json::to_value(&read).expect("serialise"), wire);
        wire.as_object_mut().expect("object").remove("scope");
        let older: ProjectReportResponse = serde_json::from_value(wire).expect("older report");
        assert_eq!(older.scope, None);
    }

    /// PLAN-15: the burndown and the velocity count tickets beside the
    /// points; what an older core sends still parses.
    #[test]
    fn a_report_counts_tickets_beside_the_points() {
        let day = json!({
            "date": "2026-12-18", "remaining": 0, "ideal": 0.0,
            "remaining_tickets": 2, "ideal_tickets": 1.5
        });
        let read: BurndownPointResponse = serde_json::from_value(day.clone()).expect("day");
        assert_eq!(read.remaining_tickets, Some(2));
        assert_eq!(serde_json::to_value(&read).expect("serialise"), day);
        let older: BurndownPointResponse =
            serde_json::from_value(json!({ "date": "2026-12-18", "remaining": 0, "ideal": 0.0 }))
                .expect("older day");
        assert_eq!((older.remaining_tickets, older.ideal_tickets), (None, None));

        let sprint = json!({
            "sprint_id": "s", "name": "Sprint 7", "committed": 0, "completed": 0,
            "committed_tickets": 3, "completed_tickets": 1
        });
        let read: VelocityEntryResponse = serde_json::from_value(sprint.clone()).expect("sprint");
        assert_eq!(read.completed_tickets, Some(1));
        assert_eq!(serde_json::to_value(&read).expect("serialise"), sprint);
        let older: VelocityEntryResponse = serde_json::from_value(
            json!({ "sprint_id": "s", "name": "Sprint 7", "committed": null, "completed": 8 }),
        )
        .expect("older sprint");
        assert_eq!(
            (older.committed_tickets, older.completed_tickets),
            (None, None)
        );
    }

    #[test]
    fn a_delete_answer_without_purge_after_still_parses() {
        // An older core answered `{ id, subtasks }` only.
        let old: DeletedTicketResponse =
            serde_json::from_value(json!({ "id": "t", "subtasks": 2 })).expect("old answer");
        assert_eq!(old.purge_after, None);
        let at = DateTime::parse_from_rfc3339("2026-12-09T10:00:00Z")
            .expect("time")
            .with_timezone(&Utc);
        let new = DeletedTicketResponse {
            purge_after: Some(at),
            ..old
        };
        assert_eq!(
            serde_json::to_value(&new).expect("serialise")["purge_after"],
            json!("2026-12-09T10:00:00Z")
        );
    }

    /// DND-17: a selection to the trash. The body takes the tickets and
    /// nothing else; the answer names what was deleted and what was not.
    #[test]
    fn a_bulk_delete_names_its_tickets_and_nothing_else() {
        let body = json!({ "ticket_ids": ["a", "b"] });
        let req: BulkDeleteTicketsRequest = serde_json::from_value(body.clone()).expect("body");
        assert_eq!(serde_json::to_value(&req).expect("serialise"), body);
        assert!(serde_json::from_value::<BulkDeleteTicketsRequest>(
            json!({ "ticket_ids": ["a"], "purge": true })
        )
        .is_err());
        assert!(serde_json::from_value::<BulkDeleteTicketsRequest>(json!({})).is_err());

        let answer = json!({
            "deleted": [{ "id": "a", "subtasks": 2, "purge_after": "2027-01-23T10:00:00Z" }],
            "failed": [{ "ticket_id": "b", "code": "ATH-AUTH-002", "message": "no",
                "reason": "subtasks_not_deletable" }]
        });
        let read: BulkDeleteTicketsResponse =
            serde_json::from_value(answer.clone()).expect("answer");
        assert_eq!(read.deleted[0].subtasks, 2);
        assert_eq!(
            read.failed[0].reason.as_deref(),
            Some("subtasks_not_deletable")
        );
        assert_eq!(serde_json::to_value(&read).expect("serialise"), answer);
    }

    #[test]
    fn a_trash_row_purges_retention_days_after_its_delete() {
        let deleted_at = DateTime::parse_from_rfc3339("2026-11-09T10:00:00Z")
            .expect("time")
            .with_timezone(&Utc);
        let row = TrashedTicketResponse {
            id: "t".into(),
            key: "WEB-12".into(),
            title: "Title".into(),
            project_id: "p".into(),
            project_key: "WEB".into(),
            project_name: "Web".into(),
            deleted_at,
            deleted_by: None,
            deleted_by_name: None,
            purge_after: deleted_at + chrono::Duration::days(TICKET_TRASH_RETENTION_DAYS),
            subtasks: 1,
        };
        let json = serde_json::to_value(&row).expect("serialise");
        assert_eq!(json["purge_after"], json!("2026-12-09T10:00:00Z"));
        assert_eq!(json["deleted_by"], json!(null));
        let back: TrashedTicketResponse = serde_json::from_value(json).expect("parse");
        assert_eq!(back, row);
    }

    /// G-047: a project in the trash as the wire carries it, purged after
    /// the ticket trash's retention, and every answer of the project trash
    /// with the schema the gateway documents it with.
    #[test]
    fn a_trashed_project_purges_with_the_ticket_trash_and_has_a_schema() {
        use utoipa::PartialSchema;
        let deleted_at = DateTime::parse_from_rfc3339("2026-12-17T10:00:00Z")
            .expect("time")
            .with_timezone(&Utc);
        let row = TrashedProjectResponse {
            id: "p".into(),
            key: "WEB".into(),
            name: "Web".into(),
            color: None,
            archived: false,
            deleted_at,
            deleted_by: None,
            deleted_by_name: None,
            purge_after: deleted_at + chrono::Duration::days(TICKET_TRASH_RETENTION_DAYS),
            tickets: 12,
        };
        let json = serde_json::to_value(&row).expect("serialise");
        assert_eq!(json["purge_after"], json!("2027-01-16T10:00:00Z"));
        assert_eq!(json["tickets"], json!(12));
        let back: TrashedProjectResponse = serde_json::from_value(json).expect("parse");
        assert_eq!(back, row);
        let row = serde_json::to_value(TrashedProjectResponse::schema()).expect("row");
        assert_eq!(
            row["properties"]["deleted_by"]["type"],
            json!(["string", "null"])
        );
        for schema in [
            DeletedProjectResponse::schema(),
            RestoredProjectResponse::schema(),
            PurgedProjectResponse::schema(),
        ] {
            let schema = serde_json::to_value(schema).expect("schema");
            assert!(schema["properties"]["tickets"].is_object(), "{schema}");
        }
        const { assert!(PROJECT_TRASH_LIST_MAX > 0) };
    }

    /// G-113: the page of "my time" as the wire carries it, and its schema
    /// (the gateway documents the route with it).
    #[test]
    fn my_time_is_a_page_of_bookings_with_their_tickets_and_the_stretchs_total() {
        use utoipa::PartialSchema;
        let page = MyWorkLogsPage {
            data: vec![MyWorkLogResponse {
                log: WorkLogResponse {
                    id: "w1".into(),
                    ticket_id: "t1".into(),
                    user_id: "u1".into(),
                    minutes: 45,
                    started_at: "2026-11-25T09:30:00+00:00".into(),
                    note: None,
                    created_at: "2026-11-25T10:15:00+00:00".into(),
                },
                ticket_key: "WEB-12".into(),
                ticket_title: "Login".into(),
                project_id: "p1".into(),
            }],
            meta: MyWorkLogsMeta {
                next_cursor: None,
                limit: MY_WORK_LOGS_DEFAULT_LIMIT,
                total_minutes: 45,
            },
        };
        let wire = serde_json::to_value(&page).expect("page");
        assert_eq!(wire["data"][0]["log"]["minutes"], 45);
        assert_eq!(wire["data"][0]["ticket_key"], "WEB-12");
        assert_eq!(wire["meta"]["total_minutes"], 45);
        assert!(wire["meta"]["next_cursor"].is_null());
        let back: MyWorkLogsPage = serde_json::from_value(wire).expect("back");
        assert_eq!(back, page);

        let schema = serde_json::to_value(MyWorkLogsPage::schema()).expect("schema");
        assert!(schema["properties"]["data"].is_object(), "{schema}");
        assert!(schema["properties"]["meta"].is_object(), "{schema}");

        // The stretch is required; the page parameters are not.
        let query: MyWorkLogsQuery = serde_json::from_value(serde_json::json!({
            "from": "2026-11-23T00:00:00Z",
            "to": "2026-11-30T00:00:00Z",
        }))
        .expect("query");
        assert_eq!((query.limit, query.cursor), (None, None));
        assert!(
            serde_json::from_value::<MyWorkLogsQuery>(serde_json::json!({
                "from": "2026-11-23T00:00:00Z",
            }))
            .is_err()
        );
        const { assert!(MY_WORK_LOGS_DEFAULT_LIMIT <= MY_WORK_LOGS_MAX_LIMIT) };
    }

    #[test]
    fn the_trash_answers_have_an_openapi_schema() {
        use utoipa::PartialSchema;
        // The gateway documents the trash routes with these (`ok!`).
        let page = serde_json::to_value(TicketTrashPage::schema()).expect("page");
        assert!(page["properties"]["data"].is_object(), "{page}");
        assert!(page["properties"]["meta"].is_object(), "{page}");
        let row = serde_json::to_value(TrashedTicketResponse::schema()).expect("row");
        assert_eq!(
            row["properties"]["deleted_by"]["type"],
            json!(["string", "null"])
        );
        for schema in [
            RestoredTicketResponse::schema(),
            PurgedTicketResponse::schema(),
            DeletedTicketResponse::schema(),
        ] {
            let schema = serde_json::to_value(schema).expect("schema");
            assert!(schema["properties"]["subtasks"].is_object(), "{schema}");
        }
    }

    /// P10: `check_secrets` is additive. A create without it reads as
    /// before and is forwarded as sent (no `null` for it); with it, it
    /// round-trips; the body still refuses what it does not know.
    #[test]
    fn check_secrets_is_additive() {
        let body = json!({ "project_id": "p", "title": "t", "description": "", "priority": "low" });
        let req: CreateTicketRequest = serde_json::from_value(body.clone()).expect("create");
        assert_eq!(req.check_secrets, None);
        assert_eq!(serde_json::to_value(&req).expect("serialise"), body);
        let checked = json!({
            "project_id": "p", "title": "t", "description": "", "priority": "low",
            "check_secrets": true
        });
        let req: CreateTicketRequest = serde_json::from_value(checked.clone()).expect("checked");
        assert_eq!(req.check_secrets, Some(true));
        assert_eq!(serde_json::to_value(&req).expect("serialise"), checked);
        assert!(serde_json::from_value::<CreateTicketRequest>(json!({
            "project_id": "p", "title": "t", "description": "", "priority": "low",
            "check_secret": true
        }))
        .is_err());
    }

    fn ticket(id: &str, sprint_id: Option<&str>) -> JsonValue {
        json!({
            "id": id, "project_id": "p", "sequence": 7, "title": "t", "description": "",
            "ticket_type": "task", "status": "open", "status_category": "open",
            "priority": "medium", "assignee_id": null, "reporter_id": "u",
            "sla_policy_id": null, "parent_ticket_id": null, "sprint_id": sprint_id,
            "milestone_id": null, "team_id": null, "adhoc_field_ids": [],
            "story_points": null, "triage_category": null, "triage_reason": null,
            "triaged_at": null, "first_response_at": null, "resolved_at": null,
            "due_date": null, "start_date": null, "sla_breached": false,
            "custom_values": {}, "board_rank": null, "handoff_from": null,
            "status_entered_by": null, "effective_due": null, "attachment_count": 0,
            "open_blocker_count": 0, "version": 3, "created_at": "2026-11-23T10:00:00Z",
            "updated_at": "2026-11-23T10:05:00Z"
        })
    }

    /// P10: a sprint plan answers its tickets as they are now, in the
    /// request's order; one an unassign left alone keeps its `sprint_id`.
    #[test]
    fn a_sprint_plan_answers_its_tickets() {
        let wire = json!({ "tickets": [ticket("a", Some("s")), ticket("b", Some("other"))] });
        let answer: AssignTicketsResponse = serde_json::from_value(wire.clone()).expect("answer");
        let ids: Vec<&str> = answer.tickets.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(answer.tickets[1].sprint_id.as_deref(), Some("other"));
        assert_eq!(serde_json::to_value(&answer).expect("serialise"), wire);
    }

    /// G-052: the open blockers ride on every ticket; an older core leaves
    /// them out, which reads as none.
    #[test]
    fn open_blockers_are_a_count_an_older_core_leaves_out() {
        let mut wire = ticket("a", None);
        wire["open_blocker_count"] = json!(2);
        let read: TicketResponse = serde_json::from_value(wire.clone()).expect("ticket");
        assert_eq!(read.open_blocker_count, 2);
        assert_eq!(serde_json::to_value(&read).expect("serialise"), wire);
        let mut older = ticket("b", None);
        older
            .as_object_mut()
            .expect("object")
            .remove("open_blocker_count");
        let read: TicketResponse = serde_json::from_value(older).expect("older ticket");
        assert_eq!(read.open_blocker_count, 0);
    }

    /// G-042: the close names the original and may carry its base; the
    /// undo names the status to go back to and whether the link goes.
    /// Both refuse a field they do not know, as every request does.
    #[test]
    fn a_close_as_a_duplicate_and_its_undo_say_what_they_need() {
        let close: CloseAsDuplicateRequest =
            serde_json::from_value(json!({ "original_id": "o" })).expect("close");
        assert_eq!(close.expected, None);
        assert_eq!(
            serde_json::to_value(&close).expect("serialise"),
            json!({ "original_id": "o" })
        );
        let based: CloseAsDuplicateRequest =
            serde_json::from_value(json!({ "original_id": "o", "expected": { "status": "open" } }))
                .expect("close with a base");
        assert_eq!(
            based.expected.and_then(|e| e.status).as_deref(),
            Some("open")
        );
        assert!(serde_json::from_value::<CloseAsDuplicateRequest>(
            json!({ "original_id": "o", "status": "done" })
        )
        .is_err());
        let undo: UndoCloseAsDuplicateRequest = serde_json::from_value(json!({
            "original_id": "o", "status": "in_progress", "unlink": true,
            "expected": { "status": "done" }
        }))
        .expect("undo");
        assert!(undo.unlink);
        assert_eq!(undo.status, "in_progress");
        assert!(serde_json::from_value::<UndoCloseAsDuplicateRequest>(
            json!({ "original_id": "o", "status": "open" })
        )
        .is_err());
        // The answer: the ticket, its link with the original in full, and
        // what an undo sends back.
        let answer: CloseAsDuplicateResponse = serde_json::from_value(json!({
            "ticket": ticket("d", None),
            "link": {
                "relation": "duplicates", "ticket": ticket("o", None),
                "created_at": "2026-12-17T00:00:00Z", "created_by": "u"
            },
            "previous_status": "in_progress",
            "link_created": true
        }))
        .expect("answer");
        assert_eq!(answer.link.relation, LinkRelation::Duplicates);
        assert_eq!(answer.link.ticket.id, "o");
        assert!(answer.link_created);
        assert_ne!(DUPLICATE_CLOSED_REASON, DUPLICATE_CYCLE_REASON);
        assert_ne!(DUPLICATE_CYCLE_REASON, DUPLICATE_NO_STATUS_REASON);
    }
}
