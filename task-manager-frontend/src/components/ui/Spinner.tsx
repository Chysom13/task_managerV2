import { Loader2 } from "lucide-react";

export type SpinnerSize = "sm" | "md" | "lg";

export interface SpinnerProps {
  size?: SpinnerSize;
  /**
   * Screen-reader label. Defaults to "Loading". Pass `null` for a purely
   * decorative spinner (for example inside a button that is already
   * marked with `aria-busy`).
   */
  label?: string | null;
  className?: string;
}

const sizeClasses: Record<SpinnerSize, string> = {
  sm: "h-4 w-4",
  md: "h-5 w-5",
  lg: "h-7 w-7",
};

export default function Spinner({
  size = "md",
  label = "Loading",
  className = "",
}: SpinnerProps) {
  const icon = (
    <Loader2
      aria-hidden="true"
      className={`animate-spin ${sizeClasses[size]} ${className}`.trim()}
    />
  );

  if (label === null) {
    return icon;
  }

  return (
    <span role="status" className="inline-flex items-center justify-center">
      {icon}
      <span className="sr-only">{label}</span>
    </span>
  );
}
