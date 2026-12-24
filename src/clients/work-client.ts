import type {
  AssignTicketRequest,
  BulkDeleteTicketsRequest,
  BulkDeleteTicketsResponse,
  BulkUpdateTicketsRequest,
  BulkUpdateTicketsResponse,
  AssignTicketsRequest,
  AssignTicketsResponse,
  AddWorkLogRequest,
  CompleteSprintRequest,
  UpdateSprintRequest,
  UpdateWorkLogRequest,
  UpdateSprintResponse,
  CreateMilestoneRequest,
  MilestoneResponse,
  UpdateMilestoneRequest,
  WorkLogListResponse,
  WorkLogResponse,
  MyWorkLogsPage,
  MyWorkLogsQuery,
  TimeReportEntriesPage,
  TimeReportEntriesQuery,
  TimeReportSummary,
  TimeReportSummaryQuery,
  ProjectReportResponse,
  FlowMetricsResponse,
  DeletedTicketResponse,
  PurgedTicketResponse,
  RestoredTicketResponse,
  DeletedProjectResponse,
  PurgedProjectResponse,
  RestoredProjectResponse,
  TrashedProjectResponse,
  TicketTrashQuery,
  TrashedTicketResponse,
  CreateLabelRequest,
  LabelAssignmentResponse,
  CreateProjectRequest,
  CreateSprintRequest,
  CreateTicketLinkRequest,
  CloseAsDuplicateRequest,
  CloseAsDuplicateResponse,
  UndoCloseAsDuplicateRequest,
  CreateTicketRequest,
  InboxEntryResponse,
  InboxQuery,
  InboxResponse,
  LabelResponse,
  LinkRelation,
  ListProjectsQuery,
  PerUserListQuery,
  ListTicketsQuery,
  ProjectResponse,
  SetLabelsRequest,
  UpdateLabelRequest,
  WorkActivityEntryResponse,
  SprintBurnDownResponse,
  SprintResponse,
  TicketLinkResponse,
  TicketResponse,
  TriageTicketRequest,
  TicketWatcherListResponse,
  UpdateCustomValuesRequest,
  UpdateProjectRequest,
  UpdateTicketRequest,
  TicketEdit,
  AddTicketCommentRequest,
  CommentReactionKind,
  MoveTicketRequest,
  RankTicketRequest,
  MoveTicketProjectRequest,
  MoveTicketProjectResponse,
  TicketCommentResponse,
  TicketCommentsQuery,
  UpdateTicketStatusRequest,
  WatchStateResponse,
  WorkStatsResponse,
} from '../payloads/work';
import type { CreateReminderRequest, InboxNotice } from '../payloads/notices';
import type { TicketWriteResponse } from '../payloads/status-rules';
import type { MoveSubtaskRequest, SubtaskOrderResponse } from '../payloads/subtask-order';
import type { Page, TicketSummary, WorkspaceSprintsQuery } from '../payloads/ticket-list';
import type { ProjectStatsQuery, ProjectStatsResponse } from '../payloads/project-stats';
import type { TicketChangesResponse } from '../payloads/ticket-changes';
import type { AthenosHttpClient, RequestOptions } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

/**
 * A sprint plan's answer: the tickets from a core with P10, `null` for the
 * empty `204` of an older one (the HTTP client gives `undefined` or `null`).
 */
function plannedTickets(
  envelope: ApiEnvelope<AssignTicketsResponse> | null | undefined,
): AssignTicketsResponse | null {
  return envelope && Array.isArray(envelope.data?.tickets) ? envelope.data : null;
}

/** `?workspace_id=…`, or nothing without a workspace. */
function workspaceQs(workspaceId: string | null | undefined): string {
  return workspaceId ? `?workspace_id=${encodeURIComponent(workspaceId)}` : '';
}

function perUserQs(q: PerUserListQuery): string {
  const params = new URLSearchParams();
  if (q.limit != null) params.set('limit', String(q.limit));
  if (q.workspace_id) params.set('workspace_id', q.workspace_id);
  const qs = params.toString();
  return qs ? `?${qs}` : '';
}

export class WorkApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  // ---------- Projects ----------
  /** Without `workspace_id`: every workspace the caller belongs to. */
  listProjects(query: ListProjectsQuery = {}): Promise<ProjectResponse[]> {
    const qs = query.workspace_id
      ? `?workspace_id=${encodeURIComponent(query.workspace_id)}`
      : '';
    return this.http
      .get<ApiEnvelope<ProjectResponse[]>>(`/work/projects${qs}`)
      .then(unwrap);
  }
  /**
   * The projects at a glance (B2, W7-P): per project the tickets per status
   * category, points, people with open work, overdue/due-soon and the last
   * change. `workspace_id` for a workspace's projects, `project_id` for one.
   * `time_zone`: the reader's, whose days the due dates are judged by.
   */
  projectStats(
    query: ProjectStatsQuery = {},
    init: RequestOptions = {},
  ): Promise<ProjectStatsResponse> {
    const params = new URLSearchParams();
    if (query.workspace_id) params.set('workspace_id', query.workspace_id);
    if (query.project_id) params.set('project_id', query.project_id);
    if (query.time_zone) params.set('time_zone', query.time_zone);
    const qs = params.toString() ? `?${params.toString()}` : '';
    return this.http
      .get<ApiEnvelope<ProjectStatsResponse>>(`/work/projects/stats${qs}`, {
        signal: init.signal,
      })
      .then(unwrap);
  }
  /**
   * Which tickets of the workspace changed since `since` (B5, W7-P); without
   * it, only the cursor of now. Browsers usually take the gateway's stream
   * (`ticketStreamPath`) instead of asking this themselves.
   */
  ticketChanges(
    workspaceId: string,
    since?: string,
    init: RequestOptions = {},
  ): Promise<TicketChangesResponse> {
    const qs = since ? `?since=${encodeURIComponent(since)}` : '';
    return this.http
      .get<ApiEnvelope<TicketChangesResponse>>(
        `/work/workspaces/${encodeURIComponent(workspaceId)}/ticket-changes${qs}`,
        { signal: init.signal },
      )
      .then(unwrap);
  }
  createProject(body: CreateProjectRequest): Promise<ProjectResponse> {
    return this.http
      .post<ApiEnvelope<ProjectResponse>>('/work/projects', body)
      .then(unwrap);
  }

  // ---------- Inbox ----------
  /**
   * What has happened on the tickets the caller is involved in, newest
   * first. Relevance is decided by the server: it needs the watcher table
   * and ticket ownership, neither of which the client has.
   */
  /**
   * `inbox(20)` still works; `inbox({ limit, workspace_id })` keeps it to
   * one workspace (403 for a non-member).
   */
  inbox(arg?: number | PerUserListQuery): Promise<InboxEntryResponse[]> {
    const q: PerUserListQuery = typeof arg === 'number' ? { limit: arg } : (arg ?? {});
    return this.http
      .get<ApiEnvelope<InboxEntryResponse[]>>(`/work/inbox${perUserQs(q)}`)
      .then(unwrap);
  }

  /**
   * The inbox with the caller's digests beside its entries (W5-A), for an
   * unread badge that counts both in one request: `digests` uses the same
   * read state as the entries (`inbox_state`, by `id` and `created_at`).
   */
  inboxWithDigests(q: Omit<InboxQuery, 'with_digests'> = {}): Promise<InboxResponse> {
    const params = new URLSearchParams(perUserQs(q).slice(1));
    params.set('with_digests', 'true');
    return this.http.get<InboxResponse>(`/work/inbox?${params.toString()}`);
  }

  /**
   * The inbox with the caller's digests and their notices beside its
   * entries (CMP-15): all three are read and archived by the same rules.
   */
  inboxWithNotices(
    q: Omit<InboxQuery, 'with_digests' | 'with_notices'> = {},
  ): Promise<InboxResponse> {
    const params = new URLSearchParams(perUserQs(q).slice(1));
    params.set('with_digests', 'true');
    params.set('with_notices', 'true');
    return this.http.get<InboxResponse>(`/work/inbox?${params.toString()}`);
  }

  /**
   * Show the caller a ticket, or a notice of their inbox, again later
   * (CMP-10). A person has one reminder of a ticket still to come: a new one
   * takes its place. Answers the notice that will show, its `created_at` the
   * time it does.
   */
  createReminder(body: CreateReminderRequest): Promise<InboxNotice> {
    return this.http.post<ApiEnvelope<InboxNotice>>('/work/reminders', body).then(unwrap);
  }
  /** The caller's own reminders still to come, the next one first. */
  reminders(q: Omit<PerUserListQuery, 'limit'> = {}): Promise<InboxNotice[]> {
    return this.http
      .get<ApiEnvelope<InboxNotice[]>>(`/work/reminders${perUserQs(q)}`)
      .then(unwrap);
  }
  /** Take one back. */
  deleteReminder(id: string): Promise<void> {
    return this.http.delete<void>(`/work/reminders/${encodeURIComponent(id)}`);
  }

  /**
   * Recent work changes from the audit trail, newest first: only projects
   * and tickets the caller can open; one workspace's with `workspaceId`
   * (403 for a non-member), else every workspace the caller is in.
   * `activity({ limit, workspace_id })` still works.
   */
  activity(
    workspaceId?: string | null,
    limit?: number,
    init?: RequestOptions,
  ): Promise<WorkActivityEntryResponse[]>;
  activity(query: PerUserListQuery): Promise<WorkActivityEntryResponse[]>;
  activity(
    arg?: string | null | PerUserListQuery,
    limit?: number,
    init: RequestOptions = {},
  ): Promise<WorkActivityEntryResponse[]> {
    const q: PerUserListQuery =
      arg !== null && typeof arg === 'object'
        ? arg
        : { ...(arg ? { workspace_id: arg } : {}), ...(limit != null ? { limit } : {}) };
    return this.http
      .get<ApiEnvelope<WorkActivityEntryResponse[]>>(`/work/activity${perUserQs(q)}`, {
        signal: init.signal,
      })
      .then(unwrap);
  }

  /**
   * Open and in-progress tickets and the project count, for the dashboard:
   * one workspace's with `workspaceId` (403 for a non-member), else every
   * workspace the caller is in.
   */
  stats(workspaceId?: string | null, init: RequestOptions = {}): Promise<WorkStatsResponse> {
    return this.http
      .get<ApiEnvelope<WorkStatsResponse>>(`/work/stats${workspaceQs(workspaceId)}`, {
        signal: init.signal,
      })
      .then(unwrap);
  }

  /** The caller's assigned tickets, as full tickets; scoped like `stats`. */
  myTickets(workspaceId?: string | null, init: RequestOptions = {}): Promise<TicketResponse[]> {
    return this.http
      .get<ApiEnvelope<TicketResponse[]>>(`/work/my-tickets${workspaceQs(workspaceId)}`, {
        signal: init.signal,
      })
      .then(unwrap);
  }

  // ---------- Tickets ----------
  listTickets(query: ListTicketsQuery = {}): Promise<TicketResponse[]> {
    const params = new URLSearchParams();
    if (query.project_id) params.set('project_id', query.project_id);
    if (query.workspace_id) params.set('workspace_id', query.workspace_id);
    const qs = params.toString() ? `?${params.toString()}` : '';
    return this.http
      .get<ApiEnvelope<TicketResponse[]>>(`/work/tickets${qs}`)
      .then(unwrap);
  }
  /**
   * One page of tickets (step 3.9): the server's filters and sort, `limit`
   * per page and the `meta.next_cursor` of the page before as `cursor`.
   * `fields: 'full'` answers whole tickets, else summaries (no description,
   * custom values or triage reason).
   */
  listTicketPage(
    query: ListTicketsQuery & { fields: 'full' },
    init?: RequestOptions,
  ): Promise<Page<TicketResponse>>;
  listTicketPage(query: ListTicketsQuery, init?: RequestOptions): Promise<Page<TicketSummary>>;
  listTicketPage(
    query: ListTicketsQuery,
    init: RequestOptions = {},
  ): Promise<Page<TicketResponse> | Page<TicketSummary>> {
    const params = new URLSearchParams();
    for (const [key, value] of Object.entries(query)) {
      if (value !== undefined && value !== null && value !== '') params.set(key, String(value));
    }
    // A page is asked for by naming its size: without any list parameter
    // the server answers the old whole list.
    if (!params.has('limit') && !params.has('cursor')) params.set('limit', '50');
    return this.http.get<Page<TicketResponse>>(`/work/tickets?${params.toString()}`, {
      signal: init.signal,
    });
  }
  createTicket(body: CreateTicketRequest): Promise<TicketResponse> {
    return this.http
      .post<ApiEnvelope<TicketResponse>>('/work/tickets', body)
      .then(unwrap);
  }
  /** One ticket by id — for deep links that open before the list loads. */
  getTicket(id: string): Promise<TicketResponse> {
    return this.http
      .get<ApiEnvelope<TicketResponse>>(`/work/tickets/${id}`)
      .then(unwrap);
  }
  /**
   * Content patch. Omitted keys are left alone; an explicit `null` clears a
   * nullable field. Send a `TicketEdit` (patch + `expected` per changed
   * field, labels/watchers as set operations); a stale base answers `409`
   * `ATH-RES-003` with the current ticket in `details.current`. The bare
   * `UpdateTicketRequest` is accepted during rollout stage A.
   */
  updateTicket(id: string, body: TicketEdit | UpdateTicketRequest): Promise<TicketResponse> {
    return this.http
      .patch<ApiEnvelope<TicketResponse>>(`/work/tickets/${id}`, body)
      .then(unwrap);
  }
  /**
   * Delete a ticket: it moves, with its subtasks, to the workspace's trash
   * for `TICKET_TRASH_RETENTION_DAYS` days (`purge_after`), where the
   * workspace's owners and admins can restore it (N-19). Its reporter, or
   * whoever may delete any ticket.
   */
  deleteTicket(id: string): Promise<DeletedTicketResponse> {
    return this.http
      .delete<ApiEnvelope<DeletedTicketResponse>>(`/work/tickets/${id}`)
      .then(unwrap);
  }
  /**
   * Delete several tickets at once, at most 200, each as `deleteTicket`
   * would. Answers per ticket: check `failed`. One below another of them
   * goes along with it and is named in neither list.
   */
  deleteTickets(
    body: BulkDeleteTicketsRequest,
  ): Promise<BulkDeleteTicketsResponse> {
    return this.http
      .post<ApiEnvelope<BulkDeleteTicketsResponse>>(
        '/work/tickets/bulk/delete',
        body,
      )
      .then(unwrap);
  }

  // ---------- Ticket trash (N-19) ----------
  /**
   * One page of the workspace's ticket trash, newest deletion first: the
   * tickets deleted on their own, each with the subtasks it took along.
   * Pass the page before's `meta.next_cursor` as `cursor`. Owners and
   * admins only (`403` otherwise).
   */
  listTicketTrash(
    workspaceId: string,
    query: TicketTrashQuery = {},
    init: RequestOptions = {},
  ): Promise<Page<TrashedTicketResponse>> {
    const params = new URLSearchParams();
    if (query.limit != null) params.set('limit', String(query.limit));
    if (query.cursor) params.set('cursor', query.cursor);
    const qs = params.toString() ? `?${params.toString()}` : '';
    return this.http.get<Page<TrashedTicketResponse>>(
      `/work/workspaces/${encodeURIComponent(workspaceId)}/ticket-trash${qs}`,
      { signal: init.signal },
    );
  }
  /**
   * Bring a ticket back from the trash, with the subtasks deleted along
   * with it, at a new version. A ticket that is not a deleted root, or
   * whose parent is in the trash, is a `409` (`details.reason`
   * `TICKET_NOT_IN_TRASH_REASON`, `TICKET_NOT_TRASH_ROOT_REASON`,
   * `TICKET_PARENT_IN_TRASH_REASON`); an archived project's is the `409`
   * `PROJECT_ARCHIVED_CODE`. Owners and admins only.
   */
  restoreTicket(id: string): Promise<RestoredTicketResponse> {
    return this.http
      .post<ApiEnvelope<RestoredTicketResponse>>(
        `/work/tickets/${encodeURIComponent(id)}/restore`,
        {},
      )
      .then(unwrap);
  }
  /**
   * Remove a ticket from the trash for good now, with its subtasks,
   * comments and attachments; there is no undo. A ticket that is not a
   * deleted root is a `409` (`TICKET_NOT_IN_TRASH_REASON`,
   * `TICKET_NOT_TRASH_ROOT_REASON`); an archived project's is the `409`
   * `PROJECT_ARCHIVED_CODE`. Owners and admins only.
   */
  purgeTicket(id: string): Promise<PurgedTicketResponse> {
    return this.http
      .post<ApiEnvelope<PurgedTicketResponse>>(
        `/work/tickets/${encodeURIComponent(id)}/purge`,
        {},
      )
      .then(unwrap);
  }
  /**
   * Apply one patch to many tickets. Answers per ticket — check `failed`.
   */
  updateTickets(
    body: BulkUpdateTicketsRequest,
  ): Promise<BulkUpdateTicketsResponse> {
    return this.http
      .post<ApiEnvelope<BulkUpdateTicketsResponse>>('/work/tickets/bulk', body)
      .then(unwrap);
  }
  /**
   * A status write. The answer keeps the envelope (W4-K): `data` is the
   * ticket, `warnings` what a WIP limit warns about (absent when nothing).
   * An approval refused is `409` `approval_*`, a blocking limit `409`
   * `wip_limit_reached` (owners and admins may send `wip_override`).
   */
  updateTicketStatus(
    id: string,
    body: UpdateTicketStatusRequest,
  ): Promise<TicketWriteResponse> {
    return this.http.patch<TicketWriteResponse>(`/work/tickets/${id}/status`, body);
  }
  /**
   * The newest comments on a ticket (one page, `COMMENT_PAGE_DEFAULT_LIMIT`
   * of them), oldest first. A thread with more needs
   * `listTicketCommentPage` to reach the older ones.
   */
  listTicketComments(id: string): Promise<TicketCommentResponse[]> {
    return this.http
      .get<ApiEnvelope<TicketCommentResponse[]>>(`/work/tickets/${id}/comments`)
      .then(unwrap);
  }

  /**
   * One page of a ticket's comments (G-164): without `cursor` the newest
   * ones, with the `meta.next_cursor` of a page as `cursor` the ones
   * before it. `data` is oldest first; `meta.next_cursor` is `null` once
   * the ticket's first comment is in the page.
   */
  listTicketCommentPage(
    id: string,
    query: TicketCommentsQuery = {},
    init: RequestOptions = {},
  ): Promise<Page<TicketCommentResponse>> {
    const params = new URLSearchParams();
    if (query.limit != null) params.set('limit', String(query.limit));
    if (query.cursor) params.set('cursor', query.cursor);
    const qs = params.toString() ? `?${params.toString()}` : '';
    return this.http.get<Page<TicketCommentResponse>>(
      `/work/tickets/${encodeURIComponent(id)}/comments${qs}`,
      { signal: init.signal },
    );
  }

  addTicketComment(
    id: string,
    body: AddTicketCommentRequest,
  ): Promise<TicketCommentResponse> {
    return this.http
      .post<ApiEnvelope<TicketCommentResponse>>(`/work/tickets/${id}/comments`, body)
      .then(unwrap);
  }
  /** Change a comment's text. Its author only. */
  editTicketComment(
    ticketId: string,
    commentId: string,
    body: AddTicketCommentRequest,
  ): Promise<TicketCommentResponse> {
    return this.http
      .patch<ApiEnvelope<TicketCommentResponse>>(
        `/work/tickets/${ticketId}/comments/${commentId}`,
        body,
      )
      .then(unwrap);
  }
  /**
   * React to a comment (CMP-16), as the caller; `comment.create`. Its author
   * gets a notice, never a mail. Setting the same sign again changes nothing.
   */
  addCommentReaction(
    ticketId: string,
    commentId: string,
    reaction: CommentReactionKind,
  ): Promise<void> {
    return this.http
      .put(`/work/tickets/${ticketId}/comments/${commentId}/reactions/${reaction}`)
      .then(() => undefined);
  }
  /** Take one's own reaction back; the author's notice goes with the last. */
  removeCommentReaction(
    ticketId: string,
    commentId: string,
    reaction: CommentReactionKind,
  ): Promise<void> {
    return this.http
      .delete(`/work/tickets/${ticketId}/comments/${commentId}/reactions/${reaction}`)
      .then(() => undefined);
  }

  /** Remove a comment. Its author, or an operator. */
  deleteTicketComment(ticketId: string, commentId: string): Promise<void> {
    return this.http
      .delete(`/work/tickets/${ticketId}/comments/${commentId}`)
      .then(() => undefined);
  }

  /**
   * Move a ticket to another project of its workspace: a new key (the old
   * one keeps finding it); sprint and release are cleared (`moved.cleared`).
   * `ticket.edit` here and `ticket.create` there.
   */
  moveTicketToProject(
    id: string,
    body: MoveTicketProjectRequest,
  ): Promise<MoveTicketProjectResponse> {
    return this.http
      .post<ApiEnvelope<MoveTicketProjectResponse>>(`/work/tickets/${id}/project`, body)
      .then(unwrap);
  }
  /**
   * Board drag: target column and position in one request. Answers like
   * `updateTicketStatus`, with the envelope's `warnings`.
   */
  moveTicket(id: string, body: MoveTicketRequest): Promise<TicketWriteResponse> {
    return this.http.patch<TicketWriteResponse>(`/work/tickets/${id}/move`, body);
  }
  /**
   * Backlog drag (G-087): the ticket goes directly in front of or after
   * another ticket of its project, in the one order the board and the
   * backlog show. `409` when that neighbour left the project.
   */
  rankTicket(id: string, body: RankTicketRequest): Promise<TicketWriteResponse> {
    return this.http.patch<TicketWriteResponse>(`/work/tickets/${id}/rank`, body);
  }
  /** The subtasks of a ticket in their own order (DND-20), as far as the reader sees them. */
  getSubtaskOrder(id: string): Promise<SubtaskOrderResponse> {
    return this.http
      .get<ApiEnvelope<SubtaskOrderResponse>>(`/work/tickets/${id}/subtask-order`)
      .then(unwrap);
  }
  /**
   * A subtask goes directly in front of or after another one of the ticket
   * `id` (DND-20); no project's order moves. Answers the new order; `409`
   * when one of the two is not a subtask of it any more.
   */
  moveSubtask(id: string, body: MoveSubtaskRequest): Promise<SubtaskOrderResponse> {
    return this.http
      .patch<ApiEnvelope<SubtaskOrderResponse>>(`/work/tickets/${id}/subtask-order`, body)
      .then(unwrap);
  }
  /**
   * Hand a ticket to someone (or nobody). The new assignee counts against
   * a WIP limit per person on the ticket's status (W4-K): `warnings` in
   * the envelope, or `409` `wip_limit_reached` (owners and admins may send
   * `wip_override`).
   */
  assignTicket(
    id: string,
    body: AssignTicketRequest,
  ): Promise<TicketWriteResponse> {
    return this.http.patch<TicketWriteResponse>(`/work/tickets/${id}/assign`, body);
  }
  /** Any workspace member but a guest. */
  triageTicket(id: string, body: TriageTicketRequest): Promise<TicketResponse> {
    return this.http
      .patch<ApiEnvelope<TicketResponse>>(`/work/tickets/${id}/triage`, body)
      .then(unwrap);
  }
  updateTicketCustomValues(
    id: string,
    body: UpdateCustomValuesRequest,
  ): Promise<TicketResponse> {
    return this.http
      .patch<ApiEnvelope<TicketResponse>>(
        `/work/tickets/${id}/custom-values`,
        body,
      )
      .then(unwrap);
  }
  updateProject(id: string, body: UpdateProjectRequest): Promise<ProjectResponse> {
    return this.http
      .patch<ApiEnvelope<ProjectResponse>>(`/work/projects/${id}`, body)
      .then(unwrap);
  }
  // ---------- Project trash (G-047) ----------
  /**
   * Move a project, with its live tickets, to the workspace's trash for
   * `TICKET_TRASH_RETENTION_DAYS` days (`purge_after`), where the
   * workspace's owners and admins can restore it. Owners and admins only
   * (`project.delete`); an archived project too.
   */
  deleteProject(id: string): Promise<DeletedProjectResponse> {
    return this.http
      .delete<ApiEnvelope<DeletedProjectResponse>>(
        `/work/projects/${encodeURIComponent(id)}`,
      )
      .then(unwrap);
  }
  /**
   * The projects in the workspace's trash, newest deletion first (at most
   * `PROJECT_TRASH_LIST_MAX`). Owners and admins only (`403` otherwise).
   */
  listProjectTrash(
    workspaceId: string,
    init: RequestOptions = {},
  ): Promise<TrashedProjectResponse[]> {
    return this.http
      .get<ApiEnvelope<TrashedProjectResponse[]>>(
        `/work/workspaces/${encodeURIComponent(workspaceId)}/project-trash`,
        { signal: init.signal },
      )
      .then(unwrap);
  }
  /**
   * Bring a project back from the trash with the tickets that went with
   * it, at a new version. One not in the trash is a `409`
   * (`details.reason` `TICKET_NOT_IN_TRASH_REASON`). Owners and admins only.
   */
  restoreProject(id: string): Promise<RestoredProjectResponse> {
    return this.http
      .post<ApiEnvelope<RestoredProjectResponse>>(
        `/work/projects/${encodeURIComponent(id)}/restore`,
        {},
      )
      .then(unwrap);
  }
  /**
   * Remove a project from the trash for good now, with its tickets,
   * sprints, releases and everything else of it; there is no undo. One not
   * in the trash is a `409` (`TICKET_NOT_IN_TRASH_REASON`). Owners and
   * admins only.
   */
  purgeProject(id: string): Promise<PurgedProjectResponse> {
    return this.http
      .post<ApiEnvelope<PurgedProjectResponse>>(
        `/work/projects/${encodeURIComponent(id)}/purge`,
        {},
      )
      .then(unwrap);
  }
  updateProjectCustomValues(
    id: string,
    body: UpdateCustomValuesRequest,
  ): Promise<ProjectResponse> {
    return this.http
      .patch<ApiEnvelope<ProjectResponse>>(
        `/work/projects/${id}/custom-values`,
        body,
      )
      .then(unwrap);
  }

  // ---------- Sprints ----------
  listSprintsForProject(projectId: string): Promise<SprintResponse[]> {
    return this.http
      .get<ApiEnvelope<SprintResponse[]>>(`/work/projects/${projectId}/sprints`)
      .then(unwrap);
  }
  /**
   * Every sprint of the workspace's projects in one answer (Q-029); `403`
   * for a non-member. `status` narrows (`upcoming,active,completed`).
   */
  listWorkspaceSprints(
    workspaceId: string,
    query: WorkspaceSprintsQuery = {},
    init: RequestOptions = {},
  ): Promise<SprintResponse[]> {
    const qs = query.status ? `?status=${encodeURIComponent(query.status)}` : '';
    return this.http
      .get<ApiEnvelope<SprintResponse[]>>(
        `/work/workspaces/${encodeURIComponent(workspaceId)}/sprints${qs}`,
        { signal: init.signal },
      )
      .then(unwrap);
  }
  /** The sprint running today, or `null` when none is. */
  currentSprint(projectId: string): Promise<SprintResponse | null> {
    return this.http
      .get<ApiEnvelope<SprintResponse | null>>(`/work/projects/${projectId}/sprints/current`)
      .then(unwrap);
  }
  createSprint(projectId: string, body: CreateSprintRequest): Promise<SprintResponse> {
    return this.http
      .post<ApiEnvelope<SprintResponse>>(`/work/projects/${projectId}/sprints`, body)
      .then(unwrap);
  }
  getSprint(id: string): Promise<SprintResponse> {
    return this.http.get<ApiEnvelope<SprintResponse>>(`/work/sprints/${id}`).then(unwrap);
  }
  startSprint(id: string): Promise<SprintResponse> {
    return this.http
      .post<ApiEnvelope<SprintResponse>>(`/work/sprints/${id}/start`)
      .then(unwrap);
  }
  /** Move a sprint's dates, optionally with the own due dates named. */
  updateSprint(id: string, body: UpdateSprintRequest): Promise<UpdateSprintResponse> {
    return this.http
      .post<ApiEnvelope<SprintResponse> & { moved_tickets?: number }>(
        `/work/sprints/${id}/update`,
        body
      )
      .then((res) => ({ sprint: unwrap(res), moved_tickets: res.moved_tickets ?? 0 }));
  }
  /** Complete a sprint; its unfinished tickets move as `body` says. */
  completeSprint(id: string, body: CompleteSprintRequest = {}): Promise<SprintResponse> {
    return this.http
      .post<ApiEnvelope<SprintResponse>>(`/work/sprints/${id}/complete`, body)
      .then(unwrap);
  }
  deleteSprint(id: string): Promise<void> {
    return this.http.post(`/work/sprints/${id}/delete`).then(() => undefined);
  }
  /**
   * Put tickets into a sprint. A core with P10 answers the tickets as they
   * are now; an older one answers `204` and this is `null`: read them again.
   */
  assignTicketsToSprint(
    id: string,
    body: AssignTicketsRequest,
  ): Promise<AssignTicketsResponse | null> {
    return this.http
      .post<ApiEnvelope<AssignTicketsResponse> | null | undefined>(`/work/sprints/${id}/assign`, body)
      .then(plannedTickets);
  }
  /** Take tickets back out of a sprint, into the backlog; answers as `assignTicketsToSprint`. */
  unassignTicketsFromSprint(
    id: string,
    body: AssignTicketsRequest,
  ): Promise<AssignTicketsResponse | null> {
    return this.http
      .post<
        ApiEnvelope<AssignTicketsResponse> | null | undefined
      >(`/work/sprints/${id}/unassign`, body)
      .then(plannedTickets);
  }
  // ---------- Work logs ----------
  listWorkLogs(ticketId: string): Promise<WorkLogListResponse> {
    return this.http
      .get<ApiEnvelope<WorkLogListResponse>>(`/work/tickets/${ticketId}/worklogs`)
      .then(unwrap);
  }
  addWorkLog(ticketId: string, body: AddWorkLogRequest): Promise<WorkLogResponse> {
    return this.http
      .post<ApiEnvelope<WorkLogResponse>>(`/work/tickets/${ticketId}/worklogs`, body)
      .then(unwrap);
  }
  /**
   * Change a booking (G-112). A field changed by someone else since
   * `expected` was read is a 409 `ATH-RES-003` with the booking as it is
   * now in `details.current`.
   */
  updateWorkLog(id: string, body: UpdateWorkLogRequest): Promise<WorkLogResponse> {
    return this.http.patch<ApiEnvelope<WorkLogResponse>>(`/work/worklogs/${id}`, body).then(unwrap);
  }
  deleteWorkLog(id: string): Promise<void> {
    return this.http.delete(`/work/worklogs/${id}`).then(() => undefined);
  }
  /**
   * The caller's own bookings in the workspace whose work began in
   * `[from, to)` (G-113), newest start first. Pass the page before's
   * `meta.next_cursor` as `cursor`; `meta.total_minutes` is the whole
   * stretch's, whatever the page.
   */
  listMyWorkLogs(
    workspaceId: string,
    query: MyWorkLogsQuery,
    init: RequestOptions = {},
  ): Promise<MyWorkLogsPage> {
    const params = new URLSearchParams({ from: query.from, to: query.to });
    if (query.limit != null) params.set('limit', String(query.limit));
    if (query.cursor) params.set('cursor', query.cursor);
    return this.http.get<MyWorkLogsPage>(
      `/work/workspaces/${encodeURIComponent(workspaceId)}/worklogs/mine?${params.toString()}`,
      { signal: init.signal },
    );
  }
  /**
   * The minutes per project and person in `[from, to)` (PLAN-10).
   * `people` says whose: everybody's with `time.report`, else the caller's.
   */
  getTimeReport(
    workspaceId: string,
    query: TimeReportSummaryQuery,
    init: RequestOptions = {},
  ): Promise<TimeReportSummary> {
    const params = new URLSearchParams({ from: query.from, to: query.to });
    return this.http.get<TimeReportSummary>(
      `/work/workspaces/${encodeURIComponent(workspaceId)}/worklogs/summary?${params.toString()}`,
      { signal: init.signal },
    );
  }
  /**
   * The bookings behind {@link getTimeReport}, newest start first, a page
   * at a time: pass the page before's `meta.next_cursor` as `cursor`.
   * `user_ids` naming anybody but the caller needs `time.report` (403).
   */
  listTimeReportEntries(
    workspaceId: string,
    query: TimeReportEntriesQuery,
    init: RequestOptions = {},
  ): Promise<TimeReportEntriesPage> {
    const params = new URLSearchParams({ from: query.from, to: query.to });
    if (query.project_ids) params.set('project_ids', query.project_ids);
    if (query.user_ids) params.set('user_ids', query.user_ids);
    if (query.limit != null) params.set('limit', String(query.limit));
    if (query.cursor) params.set('cursor', query.cursor);
    return this.http.get<TimeReportEntriesPage>(
      `/work/workspaces/${encodeURIComponent(workspaceId)}/worklogs/entries?${params.toString()}`,
      { signal: init.signal },
    );
  }

  // ---------- Releases ----------
  listMilestones(projectId: string): Promise<MilestoneResponse[]> {
    return this.http
      .get<ApiEnvelope<MilestoneResponse[]>>(`/work/projects/${projectId}/milestones`)
      .then(unwrap);
  }
  createMilestone(projectId: string, body: CreateMilestoneRequest): Promise<MilestoneResponse> {
    return this.http
      .post<ApiEnvelope<MilestoneResponse>>(`/work/projects/${projectId}/milestones`, body)
      .then(unwrap);
  }
  updateMilestone(id: string, body: UpdateMilestoneRequest): Promise<MilestoneResponse> {
    return this.http
      .patch<ApiEnvelope<MilestoneResponse>>(`/work/milestones/${id}`, body)
      .then(unwrap);
  }
  deleteMilestone(id: string): Promise<void> {
    return this.http.delete(`/work/milestones/${id}`).then(() => undefined);
  }

  /**
   * Burndown, velocity and flow for a project. `sprintId` picks the sprint
   * whose burndown is drawn; by default the running one, else the last
   * completed.
   */
  projectReport(projectId: string, sprintId?: string): Promise<ProjectReportResponse> {
    const query = sprintId ? `?sprint_id=${encodeURIComponent(sprintId)}` : '';
    return this.http
      .get<ApiEnvelope<ProjectReportResponse>>(`/work/projects/${projectId}/reports${query}`)
      .then(unwrap);
  }
  /**
   * A project's flow over the last `days` days (30, 90 or 180; the server
   * takes 30 when it is left out): cycle and lead time, throughput per
   * week and the work per status category each day (G-122).
   */
  projectFlowMetrics(
    projectId: string,
    days?: number,
    init: RequestOptions = {},
  ): Promise<FlowMetricsResponse> {
    const query = days != null ? `?days=${encodeURIComponent(String(days))}` : '';
    return this.http
      .get<ApiEnvelope<FlowMetricsResponse>>(
        `/work/projects/${encodeURIComponent(projectId)}/reports/flow-metrics${query}`,
        { signal: init.signal },
      )
      .then(unwrap);
  }
  sprintBurnDown(id: string): Promise<SprintBurnDownResponse> {
    return this.http
      .get<ApiEnvelope<SprintBurnDownResponse>>(`/work/sprints/${id}/burndown`)
      .then(unwrap);
  }

  // ---------- Labels ----------
  listLabelsForWorkspace(workspaceId: string): Promise<LabelResponse[]> {
    return this.http.get(`/work/workspaces/${workspaceId}/labels`);
  }
  createLabel(workspaceId: string, body: CreateLabelRequest): Promise<LabelResponse> {
    return this.http.post(`/work/workspaces/${workspaceId}/labels`, body);
  }
  listLabelsForTicket(ticketId: string): Promise<LabelResponse[]> {
    return this.http.get(`/work/tickets/${ticketId}/labels`);
  }
  setLabelsForTicket(ticketId: string, body: SetLabelsRequest): Promise<void> {
    return this.http.post(`/work/tickets/${ticketId}/labels/set`, body);
  }
  updateLabel(id: string, body: UpdateLabelRequest): Promise<LabelResponse> {
    return this.http.patch(`/work/labels/${id}`, body);
  }
  deleteLabel(id: string): Promise<void> {
    return this.http.post(`/work/labels/${id}/delete`);
  }
  /**
   * Every (ticket, label) pair in a workspace — one read for the chips and
   * the filter of a whole list or board.
   */
  listLabelAssignments(workspaceId: string): Promise<LabelAssignmentResponse[]> {
    return this.http.get(`/work/workspaces/${workspaceId}/labels/assignments`);
  }

  // ---------- Ticket links ----------
  /** Links on a ticket, each carrying the ticket on the other end. */
  listTicketLinks(ticketId: string): Promise<TicketLinkResponse[]> {
    return this.http
      .get<ApiEnvelope<TicketLinkResponse[]>>(`/work/tickets/${ticketId}/links`)
      .then(unwrap);
  }
  createTicketLink(
    ticketId: string,
    body: CreateTicketLinkRequest,
  ): Promise<TicketLinkResponse> {
    return this.http
      .post<ApiEnvelope<TicketLinkResponse>>(`/work/tickets/${ticketId}/links`, body)
      .then(unwrap);
  }
  deleteTicketLink(
    ticketId: string,
    toTicketId: string,
    relation: LinkRelation,
  ): Promise<void> {
    return this.http
      .delete<ApiEnvelope<{ deleted: boolean }>>(
        `/work/tickets/${ticketId}/links/${encodeURIComponent(relation)}/${encodeURIComponent(toTicketId)}`,
      )
      .then(() => undefined);
  }
  /**
   * Close a ticket as a duplicate of another of its workspace (G-042):
   * linked, moved into its project's first `done` status, its watchers
   * added to the original's. The answer carries what an undo sends.
   */
  closeAsDuplicate(
    ticketId: string,
    body: CloseAsDuplicateRequest,
  ): Promise<CloseAsDuplicateResponse> {
    return this.http
      .post<ApiEnvelope<CloseAsDuplicateResponse>>(
        `/work/tickets/${encodeURIComponent(ticketId)}/close-as-duplicate`,
        body,
      )
      .then(unwrap);
  }
  /**
   * Take a close as a duplicate back (G-042): the status before, the link
   * when the close made it, the watchers it added. Answers like
   * `updateTicketStatus`.
   */
  undoCloseAsDuplicate(
    ticketId: string,
    body: UndoCloseAsDuplicateRequest,
  ): Promise<TicketWriteResponse> {
    return this.http.post<TicketWriteResponse>(
      `/work/tickets/${encodeURIComponent(ticketId)}/close-as-duplicate/undo`,
      body,
    );
  }

  // ---------- Watchers ----------
  /** The watcher list plus whether the caller is on it. */
  listWatchers(ticketId: string): Promise<TicketWatcherListResponse> {
    return this.http
      .get<ApiEnvelope<TicketWatcherListResponse>>(`/work/tickets/${ticketId}/watchers`)
      .then(unwrap);
  }
  /**
   * Start watching, as the caller. Somebody else is added with
   * `addWatcher`; only they can take themselves off again.
   */
  watchTicket(ticketId: string): Promise<WatchStateResponse> {
    return this.http
      .put<ApiEnvelope<WatchStateResponse>>(`/work/tickets/${ticketId}/watchers/me`)
      .then(unwrap);
  }
  unwatchTicket(ticketId: string): Promise<WatchStateResponse> {
    return this.http
      .delete<ApiEnvelope<WatchStateResponse>>(`/work/tickets/${ticketId}/watchers/me`)
      .then(unwrap);
  }
  /**
   * Put somebody who reads the ticket's project on its watch list (CMP-15);
   * `ticket.edit`. They get a notice, once. `404` for everybody who does not
   * read the project. Answers the list; adding them again changes nothing.
   */
  addWatcher(ticketId: string, userId: string): Promise<TicketWatcherListResponse> {
    return this.http
      .put<ApiEnvelope<TicketWatcherListResponse>>(`/work/tickets/${ticketId}/watchers/${userId}`)
      .then(unwrap);
  }
}
