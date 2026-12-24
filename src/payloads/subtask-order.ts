/**
 * The order of a ticket's subtasks (DND-20). Generated from
 * `rust/athenos-contracts/src/subtask_order.rs` by ts-rs; the limit below
 * mirrors the constant there.
 *
 * Every response is wrapped as `{ data: … }`. One order per ticket, the same
 * for everybody; a project's own order (`board_rank`) never moves with it.
 * Subtasks nobody ordered stand in the order they were made, a new one last.
 */

/** The subtasks a ticket's own order holds at most; a move with more is a `400`. */
export const SUBTASKS_ORDERED_MAX = 1000;

export type { MoveSubtaskRequest } from '../generated/subtask_order/MoveSubtaskRequest';
export type { SubtaskOrderResponse } from '../generated/subtask_order/SubtaskOrderResponse';
