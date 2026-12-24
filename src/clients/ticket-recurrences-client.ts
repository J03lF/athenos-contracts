import type {
  SetTicketRecurrenceRequest,
  TicketRecurrenceResponse,
  TicketRecurrenceStateResponse,
} from '../payloads/ticket-recurrences';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

function of(ticketId: string): string {
  return `/work/tickets/${ticketId}/recurrence`;
}

/**
 * Repeating tickets API surface (CMP-9): whoever reads a ticket reads how
 * it repeats, a guest of none; writing asks for `ticket.edit` on it and
 * `ticket.create` in its project.
 */
export class TicketRecurrencesApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  get(ticketId: string): Promise<TicketRecurrenceStateResponse> {
    return this.http.get<ApiEnvelope<TicketRecurrenceStateResponse>>(of(ticketId)).then(unwrap);
  }

  /** On the version the change was made from; another one answers 409. */
  set(ticketId: string, body: SetTicketRecurrenceRequest): Promise<TicketRecurrenceResponse> {
    return this.http.put<ApiEnvelope<TicketRecurrenceResponse>>(of(ticketId), body).then(unwrap);
  }

  /** The ticket repeats no more, also when it never did. */
  remove(ticketId: string): Promise<void> {
    return this.http.delete(of(ticketId)).then(() => undefined);
  }
}
