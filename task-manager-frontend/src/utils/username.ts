export const USERNAME_MIN_LENGTH = 3;
export const USERNAME_MAX_LENGTH = 30;

// Mirrors the backend rule: lowercase letters, numbers, and underscores only.
const USERNAME_CHARACTERS_PATTERN = /^[a-z0-9_]+$/;

/**
 * Normalizes a username the same way the backend does: uppercase input is
 * lowercased for submission. Whitespace is intentionally NOT stripped here so
 * invalid input is rejected by validation instead of being silently altered.
 */
export function normalizeUsername(value: string): string {
  return value.toLowerCase();
}

/**
 * Returns a human-readable validation message for a normalized username, or
 * null when it is valid.
 */
export function getUsernameValidationError(
  value: string
): string | null {
  if (/\s/.test(value)) {
    return "Username cannot contain spaces or whitespace.";
  }

  if (
    value.length < USERNAME_MIN_LENGTH ||
    value.length > USERNAME_MAX_LENGTH
  ) {
    return `Username must be between ${USERNAME_MIN_LENGTH} and ${USERNAME_MAX_LENGTH} characters.`;
  }

  if (!USERNAME_CHARACTERS_PATTERN.test(value)) {
    return "Username may only contain lowercase letters, numbers, and underscores.";
  }

  return null;
}
