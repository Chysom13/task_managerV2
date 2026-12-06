import {
  forwardRef,
  useId,
  useState,
  type InputHTMLAttributes,
  type ReactNode,
} from "react";
import { Eye, EyeOff } from "lucide-react";

export interface InputToggleLabels {
  show?: string;
  hide?: string;
}

export interface InputProps
  extends InputHTMLAttributes<HTMLInputElement> {
  leadingIcon?: ReactNode;
  invalid?: boolean;
  /** Shows an eye button when `type="password"`. */
  showPasswordToggle?: boolean;
  toggleLabels?: InputToggleLabels;
  /** Class for the relative wrapper around the input and its icons. */
  containerClassName?: string;
}

const Input = forwardRef<HTMLInputElement, InputProps>(function Input(
  {
    type = "text",
    leadingIcon,
    invalid = false,
    showPasswordToggle = false,
    toggleLabels,
    containerClassName = "",
    className = "",
    id,
    required,
    disabled,
    "aria-describedby": ariaDescribedBy,
    "aria-invalid": ariaInvalid,
    ...props
  },
  ref
) {
  const generatedId = useId();
  const inputId = id ?? `input-${generatedId.replace(/:/g, "")}`;
  const [passwordVisible, setPasswordVisible] = useState(false);

  const canToggle = showPasswordToggle && type === "password";
  const resolvedType = canToggle && passwordVisible ? "text" : type;

  const describedBy = ariaDescribedBy || undefined;
  // `invalid` is the explicit prop for standalone use; FormField passes
  // `aria-invalid` instead so the same styling applies to any control.
  const isInvalid = invalid || ariaInvalid === true || ariaInvalid === "true";

  const classes = [
    "w-full rounded-lg border bg-white py-3 text-sm text-slate-900 outline-none transition placeholder:text-slate-400 disabled:cursor-not-allowed disabled:bg-slate-50 disabled:text-slate-500 dark:bg-slate-950 dark:text-slate-100 dark:placeholder:text-slate-500 dark:disabled:bg-slate-900 dark:disabled:text-slate-500",
    leadingIcon ? "pl-10" : "pl-4",
    canToggle ? "pr-11" : "pr-4",
    isInvalid
      ? "border-red-400 focus:border-red-500 focus-visible:ring-2 focus-visible:ring-red-400 dark:border-red-500 dark:focus:border-red-400 dark:focus-visible:ring-red-500"
      : "border-slate-200 focus:border-blue-500 focus-visible:ring-2 focus-visible:ring-blue-500 dark:border-slate-700 dark:focus:border-blue-400 dark:focus-visible:ring-blue-400",
    className,
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div className={`relative ${containerClassName}`.trim()}>
      {leadingIcon && (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 dark:text-slate-500"
        >
          {leadingIcon}
        </span>
      )}

      <input
        {...props}
        ref={ref}
        id={inputId}
        type={resolvedType}
        required={required}
        disabled={disabled}
        aria-invalid={isInvalid || undefined}
        aria-describedby={describedBy}
        className={classes}
      />

      {canToggle && (
        <button
          type="button"
          onClick={() => setPasswordVisible((visible) => !visible)}
          aria-label={
            passwordVisible
              ? (toggleLabels?.hide ?? "Hide password")
              : (toggleLabels?.show ?? "Show password")
          }
          aria-pressed={passwordVisible}
          aria-controls={inputId}
          disabled={disabled}
          className="absolute right-3 top-1/2 -translate-y-1/2 rounded text-slate-400 hover:text-slate-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 disabled:cursor-not-allowed disabled:opacity-50 dark:text-slate-500 dark:hover:text-slate-200 dark:focus-visible:ring-blue-400"
        >
          {passwordVisible ? (
            <EyeOff size={19} aria-hidden="true" />
          ) : (
            <Eye size={19} aria-hidden="true" />
          )}
        </button>
      )}
    </div>
  );
});

export default Input;
