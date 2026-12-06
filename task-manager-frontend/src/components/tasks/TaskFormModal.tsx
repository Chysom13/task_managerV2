import { useRef, useState, type FormEvent } from "react";

import type { Priority, Task } from "../../types/task";
import { Button, FormField, Input, Modal } from "../ui";

export interface TaskFormValues {
  title: string;
  priority: Priority;
}

export interface TaskFormModalProps {
  task: Task | null;
  submitting: boolean;
  submitError: string;
  onClose: () => void;
  onSubmit: (values: TaskFormValues) => void;
}

const FORM_ID = "task-form";

export default function TaskFormModal({
  task,
  submitting,
  submitError,
  onClose,
  onSubmit,
}: TaskFormModalProps) {
  const [title, setTitle] = useState(task?.title ?? "");
  const [priority, setPriority] = useState<Priority>(
    task?.priority ?? "medium"
  );
  const [titleError, setTitleError] = useState("");
  const titleRef = useRef<HTMLInputElement>(null);

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    if (submitting) return;

    const trimmedTitle = title.trim();

    if (!trimmedTitle) {
      setTitleError("Task title is required.");
      return;
    }

    if (trimmedTitle.length > 200) {
      setTitleError("Task title cannot exceed 200 characters.");
      return;
    }

    setTitleError("");
    onSubmit({ title: trimmedTitle, priority });
  }

  function handleClose() {
    if (!submitting) {
      onClose();
    }
  }

  return (
    <Modal
      open
      onClose={handleClose}
      title={task ? "Edit Task" : "Create New Task"}
      description={
        task
          ? "Update the task details below."
          : "Add a new task to your list."
      }
      dismissible={!submitting}
      initialFocusRef={titleRef}
      footer={
        <>
          <Button
            variant="secondary"
            onClick={handleClose}
            disabled={submitting}
          >
            Cancel
          </Button>

          <Button
            type="submit"
            form={FORM_ID}
            loading={submitting}
            loadingText="Saving..."
          >
            {task ? "Save Changes" : "Create Task"}
          </Button>
        </>
      }
    >
      {submitError && (
        <div
          role="alert"
          className="mb-5 rounded-lg bg-red-50 p-3 text-sm text-red-700 dark:bg-red-500/15 dark:text-red-300"
        >
          {submitError}
        </div>
      )}

      <form id={FORM_ID} onSubmit={handleSubmit} noValidate>
        <div className="space-y-5">
          <FormField
            id="task-title"
            label="Task title"
            required
            error={titleError}
            help={
              <span className="flex items-center justify-between gap-3">
                <span>Enter a descriptive task title.</span>
                <span
                  className={
                    title.length >= 180
                      ? "text-amber-600 dark:text-amber-400"
                      : "text-slate-500 dark:text-slate-400"
                  }
                >
                  {title.length}/200
                </span>
              </span>
            }
          >
            <Input
              ref={titleRef}
              value={title}
              maxLength={200}
              autoComplete="off"
              placeholder="Enter task title"
              disabled={submitting}
              onChange={(event) => {
                setTitle(event.target.value);

                if (titleError) {
                  setTitleError("");
                }
              }}
            />
          </FormField>

          <FormField id="task-priority" label="Priority">
            <select
              id="task-priority"
              value={priority}
              disabled={submitting}
              onChange={(event) =>
                setPriority(event.target.value as Priority)
              }
              className="w-full rounded-lg border border-slate-200 bg-white px-4 py-3 text-sm text-slate-900 outline-none transition focus:border-blue-500 focus-visible:ring-2 focus-visible:ring-blue-500 disabled:cursor-not-allowed disabled:bg-slate-50 disabled:text-slate-500 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100 dark:focus:border-blue-400 dark:focus-visible:ring-blue-400 dark:disabled:bg-slate-900 dark:disabled:text-slate-500"
            >
              <option value="low">Low</option>
              <option value="medium">Medium</option>
              <option value="high">High</option>
            </select>
          </FormField>
        </div>
      </form>
    </Modal>
  );
}
