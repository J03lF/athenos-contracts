//! The order of a ticket's subtasks (DND-20). The gateway parses request
//! bodies with these types before forwarding; the TypeScript in
//! `src/generated/subtask_order/` is generated from them (see
//! `tests/ts_bindings.rs`). Request bodies refuse unknown fields.
//!
//! - `GET   /work/tickets/:id/subtask-order`: the order.
//! - `PATCH /work/tickets/:id/subtask-order`: puts one subtask beside
//!   another ([`MoveSubtaskRequest`]).
//!
//! Both answer the whole order ([`SubtaskOrderResponse`]), wrapped as
//! `{ "data": … }`.
//!
//! A ticket's subtasks have one order, the same for everybody, and it is
//! the ticket's own: the order of a project (`board_rank`, what the board
//! and the backlog show) never moves with it, and a subtask of another
//! project has its place like any other. Until somebody orders them they
//! stand in the order they were made; one made later stands last.
//!
//! Permissions (`crate::policy`): whoever reads the ticket reads the order;
//! `ticket.edit` on the ticket writes it, and an archived project refuses.
//! A guest of single projects is told of the subtasks in those projects
//! alone, in their order. Personal access keys open neither route.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// The subtasks a ticket's own order holds at most. A ticket with more
/// keeps the order they were made in: a move answers `400`.
pub const SUBTASKS_ORDERED_MAX: usize = 1000;

/// The subtasks of a ticket in their order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "subtask_order/")]
pub struct SubtaskOrderResponse {
    /// The ids of the subtasks the reader sees, first to last. None in the
    /// trash.
    pub child_ids: Vec<String>,
}

/// `PATCH /work/tickets/:id/subtask-order`: the subtask goes directly in
/// front of or after another one. Name exactly one of `before` and `after`.
///
/// Like a drag in the backlog (`RankTicketRequest`) it needs no base: the
/// last one wins, and moves of two people at once both hold. When one of
/// the two is not a subtask of the ticket any more, or not one the caller
/// sees, the answer is a `409` `ATH-RES-003` with the order as it is now
/// (`details.current`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "subtask_order/")]
pub struct MoveSubtaskRequest {
    /// The subtask that moves.
    pub ticket_id: String,
    /// The subtask it goes directly in front of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<String>,
    /// The subtask it goes directly after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<String>,
}
