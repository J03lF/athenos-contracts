import type {
  ProjectSlaTargetsResponse,
  SetProjectSlaTargetsRequest,
} from '../payloads/sla-targets';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

/**
 * A project's service targets (CMP-11). Whoever reads the project reads
 * them; writing asks for `workspace.settings.edit`.
 */
export class SlaTargetsApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  get(projectId: string): Promise<ProjectSlaTargetsResponse> {
    return this.http
      .get<ApiEnvelope<ProjectSlaTargetsResponse>>(`/work/projects/${projectId}/sla-targets`)
      .then(unwrap);
  }

  /** All of them at once, on the version they were read at. */
  set(projectId: string, body: SetProjectSlaTargetsRequest): Promise<ProjectSlaTargetsResponse> {
    return this.http
      .put<ApiEnvelope<ProjectSlaTargetsResponse>>(`/work/projects/${projectId}/sla-targets`, body)
      .then(unwrap);
  }
}
