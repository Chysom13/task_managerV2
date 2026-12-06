export type Priority = "low" | "medium" | "high";

export interface Task {
  id: number;
  title: string;
  priority: Priority;
  completed: boolean;
}

export interface CreateTaskPayload {
  title: string;
  priority: Priority;
}

export interface UpdateTaskPayload {
  title: string;
  priority: Priority;
  completed: boolean;
}

export interface PatchTaskPayload {
  title?: string;
  priority?: Priority;
  completed?: boolean;
}

export interface TaskStats {
  total_tasks: number;
  completed_tasks: number;
  pending_tasks: number;
  high_priority_tasks: number;
}