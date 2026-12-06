import { create } from "zustand";
import * as ipc from "@/lib/ipc";
import type { IpcError } from "@/lib/ipc";
import type { SaveState } from "@/types/events";
import type {
  Annotation,
  AnnotationKind,
  AnnotationPriority,
  AnnotationStatus,
  AppInfo,
  CategoryInput,
  ExportFormat,
  ExportOptions,
  FrameIndexSummary,
  IndexingStatus,
  OpenProjectResult,
  PdfImageFormat,
  PdfQuality,
  PreviewQuality,
  PreviewQualityInfo,
  Project,
  ProjectSummary,
} from "@/types/project";

export interface IndexProgress {
  status: IndexingStatus;
  framesTotal: number;
  framesDone: number;
  message: string | null;
}

export interface SeekRequest {
  seconds: number;
  token: number;
}

export interface FrameSelection {
  start: number;
  end: number;
}

export interface AnnotationDraft {
  id: string | null;
  kind: AnnotationKind;
  startFrameIndex: number;
  endFrameIndex: number;
  categoryId: string;
  comment: string;
  status: AnnotationStatus;
  priority: AnnotationPriority | null;
  screenshotPath: string | null;
  screenshotFrameIndex: number | null;
  captureScreenshot: boolean;
}

interface WorkspaceState {
  appInfo: AppInfo | null;
  project: Project | null;
  projectPath: string | null;
  recentProjects: ProjectSummary[];
  saveState: SaveState;
  savedAt: string | null;
  busy: boolean;
  dialogOpen: boolean;
  categoryDialogOpen: boolean;
  exportDialogOpen: boolean;
  settingsDialogOpen: boolean;
  previewQuality: PreviewQuality;
  previewQualities: PreviewQualityInfo[];
  pdfQuality: PdfQuality;
  pdfImageFormat: PdfImageFormat;
  notice: string | null;
  error: IpcError | null;
  frameIndex: FrameIndexSummary | null;
  indexProgress: IndexProgress | null;
  playheadFrame: number | null;
  seekRequest: SeekRequest | null;
  selection: FrameSelection | null;
  selectedAnnotationId: string | null;
  editingAnnotationId: string | null;
  loopSelection: boolean;
  shortcutHelpOpen: boolean;
  lastDeletedAnnotation: Annotation | null;
  commentFocusToken: number;
  bootstrap: () => Promise<void>;
  createProject: (name: string) => Promise<void>;
  openProject: (path: string) => Promise<void>;
  openProjectFromDialog: () => Promise<void>;
  importMediaFromDialog: () => Promise<void>;
  relinkMediaFromDialog: () => Promise<void>;
  saveProject: () => Promise<void>;
  closeProject: () => Promise<void>;
  refreshFrameIndex: () => Promise<void>;
  startIndexing: (force?: boolean) => Promise<void>;
  requestSeek: (seconds: number) => void;
  setPlayheadFrame: (frame: number | null) => void;
  setSelection: (selection: FrameSelection | null) => void;
  setLoopSelection: (loop: boolean) => void;
  setShortcutHelpOpen: (open: boolean) => void;
  setNotice: (notice: string | null) => void;
  undoDelete: () => Promise<void>;
  selectAnnotation: (annotationId: string) => void;
  setEditingAnnotation: (annotationId: string | null) => void;
  focusComment: () => void;
  saveAnnotation: (draft: AnnotationDraft) => Promise<void>;
  deleteAnnotation: (annotationId: string) => Promise<void>;
  setDialogOpen: (open: boolean) => void;
  setCategoryDialogOpen: (open: boolean) => void;
  setSettingsDialogOpen: (open: boolean) => void;
  setPreviewQuality: (quality: PreviewQuality) => Promise<void>;
  setPdfPreferences: (
    quality: PdfQuality,
    imageFormat: PdfImageFormat,
  ) => Promise<void>;
  purgeCache: () => Promise<boolean>;
  saveCategory: (input: CategoryInput) => Promise<void>;
  setExportDialogOpen: (open: boolean) => void;
  exportProject: (format: ExportFormat, options: ExportOptions) => Promise<void>;
  dismissNotice: () => void;
  dismissError: () => void;
}

let eventsAttached = false;
let seekToken = 0;
let indexRunToken = 0;
let qualityWriteChain: Promise<void> = Promise.resolve();

function nextIndexRun(): number {
  indexRunToken += 1;
  return indexRunToken;
}

function selectionOf(annotation: Annotation): FrameSelection {
  return {
    start: annotation.startFrameIndex,
    end:
      annotation.kind === "point"
        ? annotation.startFrameIndex + 1
        : Math.max(annotation.endFrameIndex, annotation.startFrameIndex + 1),
  };
}

function upsertRecent(
  recent: ProjectSummary[],
  summary: ProjectSummary,
): ProjectSummary[] {
  const next = [summary, ...recent.filter((item) => item.id !== summary.id)];
  return next.slice(0, 20);
}

export const useWorkspaceStore = create<WorkspaceState>((set, get) => {
  const adoptProject = (result: OpenProjectResult) => {
    nextIndexRun();

    set({
      project: result.project,
      projectPath: result.summary.path,
      saveState: "saved",
      savedAt: result.summary.updatedAt,
      recentProjects: upsertRecent(get().recentProjects, result.summary),
      dialogOpen: false,
      error: null,
      frameIndex: null,
      indexProgress: null,
      playheadFrame: null,
      seekRequest: null,
      selection: null,
      selectedAnnotationId: null,
      editingAnnotationId: null,
      lastDeletedAnnotation: null,
    });

    void get().refreshFrameIndex();
  };

  const resetMediaState = () => {
    nextIndexRun();

    set({
      frameIndex: null,
      indexProgress: null,
      playheadFrame: null,
      seekRequest: null,
      selection: null,
      selectedAnnotationId: null,
      editingAnnotationId: null,
    });
  };

  return {
    appInfo: null,
    project: null,
    projectPath: null,
    recentProjects: [],
    saveState: "idle",
    savedAt: null,
    busy: false,
    dialogOpen: false,
    categoryDialogOpen: false,
    exportDialogOpen: false,
    settingsDialogOpen: false,
    previewQuality: "full",
    previewQualities: [],
    pdfQuality: "high",
    pdfImageFormat: "jpeg",
    notice: null,
    error: null,
    frameIndex: null,
    indexProgress: null,
    playheadFrame: null,
    seekRequest: null,
    selection: null,
    selectedAnnotationId: null,
    editingAnnotationId: null,
    loopSelection: false,
    shortcutHelpOpen: false,
    lastDeletedAnnotation: null,
    commentFocusToken: 0,

    bootstrap: async () => {
      if (!ipc.isDesktopShell()) {
        return;
      }

      try {
        const [appInfo, recentProjects, settings] = await Promise.all([
          ipc.appInfo(),
          ipc.listRecentProjects(),
          ipc.getSettings(),
        ]);

        set({
          appInfo,
          recentProjects,
          previewQuality: settings.previewQuality,
          previewQualities: settings.previewQualities,
          pdfQuality: settings.pdfQuality,
          pdfImageFormat: settings.pdfImageFormat,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      }

      if (eventsAttached) {
        return;
      }

      eventsAttached = true;

      await ipc.subscribeToWorkspaceEvents({
        onSaveStatus: (payload) =>
          set({
            saveState: payload.state,
            savedAt: payload.savedAt,
            error:
              payload.state === "failed"
                ? {
                    code: "save_failed",
                    message: payload.message ?? "Project could not be saved",
                  }
                : get().error,
          }),
        onProjectOpened: (payload) =>
          set({ projectPath: payload.path, dialogOpen: false }),
        onProjectClosed: () =>
          set({
            project: null,
            projectPath: null,
            frameIndex: null,
            indexProgress: null,
            playheadFrame: null,
            seekRequest: null,
            selection: null,
            selectedAnnotationId: null,
            editingAnnotationId: null,
            lastDeletedAnnotation: null,
          }),
        onIndexingProgress: (payload) => {
          const media = get().project?.media ?? null;

          if (!media || media.id !== payload.mediaId) {
            return;
          }

          set({
            indexProgress: {
              status: payload.status,
              framesTotal: payload.framesTotal,
              framesDone: payload.framesDone,
              message: payload.message,
            },
          });
        },
      });
    },

    createProject: async (name) => {
      set({ busy: true, error: null });

      try {
        const result = await ipc.createProject(name);
        adoptProject(result);
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      } finally {
        set({ busy: false });
      }
    },

    openProject: async (path) => {
      set({ busy: true, error: null });

      try {
        const result = await ipc.openProject(path);
        adoptProject(result);
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      } finally {
        set({ busy: false });
      }
    },

    openProjectFromDialog: async () => {
      const { appInfo, recentProjects } = get();

      if (!appInfo) {
        set({
          error: get().error ?? {
            code: "workspace_not_ready",
            message:
              "Projects are not available yet. Wait for the workspace to finish loading.",
          },
        });
        return;
      }

      try {
        const path = await ipc.pickProjectFile(
          appInfo.projectFileExtension,
          recentProjects[0]?.path,
        );

        if (!path) {
          return;
        }

        await get().openProject(path);
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      }
    },

    importMediaFromDialog: async () => {
      if (!get().project) {
        set({
          error: {
            code: "no_open_project",
            message: "Create or open a project before importing video.",
          },
        });
        return;
      }

      try {
        const path = await ipc.pickVideoFile();

        if (!path) {
          return;
        }

        set({ busy: true, error: null });

        const result = await ipc.importMedia(path);

        set({
          project: result.project,
          saveState: "saved",
          savedAt: result.project.updatedAt,
        });
        resetMediaState();
        void get().refreshFrameIndex();
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      } finally {
        set({ busy: false });
      }
    },

    relinkMediaFromDialog: async () => {
      try {
        const path = await ipc.pickVideoFile();

        if (!path) {
          return;
        }

        set({ busy: true, error: null });

        const result = await ipc.relinkMedia(path);

        set({
          project: result.project,
          saveState: "saved",
          savedAt: result.project.updatedAt,
        });
        resetMediaState();
        void get().refreshFrameIndex();
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      } finally {
        set({ busy: false });
      }
    },

    saveProject: async () => {
      const project = get().project;

      if (!project) {
        return;
      }

      set({ saveState: "saving", error: null });

      try {
        const saved = await ipc.saveProject(project);
        set({ project: saved, saveState: "saved", savedAt: saved.updatedAt });
      } catch (error) {
        set({ saveState: "failed", error: ipc.toIpcError(error) });
      }
    },

    closeProject: async () => {
      try {
        await ipc.closeProject();
        nextIndexRun();
        set({
          project: null,
          projectPath: null,
          saveState: "idle",
          savedAt: null,
          error: null,
          frameIndex: null,
          indexProgress: null,
          playheadFrame: null,
          seekRequest: null,
          selection: null,
          selectedAnnotationId: null,
          editingAnnotationId: null,
          lastDeletedAnnotation: null,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      }
    },

    refreshFrameIndex: async () => {
      const media = get().project?.media ?? null;

      if (!media) {
        set({ frameIndex: null, indexProgress: null });
        return;
      }

      const run = nextIndexRun();

      try {
        const index = await ipc.frameIndex(media.id);

        if (run !== indexRunToken) {
          return;
        }

        set({ frameIndex: index });

        if (!index && media.indexingStatus !== "failed") {
          void get().startIndexing();
        }
      } catch (error) {
        if (run !== indexRunToken) {
          return;
        }

        set({ error: ipc.toIpcError(error) });
      }
    },

    startIndexing: async (force = false) => {
      const media = get().project?.media ?? null;

      if (!media) {
        return;
      }

      if (!force && (get().frameIndex || get().indexProgress?.status === "indexing")) {
        return;
      }

      const run = nextIndexRun();

      set({
        indexProgress: {
          status: "indexing",
          framesTotal: 0,
          framesDone: 0,
          message: null,
        },
      });

      try {
        const result = await ipc.indexMedia(media.id, force);

        if (run !== indexRunToken) {
          return;
        }

        set({
          project: result.project,
          frameIndex: result.index,
          indexProgress: {
            status: result.index.indexingStatus,
            framesTotal: result.index.frameCount,
            framesDone: result.index.frameCount,
            message: null,
          },
        });
      } catch (error) {
        if (run !== indexRunToken) {
          return;
        }

        const ipcError = ipc.toIpcError(error);
        const project = get().project;
        let failedProject = project;

        if (project && project.media) {
          failedProject = {
            ...project,
            media: { ...project.media, indexingStatus: "failed" },
          };
        }

        set({
          project: failedProject,
          error: ipcError,
          indexProgress: {
            status: "failed",
            framesTotal: 0,
            framesDone: 0,
            message: ipcError.message,
          },
        });
      }
    },

    requestSeek: (seconds) => {
      seekToken += 1;
      set({ seekRequest: { seconds, token: seekToken } });
    },

    setPlayheadFrame: (frame) => {
      if (get().playheadFrame === frame) {
        return;
      }

      set({ playheadFrame: frame });
    },

    setSelection: (selection) => {
      const current = get().selection;

      if (
        selection &&
        current &&
        current.start === selection.start &&
        current.end === selection.end
      ) {
        return;
      }

      set({
        selection,
        selectedAnnotationId: null,
        editingAnnotationId: null,
      });
    },

    setLoopSelection: (loop) => set({ loopSelection: loop }),

    setShortcutHelpOpen: (open) => set({ shortcutHelpOpen: open }),

    setNotice: (notice) => set({ notice }),

    selectAnnotation: (annotationId) => {
      const project = get().project;
      const annotation = project?.annotations.find(
        (entry) => entry.id === annotationId,
      );

      if (!annotation) {
        return;
      }

      set({
        selection: selectionOf(annotation),
        selectedAnnotationId: annotation.id,
        editingAnnotationId: annotation.id,
      });

      const seconds = get().frameIndex?.seconds;

      if (seconds && annotation.startFrameIndex < seconds.length) {
        get().requestSeek(seconds[annotation.startFrameIndex]);
      }
    },

    setEditingAnnotation: (annotationId) => {
      set({ editingAnnotationId: annotationId });

      if (!annotationId) {
        set({ selection: null, selectedAnnotationId: null });
      }
    },

    focusComment: () => {
      set((state) => ({ commentFocusToken: state.commentFocusToken + 1 }));
    },

    saveAnnotation: async (draft) => {
      if (!get().project) {
        return;
      }

      set({ busy: true, error: null });

      const screenshotFrameIndex = draft.captureScreenshot
        ? draft.screenshotFrameIndex ?? draft.startFrameIndex
        : null;
      const base = {
        id: draft.id,
        kind: draft.kind,
        startFrameIndex: draft.startFrameIndex,
        endFrameIndex: draft.endFrameIndex,
        categoryId: draft.categoryId,
        comment: draft.comment,
        status: draft.status,
        priority: draft.priority,
      };
      let result: Awaited<ReturnType<typeof ipc.saveAnnotation>>;

      try {
        result = await ipc.saveAnnotation({
          ...base,
          screenshotPath: draft.captureScreenshot ? null : draft.screenshotPath,
          screenshotFrameIndex: draft.captureScreenshot ? null : screenshotFrameIndex,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error), busy: false });
        return;
      }

      set({
        project: result.project,
        selection: selectionOf(result.annotation),
        selectedAnnotationId: result.annotation.id,
        editingAnnotationId: null,
        saveState: "saved",
        savedAt: result.project.updatedAt,
        busy: false,
      });

      if (!draft.captureScreenshot) {
        return;
      }

      try {
        const screenshotPath = await ipc.captureFrame(screenshotFrameIndex!);
        const enriched = await ipc.saveAnnotation({
          ...base,
          id: result.annotation.id,
          screenshotPath,
          screenshotFrameIndex,
        });

        set((state) => ({
          project: enriched.project,
          saveState: "saved",
          savedAt: enriched.project.updatedAt,
          selection:
            state.selection &&
            state.selection.start === selectionOf(enriched.annotation).start &&
            state.selection.end === selectionOf(enriched.annotation).end
              ? selectionOf(enriched.annotation)
              : state.selection,
        }));
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
      }
    },

    deleteAnnotation: async (annotationId) => {
      const removed =
        get().project?.annotations.find((entry) => entry.id === annotationId) ??
        null;

      set({ busy: true, error: null });

      try {
        const project = await ipc.deleteAnnotation(annotationId);

        set({
          project,
          selection: null,
          selectedAnnotationId: null,
          editingAnnotationId: null,
          lastDeletedAnnotation: removed,
          notice: removed
            ? `Deleted feedback on frame ${removed.startFrameIndex}.`
            : null,
          saveState: "saved",
          savedAt: project.updatedAt,
          busy: false,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error), busy: false });
      }
    },

    undoDelete: async () => {
      const annotation = get().lastDeletedAnnotation;

      if (!annotation || !get().project) {
        return;
      }

      set({ busy: true, error: null, notice: null });

      try {
        const result = await ipc.saveAnnotation({
          id: null,
          kind: annotation.kind,
          startFrameIndex: annotation.startFrameIndex,
          endFrameIndex: annotation.endFrameIndex,
          categoryId: annotation.categoryId,
          comment: annotation.comment,
          status: annotation.status,
          priority: annotation.priority,
          screenshotPath: null,
          screenshotFrameIndex: null,
        });

        set({
          project: result.project,
          selection: selectionOf(result.annotation),
          selectedAnnotationId: result.annotation.id,
          editingAnnotationId: result.annotation.id,
          lastDeletedAnnotation: null,
          notice: annotation.screenshotPath
            ? "Feedback restored without its screenshot."
            : "Feedback restored.",
          saveState: "saved",
          savedAt: result.project.updatedAt,
          busy: false,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error), busy: false });
      }
    },

    setDialogOpen: (open) => set({ dialogOpen: open }),

    setCategoryDialogOpen: (open) => set({ categoryDialogOpen: open }),

    setSettingsDialogOpen: (open) => set({ settingsDialogOpen: open }),

    setPreviewQuality: async (quality) => {
      const previous = get().previewQuality;

      if (previous === quality) {
        return;
      }

      const run = nextIndexRun();

      set({ previewQuality: quality, frameIndex: null, indexProgress: null });

      const write = qualityWriteChain.then(() =>
        ipc.setPreviewQuality(quality),
      );

      qualityWriteChain = write.then(
        () => undefined,
        () => undefined,
      );

      try {
        const settings = await write;

        if (run !== indexRunToken) {
          return;
        }

        set({ previewQualities: settings.previewQualities });

        if (get().project?.media) {
          void get().refreshFrameIndex();
        }
      } catch (error) {
        if (run === indexRunToken) {
          set({ previewQuality: previous, error: ipc.toIpcError(error) });
        }
      }
    },

    setPdfPreferences: async (quality, imageFormat) => {
      const previous = {
        quality: get().pdfQuality,
        imageFormat: get().pdfImageFormat,
      };

      if (
        previous.quality === quality &&
        previous.imageFormat === imageFormat
      ) {
        return;
      }

      set({ pdfQuality: quality, pdfImageFormat: imageFormat });

      try {
        await ipc.setPdfPreferences(quality, imageFormat);
      } catch (error) {
        set({
          pdfQuality: previous.quality,
          pdfImageFormat: previous.imageFormat,
          error: ipc.toIpcError(error),
        });
      }
    },

    purgeCache: async () => {
      try {
        await ipc.purgeCache();
        nextIndexRun();
        set({ frameIndex: null, indexProgress: null });

        if (get().project?.media) {
          void get().refreshFrameIndex();
        }

        return true;
      } catch (error) {
        set({ error: ipc.toIpcError(error) });
        return false;
      }
    },

    saveCategory: async (input) => {
      set({ busy: true, error: null });

      try {
        const project = await ipc.saveCategory(input);

        set({
          project,
          saveState: "saved",
          savedAt: project.updatedAt,
          busy: false,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error), busy: false });
      }
    },

    setExportDialogOpen: (open) => set({ exportDialogOpen: open }),

    exportProject: async (format, options) => {
      const project = get().project;

      if (!project) {
        return;
      }

      try {
        const safeName = project.name
          .trim()
          .replace(/[^a-zA-Z0-9-_ ]+/g, "")
          .replace(/\s+/g, "-")
          .toLowerCase();
        const path = await ipc.pickExportPath(
          `${safeName || "wichframe"}-feedback.${ipc.exportExtension(format)}`,
          format,
        );

        if (!path) {
          return;
        }

        set({ busy: true, error: null });

        const result = await ipc.exportProject(format, options, path);

        set({
          busy: false,
          exportDialogOpen: false,
          notice: `Exported ${result.annotationCount} ${
            result.annotationCount === 1 ? "entry" : "entries"
          } to ${result.path}`,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error), busy: false });
      }
    },

    dismissNotice: () => set({ notice: null }),

    dismissError: () => set({ error: null }),
  };
});
