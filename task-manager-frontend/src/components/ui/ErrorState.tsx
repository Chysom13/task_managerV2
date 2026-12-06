import type { ReactNode } from "react";
import { AlertCircle, RefreshCw } from "lucide-react";

import Button from "./Button";

export interface ErrorStateProps {
  title?: string;
  description?: ReactNode;
  onRetry?: () => void;
  retryLabel?: string;
  retrying?: boolean;
  icon?: ReactNode;
  className?: string;
}

export default function ErrorState({
  title = "Something went wrong",
  description,
  onRetry,
  retryLabel = "Retry",
  retrying = false,
  icon,
  className = "",
}: ErrorStateProps) {
  return (
    <div
      role="alert"
      className={`px-6 py-12 text-center ${className}`.trim()}
    >
      <div
        aria-hidden="true"
        className="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-red-50 text-red-600 dark:bg-red-500/15 dark:text-red-400"
      >
        {icon ?? <AlertCircle size={25} />}
      </div>

      <h3 className="mt-4 font-semibold text-slate-800 dark:text-slate-100">
        {title}
      </h3>

      {description && (
        <p className="mx-auto mt-2 max-w-sm break-words text-sm text-slate-500 dark:text-slate-400">
          {description}
        </p>
      )}

      {onRetry && (
        <div className="mt-5 flex justify-center">
          <Button
            size="sm"
            onClick={onRetry}
            loading={retrying}
            loadingText="Retrying..."
            leftIcon={<RefreshCw size={16} aria-hidden="true" />}
          >
            {retryLabel}
          </Button>
        </div>
      )}
    </div>
  );
}
