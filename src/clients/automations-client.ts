import type {
  ProjectAutomationsResponse,
  UpdateProjectAutomationsRequest,
} from '../payloads/automations';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

function of(projectId: string): string {
  return `/work/projects/${projectId}/automations`;
}

/**
 * What a project does by itself (CMP-5): whoever reads the project reads
 * it, `project.edit` changes it.
 */
export class AutomationsApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  get(projectId: string): Promise<ProjectAutomationsResponse> {
    return this.http.get<ApiEnvelope<ProjectAutomationsResponse>>(of(projectId)).then(unwrap);
  }

  /** On the version the change was made from; another one answers 409. */
  update(
    projectId: string,
    body: UpdateProjectAutomationsRequest,
  ): Promise<ProjectAutomationsResponse> {
    return this.http.put<ApiEnvelope<ProjectAutomationsResponse>>(of(projectId), body).then(unwrap);
  }
}
