import axios from "axios";

interface AuthErrorMessages {
  fallback: string;
  network?: string;
  unauthorized?: string;
  conflict?: string;
}

const DEFAULT_NETWORK = "Unable to reach the server. Check your connection and try again.";
const DEFAULT_FALLBACK = "Something went wrong. Please try again.";

export function getAuthErrorMessage(
  error: unknown,
  messages: AuthErrorMessages
): string {
  if (axios.isAxiosError(error)) {
    const status = error.response?.status;
    const backendMessage = error.response?.data?.message;

    if (typeof backendMessage === "string" && backendMessage.trim()) {
      // Preserve useful backend validation/auth messages, but avoid leaking
      // unexpected internal details when there is no response message.
      return backendMessage;
    }

    if (!error.response) {
      return messages.network ?? DEFAULT_NETWORK;
    }

    if (status === 401 && messages.unauthorized) return messages.unauthorized;
    if (status === 409 && messages.conflict) return messages.conflict;

    return messages.fallback;
  }

  return messages.fallback || DEFAULT_FALLBACK;
}

export function isNetworkAuthError(error: unknown): boolean {
  return axios.isAxiosError(error) && !error.response;
}
