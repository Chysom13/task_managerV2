import {
  cloneElement,
  useId,
  type AriaAttributes,
  type ReactElement,
  type ReactNode,
} from "react";

interface FieldControlProps {
  id?: string;
  required?: boolean;
  "aria-describedby"?: string;
  "aria-invalid"?: AriaAttributes["aria-invalid"];
}

export interface FormFieldProps {
  /** Optional id. Defaults to a generated stable id shared with the control. */
  id?: string;
  label: ReactNode;
  required?: boolean;
  help?: ReactNode;
  error?: string;
  className?: string;
  /**
   * A single form control (for example `<Input />`). The field injects the
   * shared id, required flag, invalid state, and aria-describedby wiring.
   */
  children: ReactElement<FieldControlProps>;
}

export default function FormField({
  id,
  label,
  required = false,
  help,
  error,
  className = "",
  children,
}: FormFieldProps) {
  const generatedId = useId();
  const fallbackId = `field-${generatedId.replace(/:/g, "")}`;
  const controlId = children.props.id ?? id ?? fallbackId;
  const errorId = `${controlId}-error`;
  const helpId = `${controlId}-help`;

  const describedBy = [
    children.props["aria-describedby"],
    error ? errorId : help ? helpId : undefined,
  ]
    .filter(Boolean)
    .join(" ");

  const controlProps: FieldControlProps = {
    id: controlId,
    required: required || children.props.required || undefined,
    "aria-describedby": describedBy || undefined,
  };

  if (error) {
    controlProps["aria-invalid"] = true;
  } else if (children.props["aria-invalid"] !== undefined) {
    controlProps["aria-invalid"] = children.props["aria-invalid"];
  }

  return (
    <div className={className}>
      <label
        htmlFor={controlId}
        className="mb-2 block text-sm font-medium text-slate-700 dark:text-slate-300"
      >
        {label}
        {required && (
          <span aria-hidden="true" className="ml-1 text-red-600 dark:text-red-400">
            *
          </span>
        )}
      </label>

      {cloneElement(children, controlProps)}

      {error ? (
        <p
          id={errorId}
          role="alert"
          className="mt-2 text-xs text-red-600 dark:text-red-400"
        >
          {error}
        </p>
      ) : help ? (
        <p id={helpId} className="mt-2 text-xs text-slate-500 dark:text-slate-400">
          {help}
        </p>
      ) : null}
    </div>
  );
}
