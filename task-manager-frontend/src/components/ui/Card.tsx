import type { HTMLAttributes, ReactNode } from "react";

export type CardPadding = "none" | "sm" | "md" | "lg";

export interface CardProps
  extends Omit<HTMLAttributes<HTMLDivElement>, "title"> {
  title?: ReactNode;
  description?: ReactNode;
  headerAction?: ReactNode;
  footer?: ReactNode;
  padding?: CardPadding;
  bodyClassName?: string;
}

const paddingClasses: Record<CardPadding, string> = {
  none: "",
  sm: "p-4",
  md: "p-5",
  lg: "p-6",
};

export default function Card({
  title,
  description,
  headerAction,
  footer,
  padding = "md",
  bodyClassName = "",
  className = "",
  children,
  ...props
}: CardProps) {
  const hasHeader =
    title !== undefined ||
    description !== undefined ||
    headerAction !== undefined;

  return (
    <div
      {...props}
      className={`rounded-xl border border-slate-200 bg-white shadow-sm dark:border-slate-800 dark:bg-slate-900 ${className}`.trim()}
    >
      {hasHeader && (
        <div className="flex flex-wrap items-start justify-between gap-3 border-b border-slate-200 px-5 py-4 md:px-6 dark:border-slate-800">
          <div className="min-w-0">
            {title !== undefined && (
              <h3 className="font-semibold text-slate-900 dark:text-slate-100">
                {title}
              </h3>
            )}

            {description !== undefined && (
              <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                {description}
              </p>
            )}
          </div>

          {headerAction && <div className="shrink-0">{headerAction}</div>}
        </div>
      )}

      <div className={`${paddingClasses[padding]} ${bodyClassName}`.trim()}>
        {children}
      </div>

      {footer && (
        <div className="border-t border-slate-200 px-5 py-4 md:px-6 dark:border-slate-800">
          {footer}
        </div>
      )}
    </div>
  );
}
