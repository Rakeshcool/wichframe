import type { IndexingStatus } from "./project";

export type SaveState = "idle" | "saving" | "saved" | "failed";

export interface SaveStatusEvent {
  state: SaveState;
  message: string | null;
  savedAt: string | null;
}

export interface ProjectOpenedEvent {
  projectId: string;
  name: string;
  path: string;
}

export interface ProjectClosedEvent {
  projectId: string;
}

export interface IndexingProgressEvent {
  mediaId: string;
  status: IndexingStatus;
  framesTotal: number;
  framesDone: number;
  message: string | null;
}

export const EVENT_NAMES = {
  saveStatus: "project:save-status",
  projectOpened: "project:opened",
  projectClosed: "project:closed",
  indexingProgress: "media:indexing-progress",
} as const;
