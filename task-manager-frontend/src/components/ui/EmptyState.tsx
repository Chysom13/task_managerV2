import type { ReactNode } from "react";

export interface EmptyStateProps {
  icon?: ReactNode;
  title: string;
  description?: ReactNode;
  action?: ReactNode;
  className?: string;
}

export default function EmptyState({
  icon,
  title,
  description,
  action,
  className = "",
}: EmptyStateProps) {
  return (
    <div className={`px-6 py-12 text-center ${className}`.trim()}>
      {icon && (
        <div
          aria-hidden="true"
          className="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400"
        >
          {icon}
        </div>
      )}

      <h3
        className={`font-semibold text-slate-800 dark:text-slate-100 ${
          icon ? "mt-4" : ""
        }`.trim()}
      >
        {title}
      </h3>

      {description && (
        <p className="mx-auto mt-2 max-w-sm break-words text-sm text-slate-500 dark:text-slate-400">
          {description}
        </p>
      )}

      {action && (
        <div className="mt-5 flex flex-wrap justify-center gap-3">
          {action}
        </div>
      )}
    </div>
  );
}
