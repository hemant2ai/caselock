/** Strict TypeScript boundary contracts matching schema/state_action.schema.json */

export type AppMode = "draft" | "review" | "locked";

export type ActionName = "add_item" | "toggle_item" | "set_mode" | "reset";

export interface WorkItem {
  id: string;
  title: string;
  done: boolean;
}

export interface AppState {
  version: 1;
  seq: number;
  mode: AppMode;
  items: WorkItem[];
  last_action: ActionName | null;
  allowed_actions: ActionName[];
}

export type ActionRequest =
  | { action: "add_item"; params: { title: string } }
  | { action: "toggle_item"; params: { id: string } }
  | { action: "set_mode"; params: { mode: AppMode } }
  | { action: "reset"; params?: Record<string, never> };

export interface ErrorResponse {
  error: string;
}

export interface HealthResponse {
  status: "ok";
  seq: number;
  mode: AppMode;
}
