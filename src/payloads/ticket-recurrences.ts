/**
 * Repeating tickets (CMP-9). Generated from
 * `rust/athenos-contracts/src/ticket_recurrences.rs` by ts-rs; the reasons
 * below mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Days are calendar days
 * (`YYYY-MM-DD`) in the recurrence's own zone.
 *
 * On each day of the rule the core creates a new ticket from the original
 * as it is on that day, with the rights of whoever set the recurrence
 * (`set_by`). The first one always comes after the day it was set. When it
 * cannot, the recurrence pauses and says why; setting it again goes on. A
 * guest is told of none.
 */

/** `409` reason of a recurrence for a ticket a customer wrote. */
export const TICKET_RECURRENCE_CUSTOMER_REASON = 'ticket_recurrence_customer_request';
/** `400` reason of a rule with no day left after today. */
export const TICKET_RECURRENCE_NO_DAY_REASON = 'ticket_recurrence_no_day';

export type { SetTicketRecurrenceRequest } from '../generated/ticket_recurrences/SetTicketRecurrenceRequest';
export type { TicketRecurrencePause } from '../generated/ticket_recurrences/TicketRecurrencePause';
export type { TicketRecurrenceResponse } from '../generated/ticket_recurrences/TicketRecurrenceResponse';
export type { TicketRecurrenceStateResponse } from '../generated/ticket_recurrences/TicketRecurrenceStateResponse';
