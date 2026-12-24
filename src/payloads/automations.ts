/**
 * What a project does by itself (CMP-5). Generated from
 * `rust/athenos-contracts/src/automations.rs` by ts-rs; the values below
 * mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Three switches, off until
 * somebody turns them on: finish a parent with its last subtask, start it
 * with a subtask, and one notice about a ticket that waits too long in a
 * status. A move is made with the rights of whoever turned the switch on;
 * its feed line names nobody and says `metadata.via.automation`
 * (`ParentMove`).
 */

/** The key in `metadata.via` of a status change an automation made. */
export const VIA_AUTOMATION = 'automation';

/** The days a ticket may wait before somebody is reminded. */
export const WAITING_DAYS_MIN = 1;
export const WAITING_DAYS_MAX = 90;

/** `400` reason of a status a ticket does not wait in (finished, or gone). */
export const WAITING_STATUS_REASON = 'waiting_status';

export type { AutomationSwitch } from '../generated/automations/AutomationSwitch';
export type { ParentMove } from '../generated/automations/ParentMove';
export type { ProjectAutomationsResponse } from '../generated/automations/ProjectAutomationsResponse';
export type { UpdateProjectAutomationsRequest } from '../generated/automations/UpdateProjectAutomationsRequest';
export type { WaitingReminder } from '../generated/automations/WaitingReminder';
