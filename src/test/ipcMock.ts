import { vi } from "vitest";
import type { IpcError } from "@/lib/ipc";
import type { Project } from "@/types/project";

export const appInfoFixture = {
  name: "Wichframe",
  version: "0.1.0",
  schemaVersion: 1,
  projectFileExtension: "wichframe",
  appDataDir: "/fixtures/app",
};

export function createIpcMock() {
  return {
    isDesktopShell: vi.fn(() => true),
    toIpcError: (error: unknown) => error as IpcError,
    appInfo: vi.fn(async () => appInfoFixture),
    listRecentProjects: vi.fn(async () => []),
    subscribeToWorkspaceEvents: vi.fn(async () => []),
    mediaSourceStatus: vi.fn(async () => ({
      available: true,
      path: "/fixtures/source.mp4",
      sizeBytes: 1024,
    })),
    frameIndex: vi.fn(async () => null),
    indexMedia: vi.fn(),
    saveProject: vi.fn(async (project: Project) => project),
    saveCategory: vi.fn(),
    saveAnnotation: vi.fn(),
    deleteAnnotation: vi.fn(),
  };
}
