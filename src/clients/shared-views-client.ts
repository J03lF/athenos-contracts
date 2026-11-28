import type {
  CreateSharedViewRequest,
  SharedViewListResponse,
  SharedViewResponse,
  UpdateSharedViewRequest,
} from '../payloads/shared-views';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

/**
 * Shared views API surface (G-081): the ticket views of a workspace and of
 * its teams.
 *
 * Every route is membership-checked: a workspace or view the caller cannot
 * see answers 403, whether or not it exists. A view holds filters only;
 * the tickets it shows are read with the caller's own rights.
 */
export class SharedViewsApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  /** Every view the caller reads, with what they may add. */
  list(workspaceId: string): Promise<SharedViewListResponse> {
    return this.http
      .get<ApiEnvelope<SharedViewListResponse>>(`/work/workspaces/${workspaceId}/shared-views`)
      .then(unwrap);
  }

  create(workspaceId: string, body: CreateSharedViewRequest): Promise<SharedViewResponse> {
    return this.http
      .post<ApiEnvelope<SharedViewResponse>>(`/work/workspaces/${workspaceId}/shared-views`, body)
      .then(unwrap);
  }

  /** On the version the edit was made from; another one answers 409. */
  update(id: string, body: UpdateSharedViewRequest): Promise<SharedViewResponse> {
    return this.http
      .patch<ApiEnvelope<SharedViewResponse>>(`/work/shared-views/${id}`, body)
      .then(unwrap);
  }

  delete(id: string): Promise<void> {
    return this.http.delete(`/work/shared-views/${id}`).then(() => undefined);
  }
}
