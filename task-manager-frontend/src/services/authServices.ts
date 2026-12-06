import type { InternalAxiosRequestConfig } from "axios";

import api, { clearAccessToken, setAccessToken } from "./api";

import type {
  AuthResponse,
  LoginPayload,
  RegisterPayload,
  UpdateProfilePayload,
  UserProfile,
} from "../types/auth";

type NoRefreshConfig = InternalAxiosRequestConfig & { _skipAuthRefresh?: boolean };

const noRefresh: NoRefreshConfig = { _skipAuthRefresh: true } as NoRefreshConfig;

export interface RegisterResult {
  user: UserProfile | AuthResponse["user"];
  cleanupWarning?: string;
}

const authService = {
  async register(payload: RegisterPayload): Promise<RegisterResult> {
    const response = await api.post<AuthResponse>("/auth/register", payload, noRefresh);

    // Preserve existing register-to-login flow: registration should not leave an
    // authenticated browser session behind. Backend sets a refresh cookie on
    // register; revoke/clear it best-effort. Never expose the refresh token.
    let cleanupWarning: string | undefined;
    try {
      await api.post("/auth/logout", undefined, noRefresh);
    } catch {
      cleanupWarning =
        "Your account was created, but we couldn't confirm browser session cleanup. If you're on a shared device, clear site cookies before signing in.";
    } finally {
      clearAccessToken();
    }

    return { user: response.data.user, cleanupWarning };
  },

  async login(payload: LoginPayload): Promise<AuthResponse> {
    const response = await api.post<AuthResponse>("/auth/login", payload, noRefresh);
    setAccessToken(response.data.access_token);
    return response.data;
  },

  async refresh(): Promise<string> {
    const response = await api.post<{ access_token: string; token_type: string }>(
      "/auth/refresh",
      undefined,
      noRefresh
    );
    setAccessToken(response.data.access_token);
    return response.data.access_token;
  },

  async getCurrentUser(): Promise<UserProfile> {
    const response = await api.get<UserProfile>("/auth/me");
    return response.data;
  },

  async updateProfile(payload: UpdateProfilePayload): Promise<UserProfile> {
    const response = await api.patch<UserProfile>("/auth/profile", payload);
    return response.data;
  },

  async logout(): Promise<void> {
    try {
      await api.post("/auth/logout", undefined, noRefresh);
    } finally {
      clearAccessToken();
    }
  },

  async logoutAll(): Promise<void> {
    try {
      await api.post("/auth/logout-all", undefined, noRefresh);
    } finally {
      clearAccessToken();
    }
  },

  clearLocalSession(): void {
    clearAccessToken();
  },
};

export default authService;
