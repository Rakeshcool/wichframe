import { vi } from "vitest";
import type { IpcError } from "@/lib/ipc";
import type { AppSettings, Project } from "@/types/project";

export const appInfoFixture = {
  name: "Wichframe",
  version: "0.1.0",
  schemaVersion: 1,
  projectFileExtension: "wichframe",
  appDataDir: "/fixtures/app",
};

export const defaultCacheDir = "/fixtures/app/cache";
export const defaultProjectDir = "/fixtures/app/projects";

export function settingsFixture(
  cacheDir = defaultCacheDir,
  projectDir = defaultProjectDir,
  overrides: Partial<AppSettings> = {},
): AppSettings {
  return {
    cacheDir,
    defaultCacheDir,
    projectDir,
    defaultProjectDir,
    cacheDirAvailable: true,
    projectDirAvailable: true,
    previewQuality: "full",
    previewQualities: [
      { quality: "full", height: 120 },
      { quality: "half", height: 60 },
      { quality: "third", height: 40 },
      { quality: "quarter", height: 30 },
    ],
    pdfQuality: "high",
    pdfImageFormat: "jpeg",
    ...overrides,
  };
}

export function createIpcMock() {
  return {
    isDesktopShell: vi.fn(() => true),
    toIpcError: (error: unknown) => error as IpcError,
    appInfo: vi.fn(async () => appInfoFixture),
    getSettings: vi.fn(async () => settingsFixture()),
    setCacheDir: vi.fn(async (cacheDir: string | null) =>
      settingsFixture(cacheDir ?? undefined),
    ),
    setProjectDir: vi.fn(async (projectDir: string | null) =>
      settingsFixture(undefined, projectDir ?? undefined),
    ),
    setPreviewQuality: vi.fn(async () => settingsFixture()),
    setPdfPreferences: vi.fn(async () => settingsFixture()),
    purgeCache: vi.fn(async () => settingsFixture()),
    pickDirectory: vi.fn(async () => null),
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
    restoreAnnotation: vi.fn(),
  };
}
