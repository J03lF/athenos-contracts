import type {
  CreateTextTemplateRequest,
  TextTemplateListResponse,
  TextTemplateResponse,
  UpdateTextTemplateRequest,
} from '../payloads/text-templates';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

function of(workspaceId: string, id?: string): string {
  const list = `/work/workspaces/${workspaceId}/text-templates`;
  return id === undefined ? list : `${list}/${id}`;
}

/**
 * Text templates API surface (CMP-12): a workspace's snippets and ticket
 * templates. Every member reads them, a guest an empty list; writing asks
 * for `ticket_types.manage`.
 */
export class TextTemplatesApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  /** Both kinds, by name, and whether the caller may change them. */
  list(workspaceId: string): Promise<TextTemplateListResponse> {
    return this.http.get<ApiEnvelope<TextTemplateListResponse>>(of(workspaceId)).then(unwrap);
  }

  create(workspaceId: string, body: CreateTextTemplateRequest): Promise<TextTemplateResponse> {
    return this.http.post<ApiEnvelope<TextTemplateResponse>>(of(workspaceId), body).then(unwrap);
  }

  /** On the version the edit was made from; another one answers 409. */
  update(
    workspaceId: string,
    id: string,
    body: UpdateTextTemplateRequest
  ): Promise<TextTemplateResponse> {
    return this.http
      .patch<ApiEnvelope<TextTemplateResponse>>(of(workspaceId, id), body)
      .then(unwrap);
  }

  delete(workspaceId: string, id: string): Promise<void> {
    return this.http.delete(of(workspaceId, id)).then(() => undefined);
  }
}
