import { useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { toast } from "sonner";
import { LockKeyhole, Mail, UserRound } from "lucide-react";
import { useAuth } from "../../context/auth";
import { Button, Card, FormField, Input } from "../../components/ui";
import { getAuthErrorMessage } from "../../utils/authErrors";
import {
  getUsernameValidationError,
  normalizeUsername,
} from "../../utils/username";

interface RegisterFieldErrors {
  username?: string;
  email?: string;
  password?: string;
  confirmPassword?: string;
}

const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export default function Register() {
  const navigate = useNavigate();
  const { register } = useAuth();

  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [error, setError] = useState("");
  const [fieldErrors, setFieldErrors] = useState<RegisterFieldErrors>({});
  const [submitting, setSubmitting] = useState(false);

  function clearFieldError(field: keyof RegisterFieldErrors) {
    setFieldErrors((current) => ({
      ...current,
      [field]: undefined,
    }));
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError("");

    // Lowercase for submission, but never trim: whitespace must be rejected
    // by validation instead of being silently removed.
    const normalizedUsername = normalizeUsername(username);
    const trimmedEmail = email.trim();
    const nextErrors: RegisterFieldErrors = {};

    const usernameError = getUsernameValidationError(normalizedUsername);

    if (usernameError) {
      nextErrors.username = usernameError;
    }

    if (!trimmedEmail) {
      nextErrors.email = "Email address is required.";
    } else if (!EMAIL_PATTERN.test(trimmedEmail)) {
      nextErrors.email = "Enter a valid email address.";
    }

    if (!password) {
      nextErrors.password = "Password is required.";
    } else if (password.length < 8) {
      nextErrors.password = "Password must contain at least 8 characters.";
    }

    if (!confirmPassword) {
      nextErrors.confirmPassword = "Please confirm your password.";
    } else if (password !== confirmPassword) {
      nextErrors.confirmPassword = "Passwords do not match.";
    }

    if (Object.keys(nextErrors).length > 0) {
      setFieldErrors(nextErrors);
      return;
    }

    setFieldErrors({});
    setSubmitting(true);

    try {
      const result = await register({
        username: normalizedUsername,
        email: trimmedEmail,
        password,
      });

      toast.success(
        `Welcome, ${result.user.username}! Your account is ready. Sign in to continue.`,
        { id: "register-success" }
      );
      if (result.cleanupWarning) {
        toast.warning(result.cleanupWarning, { id: "register-cleanup-warning" });
      }
      navigate("/login", { replace: true });
    } catch (err) {
      setError(
        getAuthErrorMessage(err, {
          fallback: "Unable to create your account. Please try again.",
          network: "Unable to reach the server. Check your connection and try again.",
        })
      );
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="flex min-h-screen items-center justify-center bg-slate-50 px-4 py-10 dark:bg-slate-950">
      <Card className="w-full max-w-md" padding="lg">
        <div className="mb-8 text-center">
          <p className="text-2xl font-bold text-slate-900 dark:text-slate-100">
            Task<span className="text-blue-600 dark:text-blue-400">Flow</span>
          </p>
          <h1 className="mt-6 text-xl font-semibold text-slate-900 dark:text-slate-100">
            Create your account
          </h1>
          <p className="mt-2 text-sm text-slate-500 dark:text-slate-400">
            Get started with your personal task manager.
          </p>
        </div>

        {error && (
          <div
            role="alert"
            className="mb-5 rounded-lg bg-red-50 p-3 text-sm text-red-700 dark:bg-red-500/15 dark:text-red-300"
          >
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} noValidate className="space-y-5">
          <FormField
            id="register-username"
            label="Username"
            required
            error={fieldErrors.username}
            help="3–30 characters. Lowercase letters, numbers, and underscores."
          >
            <Input
              type="text"
              autoComplete="username"
              minLength={3}
              maxLength={30}
              value={username}
              disabled={submitting}
              leadingIcon={<UserRound size={18} aria-hidden="true" />}
              placeholder="your_username"
              onChange={(event) => {
                setUsername(event.target.value);

                if (fieldErrors.username) {
                  clearFieldError("username");
                }
              }}
            />
          </FormField>

          <FormField
            id="register-email"
            label="Email address"
            required
            error={fieldErrors.email}
          >
            <Input
              type="email"
              autoComplete="email"
              value={email}
              disabled={submitting}
              leadingIcon={<Mail size={18} aria-hidden="true" />}
              placeholder="you@example.com"
              onChange={(event) => {
                setEmail(event.target.value);

                if (fieldErrors.email) {
                  clearFieldError("email");
                }
              }}
            />
          </FormField>

          <FormField
            id="register-password"
            label="Password"
            required
            error={fieldErrors.password}
          >
            <Input
              type="password"
              autoComplete="new-password"
              minLength={8}
              value={password}
              disabled={submitting}
              showPasswordToggle
              leadingIcon={<LockKeyhole size={18} aria-hidden="true" />}
              placeholder="At least 8 characters"
              onChange={(event) => {
                setPassword(event.target.value);

                if (fieldErrors.password) {
                  clearFieldError("password");
                }
              }}
            />
          </FormField>

          <FormField
            id="register-confirm-password"
            label="Confirm password"
            required
            error={fieldErrors.confirmPassword}
          >
            <Input
              type="password"
              autoComplete="new-password"
              value={confirmPassword}
              disabled={submitting}
              showPasswordToggle
              toggleLabels={{
                show: "Show confirmation password",
                hide: "Hide confirmation password",
              }}
              leadingIcon={<LockKeyhole size={18} aria-hidden="true" />}
              placeholder="Enter your password again"
              onChange={(event) => {
                setConfirmPassword(event.target.value);

                if (fieldErrors.confirmPassword) {
                  clearFieldError("confirmPassword");
                }
              }}
            />
          </FormField>

          <Button
            type="submit"
            fullWidth
            loading={submitting}
            loadingText="Creating account..."
          >
            Create account
          </Button>
        </form>

        <p className="mt-6 text-center text-sm text-slate-500 dark:text-slate-400">
          Already have an account?{" "}
          <Link
            to="/login"
            className="rounded font-semibold text-blue-600 hover:text-blue-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-600 dark:text-blue-400 dark:hover:text-blue-300 dark:focus-visible:ring-blue-400"
          >
            Sign in
          </Link>
        </p>
      </Card>
    </div>
  );
}
