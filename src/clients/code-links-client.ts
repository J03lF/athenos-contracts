import type {
  CodeConnectionCreatedResponse,
  CodeConnectionResponse,
  CodeConnectionSecretResponse,
  CodeDeliveriesResponse,
  CreateCodeConnectionRequest,
  TicketCodeLinksResponse,
  UpdateCodeConnectionRequest,
  WorkspaceCodeConnectionsResponse,
} from '../payloads/code-links';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

/**
 * Code connections API surface (G-021): the GitHub webhooks a workspace
 * receives, and the branches, commits and pull requests of a ticket.
 *
 * The connections are the owners' and admins' (403 for anyone else, reads
 * included). A ticket's links are read with the ticket.
 */
export class CodeLinksApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  private base(workspaceId: string): string {
    return `/work/workspaces/${workspaceId}/code-connections`;
  }

  list(workspaceId: string): Promise<WorkspaceCodeConnectionsResponse> {
    return this.http
      .get<ApiEnvelope<WorkspaceCodeConnectionsResponse>>(this.base(workspaceId))
      .then(unwrap);
  }

  /** The answer carries the secret, this once. */
  create(
    workspaceId: string,
    body: CreateCodeConnectionRequest,
  ): Promise<CodeConnectionCreatedResponse> {
    return this.http
      .post<ApiEnvelope<CodeConnectionCreatedResponse>>(this.base(workspaceId), body)
      .then(unwrap);
  }

  /** On the version the edit was made from; another one answers 409. */
  update(
    workspaceId: string,
    id: string,
    body: UpdateCodeConnectionRequest,
  ): Promise<CodeConnectionResponse> {
    return this.http
      .patch<ApiEnvelope<CodeConnectionResponse>>(`${this.base(workspaceId)}/${id}`, body)
      .then(unwrap);
  }

  /** Its links and its log go with it. */
  delete(workspaceId: string, id: string): Promise<void> {
    return this.http.delete(`${this.base(workspaceId)}/${id}`).then(() => undefined);
  }

  /** A new secret, shown once; the old one stops at once. */
  rotateSecret(workspaceId: string, id: string): Promise<CodeConnectionSecretResponse> {
    return this.http
      .post<ApiEnvelope<CodeConnectionSecretResponse>>(`${this.base(workspaceId)}/${id}/secret`, {})
      .then(unwrap);
  }

  deliveries(workspaceId: string, id: string): Promise<CodeDeliveriesResponse> {
    return this.http
      .get<ApiEnvelope<CodeDeliveriesResponse>>(`${this.base(workspaceId)}/${id}/deliveries`)
      .then(unwrap);
  }

  /** The branches, commits and pull requests that name the ticket. */
  ticketLinks(ticketId: string): Promise<TicketCodeLinksResponse> {
    return this.http
      .get<ApiEnvelope<TicketCodeLinksResponse>>(`/work/tickets/${ticketId}/code-links`)
      .then(unwrap);
  }
}
