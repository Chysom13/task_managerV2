import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useNavigate } from "react-router-dom";
import { toast } from "sonner";
import axios from "axios";

import authService from "../services/authServices";
import {
  AUTH_LOGOUT_EVENT,
  AUTH_UNAUTHORIZED_EVENT,
  bumpSessionEpoch,
  clearAccessToken,
  getAccessToken,
  resetAuthFailureNotification,
  setAccessToken,
} from "../services/api";
import type {
  LoginPayload,
  RegisterPayload,
  UpdateProfilePayload,
  User,
} from "../types/auth";
import { isNetworkAuthError } from "../utils/authErrors";
import { sanitizeRedirectPath } from "../utils/authRedirect";
import { AuthContext, type RegisterResult } from "./auth";

const SESSION_EXPIRED_MESSAGE =
  "Your session has expired. Please sign in again.";

type AuthBroadcast =
  | { type: "logout"; reason: "manual" | "expired" }
  | { type: "token-refreshed"; token: string };

function isUnauthorizedError(error: unknown): boolean {
  return axios.isAxiosError(error) && error.response?.status === 401;
}

function isCanceledRequest(error: unknown): boolean {
  if (typeof error !== "object" || error === null) return false;
  const candidate = error as { code?: string; name?: string };
  return (
    candidate.code === "ERR_CANCELED" ||
    candidate.name === "CanceledError" ||
    candidate.name === "AbortError"
  );
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const navigate = useNavigate();

  const [user, setUser] = useState<User | null>(null);
  const [loading, setLoading] = useState(true);

  const hasRestoredRef = useRef(false);
  const channelRef = useRef<BroadcastChannel | null>(null);

  const broadcast = useCallback((message: AuthBroadcast) => {
    try {
      channelRef.current?.postMessage(message);
    } catch {
      // Ignore broadcast failures; local state still updates.
    }
  }, []);

  const clearLocalAuthState = useCallback(
    (options?: { redirect?: boolean; sessionExpired?: boolean; from?: string }) => {
      const redirect = options?.redirect ?? true;
      bumpSessionEpoch();
      clearAccessToken();
      setUser(null);
      setLoading(false);
      if (redirect) {
        navigate("/login", {
          replace: true,
          state: {
            ...(options?.sessionExpired ? { sessionExpired: true } : {}),
            ...(options?.from ? { from: options.from } : {}),
          },
        });
      }
    },
    [navigate]
  );

  useEffect(() => {
    if (typeof BroadcastChannel === "undefined") return;
    const channel = new BroadcastChannel("taskflow-auth");
    channelRef.current = channel;

    channel.onmessage = (event: MessageEvent<AuthBroadcast>) => {
      const msg = event.data;
      if (!msg || typeof msg !== "object") return;

      if (msg.type === "logout") {
        const from =
          window.location.pathname.startsWith("/login") ||
          window.location.pathname.startsWith("/register")
            ? undefined
            : sanitizeRedirectPath(
                `${window.location.pathname}${window.location.search}${window.location.hash}`
              ) ?? undefined;

        bumpSessionEpoch();
        clearAccessToken();
        setUser(null);
        setLoading(false);
        toast.info(
          msg.reason === "expired"
            ? SESSION_EXPIRED_MESSAGE
            : "You have been signed out in another tab.",
          { id: msg.reason === "expired" ? "session-expired" : "signed-out-elsewhere" }
        );
        navigate("/login", {
          replace: true,
          state: {
            ...(msg.reason === "expired" ? { sessionExpired: true } : {}),
            ...(from ? { from } : {}),
          },
        });
        return;
      }

      if (msg.type === "token-refreshed" && typeof msg.token === "string") {
        // Store token for subsequent requests; don't expose refresh token.
        setAccessToken(msg.token, false);
      }
    };

    return () => {
      channel.close();
      if (channelRef.current === channel) channelRef.current = null;
    };
  }, [navigate]);

  useEffect(() => {
    function handleUnauthorized(event: Event) {
      const detail = (event as CustomEvent<"session-expired" | "signed-out">).detail;
      const from = sanitizeRedirectPath(
        `${window.location.pathname}${window.location.search}${window.location.hash}`
      ) ?? undefined;
      bumpSessionEpoch();
      clearAccessToken();
      setUser(null);
      setLoading(false);

      if (detail === "session-expired") {
        broadcast({ type: "logout", reason: "expired" });
        toast.error(SESSION_EXPIRED_MESSAGE, { id: "session-expired" });
        navigate("/login", {
          replace: true,
          state: { sessionExpired: true, ...(from ? { from } : {}) },
        });
        return;
      }

      // Signed-out is handled by the local logout flow to avoid duplicate toasts.
      navigate("/login", {
        replace: true,
        state: from ? { from } : undefined,
      });
    }

    window.addEventListener(AUTH_UNAUTHORIZED_EVENT, handleUnauthorized as EventListener);
    window.addEventListener(AUTH_LOGOUT_EVENT, handleUnauthorized as EventListener);
    return () => {
      window.removeEventListener(
        AUTH_UNAUTHORIZED_EVENT,
        handleUnauthorized as EventListener
      );
      window.removeEventListener(AUTH_LOGOUT_EVENT, handleUnauthorized as EventListener);
    };
  }, [broadcast, navigate]);

  useEffect(() => {
    function handleStorage(event: StorageEvent) {
      const tokenRemoved = event.key === "task_manager_token" && event.newValue === null;
      const storageCleared = event.key === null;
      if (!tokenRemoved && !storageCleared) return;

      const from = sanitizeRedirectPath(
        `${window.location.pathname}${window.location.search}${window.location.hash}`
      ) ?? undefined;
      bumpSessionEpoch();
      clearAccessToken();
      setUser(null);
      setLoading(false);
      toast.info("You have been signed out in another tab.", {
        id: "signed-out-elsewhere",
      });
      navigate("/login", { replace: true, state: from ? { from } : undefined });
    }

    window.addEventListener("storage", handleStorage);
    return () => window.removeEventListener("storage", handleStorage);
  }, [navigate]);

  useEffect(() => {
    if (hasRestoredRef.current) return;
    hasRestoredRef.current = true;

    async function restoreSession() {
      setLoading(true);
      resetAuthFailureNotification();

      try {
        const token = getAccessToken();
        if (token) {
          try {
            const currentUser = await authService.getCurrentUser();
            setUser(currentUser);
            return;
          } catch (error) {
            if (isCanceledRequest(error)) return;
            if (!isUnauthorizedError(error)) {
              throw error;
            }
            // Access token missing/expired - try refresh via cookie below.
          }
        }

        try {
          await authService.refresh();
          const currentUser = await authService.getCurrentUser();
          setUser(currentUser);
        } catch (error) {
          if (isCanceledRequest(error)) return;
          clearAccessToken();
          setUser(null);
          if (!isUnauthorizedError(error) && isNetworkAuthError(error)) {
            toast.error(
              "We couldn't verify your session. Please check your connection and try again.",
              { id: "session-restore-failed" }
            );
          }
        }
      } finally {
        setLoading(false);
      }
    }

    void restoreSession();
  }, []);

  async function login(payload: LoginPayload) {
    resetAuthFailureNotification();
    const auth = await authService.login(payload);
    setUser(auth.user);

    try {
      const currentUser = await authService.getCurrentUser();
      setUser(currentUser);
    } catch {
      // Successful login should not be undone by profile enrichment failure.
    }
  }

  async function register(payload: RegisterPayload): Promise<RegisterResult> {
    resetAuthFailureNotification();
    const result = await authService.register(payload);
    return result;
  }

  async function updateProfile(payload: UpdateProfilePayload) {
    const updatedUser = await authService.updateProfile(payload);
    setUser(updatedUser);
    return updatedUser;
  }

  async function logout() {
    broadcast({ type: "logout", reason: "manual" });
    try {
      await authService.logout();
    } catch (error) {
      // Local logout must still complete on network/server failure.
      if (isNetworkAuthError(error)) {
        toast.warning("Signed out on this device. We couldn't reach the server to confirm logout.", {
          id: "logout-network",
        });
      }
    } finally {
      clearLocalAuthState({ redirect: true });
    }
  }

  async function logoutAll() {
    broadcast({ type: "logout", reason: "manual" });
    try {
      await authService.logoutAll();
    } catch (error) {
      if (isNetworkAuthError(error)) {
        toast.warning(
          "Signed out on this device. We couldn't reach the server to sign out other sessions.",
          { id: "logout-all-network" }
        );
      } else {
        toast.warning(
          "Signed out on this device. Other sessions may still be active if the server couldn't process the request.",
          { id: "logout-all-failed" }
        );
      }
      // Still clear local session below.
    } finally {
      clearLocalAuthState({ redirect: true });
    }
  }

  return (
    <AuthContext.Provider
      value={{
        user,
        loading,
        isAuthenticated: user !== null,
        login,
        register,
        updateProfile,
        logout,
        logoutAll,
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}


