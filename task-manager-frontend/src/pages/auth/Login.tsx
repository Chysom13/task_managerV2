import { useState, type FormEvent } from "react";
import { Link, useLocation, useNavigate } from "react-router-dom";
import { AlertCircle, LockKeyhole, Mail } from "lucide-react";
import { useAuth } from "../../context/auth";
import { Button, Card, FormField, Input } from "../../components/ui";
import { getAuthErrorMessage } from "../../utils/authErrors";
import { getRedirectPath, type AuthRedirectLocationState } from "../../utils/authRedirect";

interface LoginLocationState extends AuthRedirectLocationState {
  sessionExpired?: boolean;
}

interface LoginFieldErrors {
  email?: string;
  password?: string;
}

const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export default function Login() {
  const navigate = useNavigate();
  const location = useLocation();
  const { login } = useAuth();

  const locationState = location.state as LoginLocationState | null;
  const sessionExpired = Boolean(locationState?.sessionExpired);
  const redirectPath = getRedirectPath(locationState);

  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [fieldErrors, setFieldErrors] = useState<LoginFieldErrors>({});
  const [submitting, setSubmitting] = useState(false);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError("");

    const nextErrors: LoginFieldErrors = {};
    const trimmedEmail = email.trim();

    if (!trimmedEmail) {
      nextErrors.email = "Email address is required.";
    } else if (!EMAIL_PATTERN.test(trimmedEmail)) {
      nextErrors.email = "Enter a valid email address.";
    }

    if (!password) {
      nextErrors.password = "Password is required.";
    }

    if (Object.keys(nextErrors).length > 0) {
      setFieldErrors(nextErrors);
      return;
    }

    setFieldErrors({});
    setSubmitting(true);

    try {
      await login({ email: trimmedEmail, password });
      navigate(redirectPath, { replace: true });
    } catch (err) {
      setError(
        getAuthErrorMessage(err, {
          fallback: "Unable to sign in right now. Please try again.",
          network: "Unable to reach the server. Check your connection and try again.",
          unauthorized: "Invalid email or password.",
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
            Welcome back
          </h1>
          <p className="mt-2 text-sm text-slate-500 dark:text-slate-400">
            Sign in to manage your tasks.
          </p>
        </div>

        {sessionExpired && !error && (
          <div
            role="status"
            className="mb-5 flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800 dark:border-amber-500/30 dark:bg-amber-500/10 dark:text-amber-300"
          >
            <AlertCircle size={18} className="mt-0.5 shrink-0" aria-hidden="true" />
            <span>
              Your session has expired. Please sign in again to continue.
            </span>
          </div>
        )}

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
            id="login-email"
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
                  setFieldErrors((current) => ({
                    ...current,
                    email: undefined,
                  }));
                }
              }}
            />
          </FormField>

          <FormField
            id="login-password"
            label="Password"
            required
            error={fieldErrors.password}
          >
            <Input
              type="password"
              autoComplete="current-password"
              value={password}
              disabled={submitting}
              showPasswordToggle
              leadingIcon={<LockKeyhole size={18} aria-hidden="true" />}
              placeholder="Enter your password"
              onChange={(event) => {
                setPassword(event.target.value);

                if (fieldErrors.password) {
                  setFieldErrors((current) => ({
                    ...current,
                    password: undefined,
                  }));
                }
              }}
            />
          </FormField>

          <Button
            type="submit"
            fullWidth
            loading={submitting}
            loadingText="Signing in..."
          >
            Sign in
          </Button>
        </form>

        <p className="mt-6 text-center text-sm text-slate-500 dark:text-slate-400">
          Don't have an account?{" "}
          <Link
            to="/register"
            className="rounded font-semibold text-blue-600 hover:text-blue-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-600 dark:text-blue-400 dark:hover:text-blue-300 dark:focus-visible:ring-blue-400"
          >
            Create one
          </Link>
        </p>
      </Card>
    </div>
  );
}
