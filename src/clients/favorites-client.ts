import type {
  CreateFavoriteRequest,
  FavoriteListResponse,
  ReorderFavoritesRequest,
} from '../payloads/favorites';
import type { AthenosHttpClient } from '../http';

interface ApiEnvelope<T> {
  data: T;
}

function unwrap<T>(envelope: ApiEnvelope<T>): T {
  return envelope.data;
}

/**
 * Favourites API surface (G-089): the caller's own favourites in one
 * workspace. Every route is membership-checked (403 for a workspace the
 * caller is not in); every write answers the whole list, in its order.
 */
export class FavoritesApiClient {
  constructor(private readonly http: AthenosHttpClient) {}

  /** The caller's favourites there, filtered to what they may still read. */
  list(workspaceId: string): Promise<FavoriteListResponse> {
    return this.http
      .get<ApiEnvelope<FavoriteListResponse>>(`/work/workspaces/${workspaceId}/favorites`)
      .then(unwrap);
  }

  /** Star a target; one that is a favourite already answers the list as it is. */
  add(workspaceId: string, body: CreateFavoriteRequest): Promise<FavoriteListResponse> {
    return this.http
      .post<ApiEnvelope<FavoriteListResponse>>(`/work/workspaces/${workspaceId}/favorites`, body)
      .then(unwrap);
  }

  /** The named favourites first, in this order; the others after them. */
  reorder(workspaceId: string, body: ReorderFavoritesRequest): Promise<FavoriteListResponse> {
    return this.http
      .put<ApiEnvelope<FavoriteListResponse>>(`/work/workspaces/${workspaceId}/favorites`, body)
      .then(unwrap);
  }

  remove(workspaceId: string, favoriteId: string): Promise<FavoriteListResponse> {
    return this.http
      .delete<ApiEnvelope<FavoriteListResponse>>(
        `/work/workspaces/${workspaceId}/favorites/${favoriteId}`
      )
      .then(unwrap);
  }
}
