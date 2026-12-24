/**
 * A project's service targets (CMP-11): how long the first response and the
 * resolution of a ticket may take, per priority. Generated from
 * `rust/athenos-contracts/src/sla_targets.rs` by ts-rs; the limits below
 * mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Ids are UUID strings,
 * timestamps RFC 3339.
 *
 * Off until somebody switches them on; only tickets raised since count
 * (`applies_from`), around the clock. A ticket names the target it counts
 * against in `sla_policy_id`. A write on an older version answers `409`
 * `ATH-RES-003` with the targets as they are now (`details.current`).
 */

/** The shortest target, in minutes. */
export const SLA_TARGET_MIN_MINUTES = 5;
/** The longest target, in minutes: 365 days. */
export const SLA_TARGET_MAX_MINUTES = 365 * 24 * 60;

export type { ProjectSlaTarget } from '../generated/sla_targets/ProjectSlaTarget';
export type { ProjectSlaTargetsResponse } from '../generated/sla_targets/ProjectSlaTargetsResponse';
export type { SetProjectSlaTargetsRequest } from '../generated/sla_targets/SetProjectSlaTargetsRequest';
export type { SlaTarget } from '../generated/sla_targets/SlaTarget';
