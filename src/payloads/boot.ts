import type { AuthSessionResponse } from './auth';
import type { BootFacts } from '../generated/boot/BootFacts';

/**
 * The boot answer of the refresh (P9a): `POST /auth/refresh?boot=1`.
 *
 * `BootFacts` and the query's name are generated from
 * `rust/athenos-contracts/src/boot.rs` (ts-rs); the envelope around them
 * stays hand-written like the rest of the session's (`AuthSession` is not
 * generated yet) and mirrors `athenos_contracts::boot::AuthBootResponse`.
 */
export type { BootFacts } from '../generated/boot/BootFacts';
export { BOOT_PARAM, BOOT_PARAM_VALUE } from '../generated/boot/boot-constants';

/**
 * The refresh's answer with the boot facts beside `data` (as a list's
 * `meta` sits beside its `data`). `boot` is absent from an edge before
 * P9a, from a plain refresh and from every refused one: then read the four
 * parts as without it. A part that is `null` was not read in time: read
 * that one yourself; `null` never means "empty" or "not needed".
 */
export interface AuthBootResponse extends AuthSessionResponse {
  boot?: BootFacts;
}
