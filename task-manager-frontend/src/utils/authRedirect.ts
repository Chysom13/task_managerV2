export interface AuthRedirectLocationState {
  from?: string;
  sessionExpired?: boolean;
}

const FALLBACK_PATH = "/dashboard";

export function sanitizeRedirectPath(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  if (!trimmed.startsWith("/")) return null;
  if (trimmed.startsWith("//")) return null;
  if (trimmed.includes("\\")) return null;
  if (trimmed.split("").some((ch) => {
    const code = ch.charCodeAt(0);
    return code <= 0x1f || code === 0x7f;
  })) return null;

  try {
    const url = new URL(trimmed, window.location.origin);
    if (url.origin !== window.location.origin) return null;
    const path = `${url.pathname}${url.search}${url.hash}`;
    if (!path.startsWith("/") || path.startsWith("//")) return null;
    if (path === "/login" || path === "/register") return null;
    return path;
  } catch {
    return null;
  }
}

export function getRedirectPath(state: unknown, fallback = FALLBACK_PATH): string {
  const from = (state as AuthRedirectLocationState | null)?.from;
  return sanitizeRedirectPath(from) ?? fallback;
}
