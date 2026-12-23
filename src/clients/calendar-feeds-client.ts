import type {
  CalendarFeedCreatedResponse,
  CalendarFeedRemovedResponse,
  CalendarFeedStatusResponse,
  CreateCalendarFeedRequest,
} from '../payloads/calendar-feeds';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

function of(workspaceId: string): string {
  return `/user/calendar-feed?workspace_id=${encodeURIComponent(workspaceId)}`;
}

/**
 * Calendar link API surface (CMP-19): the caller's own link in a workspace.
 * Only with a session. What a link shows is read by calendar apps, not here.
 */
export class CalendarFeedsApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  /**
   * The caller's link there, `feed: null` when there is none; `elsewhere`
   * holds those in their other workspaces.
   */
  status(workspaceId: string): Promise<CalendarFeedStatusResponse> {
    return this.http.get<ApiEnvelope<CalendarFeedStatusResponse>>(of(workspaceId)).then(unwrap);
  }

  /**
   * Make a link with the current password; one there was ends with it. The
   * answer holds its address, once.
   */
  create(body: CreateCalendarFeedRequest): Promise<CalendarFeedCreatedResponse> {
    return this.http
      .post<ApiEnvelope<CalendarFeedCreatedResponse>>('/user/calendar-feed', body)
      .then(unwrap);
  }

  /** Remove the link; it shows nothing from the next request on. */
  remove(workspaceId: string): Promise<CalendarFeedRemovedResponse> {
    return this.http
      .delete<ApiEnvelope<CalendarFeedRemovedResponse>>(of(workspaceId))
      .then(unwrap);
  }
}
