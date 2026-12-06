import { useState, type FormEvent, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { toast } from "sonner";
import {
  UserRound,
  Mail,
  ShieldCheck,
  LogOut,
  CalendarDays,
  Save,
  Monitor,
  Moon,
  Sun,
} from "lucide-react";

import { useAuth } from "../context/auth";
import { useTheme, type ThemePreference } from "../context/theme";
import { getErrorMessage } from "../utils/errors";
import {
  getUsernameValidationError,
  normalizeUsername,
} from "../utils/username";
import {
  Badge,
  Button,
  Card,
  ErrorState,
  FormField,
  Input,
  PageHeader,
  Spinner,
} from "../components/ui";

function formatDate(value?: string): string {
  if (!value) return "Not available";

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return "Not available";
  }

  return date.toLocaleDateString(undefined, {
    year: "numeric",
    month: "long",
    day: "numeric",
  });
}

export default function Profile() {
  const { user, loading, logout, updateProfile } = useAuth();
  const navigate = useNavigate();

  async function handleLogout() {
    await logout();
  }

  if (loading) {
    return (
      <div className="mx-auto max-w-5xl space-y-7">
        <PageHeader
          title="My Profile"
          description="View your account information and manage your profile."
        />

        <Card>
          <div className="flex items-center justify-center py-10">
            <Spinner size="lg" label="Loading profile" />
          </div>
        </Card>
      </div>
    );
  }

  if (!user) {
    return (
      <div className="mx-auto max-w-5xl space-y-7">
        <PageHeader
          title="My Profile"
          description="View your account information and manage your profile."
        />

        <Card padding="none">
          <ErrorState
            title="Unable to load profile"
            description="Your profile could not be loaded. Please sign in again."
            onRetry={() => navigate("/login", { replace: true })}
            retryLabel="Go to sign in"
          />
        </Card>
      </div>
    );
  }

  const initials = user.username.charAt(0).toUpperCase();

  return (
    <div className="mx-auto max-w-5xl space-y-7">
      <PageHeader
        title="My Profile"
        description="View your account information and manage your profile."
      />

      <Card>
        <div className="flex flex-col gap-5 sm:flex-row sm:items-center">
          <div
            aria-hidden="true"
            className="flex h-20 w-20 shrink-0 items-center justify-center rounded-full bg-blue-100 text-3xl font-bold text-blue-700 dark:bg-blue-500/20 dark:text-blue-300"
          >
            {initials}
          </div>

          <div className="min-w-0 flex-1">
            <h2 className="break-words text-xl font-bold text-slate-900 dark:text-slate-100">
              {user.username}
            </h2>

            <p className="mt-1 break-all text-sm text-slate-500 dark:text-slate-400">
              {user.email}
            </p>

            <div className="mt-3">
              <Badge variant="completed">Authenticated account</Badge>
            </div>
          </div>

          <Button
            variant="secondary"
            onClick={handleLogout}
            leftIcon={<LogOut size={17} aria-hidden="true" />}
            className="border-red-200 text-red-600 hover:bg-red-50 hover:text-red-700 focus-visible:ring-red-500 dark:border-red-500/30 dark:text-red-400 dark:hover:bg-red-500/10 dark:hover:text-red-300 dark:focus-visible:ring-red-400"
          >
            Sign out
          </Button>
        </div>
      </Card>

      <Card
        title="Account Information"
        description="Your registered account details."
        padding="none"
      >
        <div className="divide-y divide-slate-100 dark:divide-slate-800">
          <ProfileItem
            icon={<UserRound size={19} aria-hidden="true" />}
            label="Username"
            value={user.username}
          />

          <ProfileItem
            icon={<Mail size={19} aria-hidden="true" />}
            label="Email Address"
            value={user.email}
          />

          <ProfileItem
            icon={<CalendarDays size={19} aria-hidden="true" />}
            label="Member Since"
            value={formatDate(user.created_at)}
          />
        </div>
      </Card>

      <UsernameForm
        key={`${user.id}:${user.username}`}
        currentUsername={user.username}
        onSave={updateProfile}
      />

      <AppearanceSettings />

      <section
        aria-labelledby="account-security-heading"
        className="rounded-xl border border-blue-100 bg-blue-50 p-5 dark:border-blue-500/20 dark:bg-blue-500/10"
      >
        <div className="flex gap-3">
          <ShieldCheck
            className="mt-0.5 shrink-0 text-blue-600 dark:text-blue-400"
            size={21}
            aria-hidden="true"
          />

          <div>
            <h3
              id="account-security-heading"
              className="font-semibold text-blue-900 dark:text-blue-200"
            >
              Account Security
            </h3>

            <p className="mt-1 text-sm leading-relaxed text-blue-800 dark:text-blue-300">
              Your account is protected by a password and a secure sign-in
              session. If you sign in on a shared device, sign out when you are
              finished.
            </p>
          </div>
        </div>
      </section>
    </div>
  );
}

interface UsernameFormProps {
  currentUsername: string;
  onSave: (payload: { username: string }) => Promise<{ username?: string }>;
}

function UsernameForm({ currentUsername, onSave }: UsernameFormProps) {
  const [username, setUsername] = useState(currentUsername);
  const [saving, setSaving] = useState(false);
  const [fieldError, setFieldError] = useState("");
  const [serverError, setServerError] = useState("");

  const normalizedUsername = normalizeUsername(username);
  const hasChanges = normalizedUsername !== currentUsername;

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    if (saving) return;

    const usernameError = getUsernameValidationError(normalizedUsername);

    if (usernameError) {
      setFieldError(usernameError);
      setServerError("");
      return;
    }

    if (!hasChanges) {
      setFieldError("");
      setServerError("");
      toast.info("This is already your username.");
      return;
    }

    setSaving(true);
    setFieldError("");
    setServerError("");

    try {
      const updatedUser = await onSave({ username: normalizedUsername });
      setUsername(updatedUser.username ?? normalizedUsername);
      toast.success(`Username updated to ${updatedUser.username ?? normalizedUsername}`);
    } catch (error) {
      setServerError(getErrorMessage(error, "Unable to update your username. Please try again."));
    } finally {
      setSaving(false);
    }
  }

  function handleCancel() {
    setUsername(currentUsername);
    setFieldError("");
    setServerError("");
  }

  return (
    <Card
      title="Edit Profile"
      description="Change the username shown across your workspace."
    >
      <form onSubmit={handleSubmit} noValidate className="space-y-5">
        {serverError && (
          <div
            role="alert"
            className="rounded-lg bg-red-50 p-3 text-sm text-red-700 dark:bg-red-500/15 dark:text-red-300"
          >
            {serverError}
          </div>
        )}

        <FormField
          id="profile-username"
          label="Username"
          required
          error={fieldError}
          help="3-30 characters. Lowercase letters, numbers, and underscores."
        >
          <Input
            type="text"
            autoComplete="username"
            maxLength={30}
            value={username}
            disabled={saving}
            leadingIcon={<UserRound size={18} aria-hidden="true" />}
            placeholder="your_username"
            onChange={(event) => {
              setUsername(event.target.value);
              if (fieldError) setFieldError("");
              if (serverError) setServerError("");
            }}
          />
        </FormField>

        <div className="flex flex-wrap justify-end gap-3">
          <Button
            type="button"
            variant="secondary"
            onClick={handleCancel}
            disabled={saving || (!hasChanges && !fieldError && !serverError)}
          >
            Cancel
          </Button>

          <Button
            type="submit"
            loading={saving}
            loadingText="Saving..."
            leftIcon={<Save size={16} aria-hidden="true" />}
          >
            Save changes
          </Button>
        </div>
      </form>
    </Card>
  );
}

function AppearanceSettings() {
  const { theme, setTheme } = useTheme();

  const options: Array<{
    value: ThemePreference;
    label: string;
    description: string;
    icon: typeof Sun;
  }> = [
    { value: "light", label: "Light", description: "Use a bright appearance.", icon: Sun },
    { value: "dark", label: "Dark", description: "Use a low-light appearance.", icon: Moon },
    { value: "system", label: "System", description: "Match your device setting.", icon: Monitor },
  ];

  return (
    <Card
      title="Appearance"
      description="Choose how TaskFlow looks on this device."
    >
      <div
        role="radiogroup"
        aria-label="Theme preference"
        className="grid gap-3 sm:grid-cols-3"
      >
        {options.map((option) => {
          const Icon = option.icon;
          const selected = theme === option.value;

          return (
            <button
              key={option.value}
              type="button"
              role="radio"
              aria-checked={selected}
              onClick={() => setTheme(option.value)}
              className={`flex items-start gap-3 rounded-lg border p-4 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 dark:focus-visible:ring-blue-400 ${
                selected
                  ? "border-blue-500 bg-blue-50 ring-1 ring-blue-500 dark:border-blue-400 dark:bg-blue-500/10 dark:ring-blue-400"
                  : "border-slate-200 bg-white hover:border-slate-300 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:hover:border-slate-600 dark:hover:bg-slate-800"
              }`}
            >
              <span
                aria-hidden="true"
                className={`mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg ${
                  selected
                    ? "bg-blue-100 text-blue-700 dark:bg-blue-500/20 dark:text-blue-300"
                    : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300"
                }`}
              >
                <Icon size={18} />
              </span>

              <span className="min-w-0">
                <span className="block text-sm font-semibold text-slate-900 dark:text-slate-100">
                  {option.label}
                </span>
                <span className="mt-1 block text-xs text-slate-500 dark:text-slate-400">
                  {option.description}
                </span>
              </span>
            </button>
          );
        })}
      </div>
    </Card>
  );
}

function ProfileItem({
  icon,
  label,
  value,
}: {
  icon: ReactNode;
  label: string;
  value: string;
}) {
  return (
    <div className="flex items-center gap-4 px-6 py-5">
      <div
        aria-hidden="true"
        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300"
      >
        {icon}
      </div>

      <div className="min-w-0">
        <p className="text-xs text-slate-500 dark:text-slate-400">{label}</p>
        <p className="mt-1 break-all text-sm font-medium text-slate-800 dark:text-slate-200">
          {value}
        </p>
      </div>
    </div>
  );
}
