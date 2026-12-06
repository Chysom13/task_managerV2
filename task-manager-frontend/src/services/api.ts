import axios, {
  AxiosError,
  type AxiosInstance,
  type InternalAxiosRequestConfig,
} from "axios";

const API_URL = import.meta.env.VITE_API_URL;

export const TOKEN_KEY = "task_manager_token";
export const AUTH_UNAUTHORIZED_EVENT = "auth:unauthorized";
export const AUTH_LOGOUT_EVENT = "auth:logout";

export type AuthFailureReason = "session-expired" | "signed-out";

interface RetryableRequestConfig extends InternalAxiosRequestConfig {
  _retry?: boolean;
  _skipAuthRefresh?: boolean;
  _staleRetried?: boolean;
}

interface RefreshResponse {
  access_token: string;
  token_type: string;
}

const api = axios.create({
  baseURL: API_URL,
  headers: {
    "Content-Type": "application/json",
  },
  withCredentials: true,
});

let refreshPromise: Promise<string> | null = null;
let refreshFailureNotified = false;
let authChannel: BroadcastChannel | null = null;
let sessionEpoch = 0;

function getAuthChannel(): BroadcastChannel | null {
  if (typeof BroadcastChannel === "undefined") return null;
  if (!authChannel) {
    authChannel = new BroadcastChannel("taskflow-auth");
  }
  return authChannel;
}

export function getSessionEpoch(): number {
  return sessionEpoch;
}

export function bumpSessionEpoch(): number {
  sessionEpoch += 1;
  refreshFailureNotified = false;
  refreshPromise = null;
  return sessionEpoch;
}

export function getAccessToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function setAccessToken(token: string, broadcast = true): void {
  localStorage.setItem(TOKEN_KEY, token);
  refreshFailureNotified = false;
  if (broadcast) {
    try {
      getAuthChannel()?.postMessage({ type: "token-refreshed", token });
    } catch {
      // ignore
    }
  }
}

export function clearAccessToken(): void {
  localStorage.removeItem(TOKEN_KEY);
}

export function notifyAuthFailure(reason: AuthFailureReason): void {
  if (refreshFailureNotified) return;
  refreshFailureNotified = true;
  clearAccessToken();
  window.dispatchEvent(
    new CustomEvent<AuthFailureReason>(AUTH_UNAUTHORIZED_EVENT, {
      detail: reason,
    })
  );
}

export function resetAuthFailureNotification(): void {
  refreshFailureNotified = false;
}



function shouldAttemptRefresh(config: RetryableRequestConfig | undefined): boolean {
  if (!config) return false;
  if (config._retry || config._skipAuthRefresh) return false;

  const url = config.url ?? "";
  if (url.includes("/auth/login") || url.includes("/auth/register")) return false;
  if (url.includes("/auth/refresh")) return false;
  if (url.includes("/auth/logout")) return false;
  return true;
}

async function requestRefreshToken(
  client: AxiosInstance,
  epoch: number
): Promise<string> {
  const response = await client.post<RefreshResponse>(
    "/auth/refresh",
    undefined,
    {
      _skipAuthRefresh: true,
      headers: {
        "Content-Type": "application/json",
      },
    } as RetryableRequestConfig
  );

  const token = response.data?.access_token;
  if (!token || typeof token !== "string") {
    throw new Error("Invalid refresh response");
  }

  // A logout/logout-all/forced session invalidation may have happened while
  // the refresh request was in flight. Never restore a logged-out session.
  if (epoch !== sessionEpoch || getAccessToken() === null) {
    throw new Error("Refresh invalidated by session change");
  }

  setAccessToken(token);
  return token;
}

function getRequestAuthToken(
  config: RetryableRequestConfig | undefined
): string | null {
  const header = config?.headers?.Authorization;
  if (typeof header !== "string") return null;
  return header.startsWith("Bearer ") ? header.slice(7) : null;
}

async function runSingleFlightRefresh(failedToken?: string | null): Promise<string> {
  if (refreshPromise) return refreshPromise;
  const epoch = sessionEpoch;

  let runPromise: Promise<string> = Promise.reject(new Error("uninitialized"));
  runPromise = (async () => {
    try {
      if (epoch !== sessionEpoch) {
        throw new Error("Refresh invalidated by session change");
      }

      const currentBefore = getAccessToken();
      if (currentBefore && failedToken && currentBefore !== failedToken) {
        return currentBefore;
      }

      if (
        typeof navigator !== "undefined" &&
        typeof navigator.locks?.request === "function"
      ) {
        return await navigator.locks.request(
          "taskflow-auth-refresh",
          async () => {
            if (epoch !== sessionEpoch) {
              throw new Error("Refresh invalidated by session change");
            }
            const tokenAfterLock = getAccessToken();
            if (tokenAfterLock && failedToken && tokenAfterLock !== failedToken) {
              return tokenAfterLock;
            }
            if (getAccessToken() === null) {
              throw new Error("Refresh invalidated by session change");
            }
            return requestRefreshToken(api, epoch);
          }
        );
      }

      if (getAccessToken() === null) {
        throw new Error("Refresh invalidated by session change");
      }
      return await requestRefreshToken(api, epoch);
    } finally {
      if (refreshPromise === runPromise) {
        refreshPromise = null;
      }
    }
  })();

  refreshPromise = runPromise;
  return runPromise;
}

export async function refreshAccessToken(
  failedToken?: string | null
): Promise<string> {
  return runSingleFlightRefresh(failedToken);
}

api.interceptors.request.use((config) => {
  const token = getAccessToken();
  if (token) {
    config.headers.Authorization = `Bearer ${token}`;
  }
  return config;
});

api.interceptors.response.use(
  (response) => response,
  async (error: AxiosError) => {
    const status = error.response?.status;
    const config = error.config as RetryableRequestConfig | undefined;

    if (status !== 401 || !shouldAttemptRefresh(config)) {
      return Promise.reject(error);
    }

    const originalRequest = config as RetryableRequestConfig;
    const requestToken = getRequestAuthToken(originalRequest);
    const currentToken = getAccessToken();

    // Another tab/request may have already refreshed. Retry once with the
    // current token before attempting a refresh. Count this as the single
    // allowed retry to avoid infinite/duplicate retry loops.
    if (
      !originalRequest._retry &&
      !originalRequest._staleRetried &&
      currentToken &&
      requestToken &&
      currentToken !== requestToken
    ) {
      originalRequest._staleRetried = true;
      originalRequest._retry = true;
      originalRequest.headers = originalRequest.headers ?? {};
      originalRequest.headers.Authorization = `Bearer ${currentToken}`;
      return api(originalRequest);
    }

    originalRequest._retry = true;

    try {
      const newToken = await refreshAccessToken(requestToken);
      originalRequest.headers = originalRequest.headers ?? {};
      originalRequest.headers.Authorization = `Bearer ${newToken}`;
      return api(originalRequest);
    } catch (refreshError) {
      const refreshStatus = axios.isAxiosError(refreshError)
        ? refreshError.response?.status
        : undefined;
      const invalidated =
        refreshError instanceof Error &&
        refreshError.message === "Refresh invalidated by session change";

      if (invalidated) {
        return Promise.reject(refreshError);
      }

      // Clear session only on confirmed auth failures. Network/5xx refresh
      // failures are surfaced to callers without forcing logout.
      if (refreshStatus === 401 || refreshStatus === 403) {
        notifyAuthFailure("session-expired");
      }

      return Promise.reject(refreshError);
    }
  }
);

export default api;
