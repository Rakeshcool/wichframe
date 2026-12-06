import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import type {
  AnnotationInput,
  AnnotationResult,
  AppInfo,
  AppSettings,
  CategoryInput,
  ExportFormat,
  ExportOptions,
  ExportResult,
  FrameIndexSummary,
  ImportMediaResult,
  IndexMediaResult,
  MediaSourceStatus,
  OpenProjectResult,
  PdfImageFormat,
  PdfQuality,
  PreviewQuality,
  Project,
  ProjectSummary,
} from "@/types/project";
import {
  EVENT_NAMES,
  type IndexingProgressEvent,
  type ProjectClosedEvent,
  type ProjectOpenedEvent,
  type SaveStatusEvent,
} from "@/types/events";

export interface IpcError {
  code: string;
  message: string;
}


const DESKTOP_SHELL_REQUIRED: IpcError = {
  code: "desktop_shell_required",
  message: "This action needs the Wichframe desktop shell. Run npm run tauri dev.",
};

export function isDesktopShell(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function toIpcError(error: unknown): IpcError {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error &&
    typeof (error as IpcError).code === "string" &&
    typeof (error as IpcError).message === "string"
  ) {
    return error as IpcError;
  }

  if (typeof error === "string") {
    return { code: "unknown", message: error };
  }

  if (error instanceof Error) {
    return { code: "unknown", message: error.message };
  }

  return { code: "unknown", message: "Unexpected failure" };
}

async function call<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (!isDesktopShell()) {
    throw DESKTOP_SHELL_REQUIRED;
  }

  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toIpcError(error);
  }
}

export function appInfo(): Promise<AppInfo> {
  return call<AppInfo>("app_info");
}

export function getSettings(): Promise<AppSettings> {
  return call<AppSettings>("get_settings");
}

export function setCacheDir(cacheDir: string | null): Promise<AppSettings> {
  return call<AppSettings>("set_cache_dir", { cacheDir });
}

export function setProjectDir(projectDir: string | null): Promise<AppSettings> {
  return call<AppSettings>("set_project_dir", { projectDir });
}

export function setPreviewQuality(
  quality: PreviewQuality,
): Promise<AppSettings> {
  return call<AppSettings>("set_preview_quality", { quality });
}

export function setPdfPreferences(
  quality: PdfQuality,
  imageFormat: PdfImageFormat,
): Promise<AppSettings> {
  return call<AppSettings>("set_pdf_preferences", { quality, imageFormat });
}

export function purgeCache(): Promise<AppSettings> {
  return call<AppSettings>("purge_cache");
}

export function createProject(name: string): Promise<OpenProjectResult> {
  return call<OpenProjectResult>("create_project", { name });
}

export function openProject(path: string): Promise<OpenProjectResult> {
  return call<OpenProjectResult>("open_project", { path });
}

export function saveProject(project: Project): Promise<Project> {
  return call<Project>("save_project", { project });
}

export function closeProject(): Promise<void> {
  return call<void>("close_project");
}

export function listRecentProjects(): Promise<ProjectSummary[]> {
  return call<ProjectSummary[]>("list_recent_projects");
}

export function importMedia(path: string): Promise<ImportMediaResult> {
  return call<ImportMediaResult>("import_media", { path });
}

export function relinkMedia(path: string): Promise<ImportMediaResult> {
  return call<ImportMediaResult>("relink_media", { path });
}

export function mediaSourceStatus(path: string): Promise<MediaSourceStatus> {
  return call<MediaSourceStatus>("media_source_status", { path });
}

export function indexMedia(
  mediaId: string,
  force = false,
): Promise<IndexMediaResult> {
  return call<IndexMediaResult>("index_media", { mediaId, force });
}

export function frameIndex(
  mediaId: string,
): Promise<FrameIndexSummary | null> {
  return call<FrameIndexSummary | null>("frame_index", { mediaId });
}

export function saveAnnotation(
  input: AnnotationInput,
): Promise<AnnotationResult> {
  return call<AnnotationResult>("save_annotation", { input });
}

export function deleteAnnotation(annotationId: string): Promise<Project> {
  return call<Project>("delete_annotation", { annotationId });
}

export function restoreAnnotation(
  annotationId: string,
): Promise<AnnotationResult> {
  return call<AnnotationResult>("restore_annotation", { annotationId });
}

export function saveCategory(input: CategoryInput): Promise<Project> {
  return call<Project>("save_category", { input });
}

export function captureFrame(frameIndex: number): Promise<string> {
  return call<string>("capture_frame", { frameIndex });
}

export async function pickDirectory(
  title: string,
  defaultPath?: string,
): Promise<string | null> {
  if (!isDesktopShell()) {
    throw DESKTOP_SHELL_REQUIRED;
  }

  const selection = await openDialog({
    title,
    multiple: false,
    directory: true,
    defaultPath,
  });

  return typeof selection === "string" ? selection : null;
}

export async function pickVideoFile(): Promise<string | null> {
  if (!isDesktopShell()) {
    throw DESKTOP_SHELL_REQUIRED;
  }

  const selection = await openDialog({
    title: "Import video",
    multiple: false,
    directory: false,
    filters: [
      {
        name: "Video",
        extensions: ["mp4", "mov", "mkv", "m4v", "webm", "avi"],
      },
    ],
  });

  return typeof selection === "string" ? selection : null;
}

export function exportProject(
  format: ExportFormat,
  options: ExportOptions,
  path: string,
): Promise<ExportResult> {
  return call<ExportResult>("export_project", { format, options, path });
}

const EXPORT_EXTENSIONS: Record<ExportFormat, string> = {
  json: "json",
  csv: "csv",
  pdf: "pdf",
  markdown: "md",
};

export function exportExtension(format: ExportFormat): string {
  return EXPORT_EXTENSIONS[format];
}

export async function pickExportPath(
  defaultName: string,
  format: ExportFormat,
): Promise<string | null> {
  if (!isDesktopShell()) {
    throw DESKTOP_SHELL_REQUIRED;
  }

  const selection = await saveDialog({
    title: "Export review",
    defaultPath: defaultName,
    filters: [
      {
        name: format === "markdown" ? "Markdown" : format.toUpperCase(),
        extensions: [exportExtension(format)],
      },
    ],
  });

  return typeof selection === "string" ? selection : null;
}

export async function pickProjectFile(
  extension: string,
  defaultPath?: string,
): Promise<string | null> {
  if (!isDesktopShell()) {
    throw DESKTOP_SHELL_REQUIRED;
  }

  const selection = await openDialog({
    title: "Open Wichframe project",
    multiple: false,
    directory: false,
    defaultPath,
    filters: [{ name: "Wichframe project", extensions: [extension] }],
  });

  return typeof selection === "string" ? selection : null;
}

export interface WorkspaceEventHandlers {
  onSaveStatus: (payload: SaveStatusEvent) => void;
  onProjectOpened: (payload: ProjectOpenedEvent) => void;
  onProjectClosed: (payload: ProjectClosedEvent) => void;
  onIndexingProgress: (payload: IndexingProgressEvent) => void;
}

export async function subscribeToWorkspaceEvents(
  handlers: WorkspaceEventHandlers,
): Promise<UnlistenFn[]> {
  if (!isDesktopShell()) {
    return [];
  }

  const unlisteners = await Promise.all([
    listen<SaveStatusEvent>(EVENT_NAMES.saveStatus, (event) =>
      handlers.onSaveStatus(event.payload),
    ),
    listen<ProjectOpenedEvent>(EVENT_NAMES.projectOpened, (event) =>
      handlers.onProjectOpened(event.payload),
    ),
    listen<ProjectClosedEvent>(EVENT_NAMES.projectClosed, (event) =>
      handlers.onProjectClosed(event.payload),
    ),
    listen<IndexingProgressEvent>(EVENT_NAMES.indexingProgress, (event) =>
      handlers.onIndexingProgress(event.payload),
    ),
  ]);

  return unlisteners;
}
