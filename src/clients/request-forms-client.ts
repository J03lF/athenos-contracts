import type {
  CustomerRequestStatus,
  PublicRequestForm,
  RequestFormResponse,
  SetRequestFormRequest,
  SubmitCustomerRequest,
  SubmittedCustomerRequest,
  TicketCustomer,
  TicketCustomerLinkResponse,
  TicketCustomerResponse,
} from '../payloads/request-forms';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

/**
 * The public side of customer requests (CMP-7): the form and the status
 * page. No session; every refusal that has to do with the key is the same
 * 404.
 */
export class PublicRequestsApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  form(key: string): Promise<PublicRequestForm> {
    return this.http
      .get<ApiEnvelope<PublicRequestForm>>(`/public/request-forms/${encodeURIComponent(key)}`)
      .then(unwrap);
  }

  /** The answer carries the status key, this once. */
  submit(key: string, body: SubmitCustomerRequest): Promise<SubmittedCustomerRequest> {
    return this.http
      .post<
        ApiEnvelope<SubmittedCustomerRequest>
      >(`/public/request-forms/${encodeURIComponent(key)}/requests`, body)
      .then(unwrap);
  }

  /** A read; the key is in the body so that no log and no referer has it. */
  status(statusKey: string): Promise<CustomerRequestStatus> {
    return this.http
      .post<ApiEnvelope<CustomerRequestStatus>>('/public/requests/status', {
        status_key: statusKey,
      })
      .then(unwrap);
  }

  /** The answer is the status with the new reply in it. */
  reply(statusKey: string, message: string): Promise<CustomerRequestStatus> {
    return this.http
      .post<ApiEnvelope<CustomerRequestStatus>>('/public/requests/reply', {
        status_key: statusKey,
        message,
      })
      .then(unwrap);
  }
}

/**
 * The team's side of customer requests (CMP-7): a project's form (owners
 * and admins, 403 for anyone else, the read included) and a ticket's
 * customer.
 */
export class RequestFormsApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  private form(projectId: string): string {
    return `/work/projects/${projectId}/request-form`;
  }

  private customerPath(ticketId: string): string {
    return `/work/tickets/${ticketId}/customer`;
  }

  /** A project without a form answers one that is off, `version` 0. */
  get(projectId: string): Promise<RequestFormResponse> {
    return this.http
      .get<ApiEnvelope<RequestFormResponse>>(this.form(projectId))
      .then(unwrap);
  }

  /** The whole form, on the version it was read with; another one is 409. */
  set(projectId: string, body: SetRequestFormRequest): Promise<RequestFormResponse> {
    return this.http
      .put<ApiEnvelope<RequestFormResponse>>(this.form(projectId), body)
      .then(unwrap);
  }

  /** A new address; the old one is dead at once. */
  renewKey(projectId: string): Promise<RequestFormResponse> {
    return this.http
      .post<ApiEnvelope<RequestFormResponse>>(`${this.form(projectId)}/key`, {})
      .then(unwrap);
  }

  /** Whoever reads the ticket; `null` when it is no customer request. */
  customer(ticketId: string): Promise<TicketCustomer | null> {
    return this.http
      .get<ApiEnvelope<TicketCustomerResponse>>(this.customerPath(ticketId))
      .then((envelope) => envelope.data.customer);
  }

  /** A new status link, shown once; the old one is dead at once. */
  renewLink(ticketId: string): Promise<TicketCustomerLinkResponse> {
    return this.http
      .post<ApiEnvelope<TicketCustomerLinkResponse>>(`${this.customerPath(ticketId)}/link`, {})
      .then(unwrap);
  }

  /** The status link opens nothing any more. */
  revokeLink(ticketId: string): Promise<TicketCustomer | null> {
    return this.http
      .delete<ApiEnvelope<TicketCustomerResponse>>(`${this.customerPath(ticketId)}/link`)
      .then((envelope) => envelope.data.customer);
  }
}
