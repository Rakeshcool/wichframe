import { create } from "zustand";
import * as ipc from "@/lib/ipc";
import type { IpcError } from "@/lib/ipc";
import type { SaveState } from "@/types/events";
import type {
  Annotation,
  AnnotationKind,
  AnnotationStatus,
  AppInfo,
  CategoryInput,
  ExportFormat,
  ExportOptions,
  FrameIndexSummary,
  IndexingStatus,
  OpenProjectResult,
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
  notice: string | null;
  error: IpcError | null;
  frameIndex: FrameIndexSummary | null;
  indexProgress: IndexProgress | null;
  playheadFrame: number | null;
  seekRequest: SeekRequest | null;
  selection: FrameSelection | null;
  selectedAnnotationId: string | null;
  editingAnnotationId: string | null;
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
  selectAnnotation: (annotationId: string) => void;
  setEditingAnnotation: (annotationId: string | null) => void;
  focusComment: () => void;
  saveAnnotation: (draft: AnnotationDraft) => Promise<void>;
  deleteAnnotation: (annotationId: string) => Promise<void>;
  setDialogOpen: (open: boolean) => void;
  setCategoryDialogOpen: (open: boolean) => void;
  setSettingsDialogOpen: (open: boolean) => void;
  saveCategory: (input: CategoryInput) => Promise<void>;
  setExportDialogOpen: (open: boolean) => void;
  exportProject: (format: ExportFormat, options: ExportOptions) => Promise<void>;
  dismissNotice: () => void;
  dismissError: () => void;
}

let eventsAttached = false;
let seekToken = 0;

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
    });

    void get().refreshFrameIndex();
  };

  const resetMediaState = () => {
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
    notice: null,
    error: null,
    frameIndex: null,
    indexProgress: null,
    playheadFrame: null,
    seekRequest: null,
    selection: null,
    selectedAnnotationId: null,
    editingAnnotationId: null,
    commentFocusToken: 0,

    bootstrap: async () => {
      if (!ipc.isDesktopShell()) {
        return;
      }

      try {
        const [appInfo, recentProjects] = await Promise.all([
          ipc.appInfo(),
          ipc.listRecentProjects(),
        ]);

        set({ appInfo, recentProjects });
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

      try {
        const index = await ipc.frameIndex(media.id);

        set({ frameIndex: index });

        if (!index && media.indexingStatus !== "failed") {
          void get().startIndexing();
        }
      } catch (error) {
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
      set({
        selection,
        selectedAnnotationId: null,
        editingAnnotationId: null,
      });
    },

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

      try {
        let screenshotPath = draft.screenshotPath;
        let screenshotFrameIndex = draft.screenshotFrameIndex;

        if (draft.captureScreenshot) {
          screenshotFrameIndex = draft.screenshotFrameIndex ?? draft.startFrameIndex;
          screenshotPath = await ipc.captureFrame(screenshotFrameIndex);
        }

        const result = await ipc.saveAnnotation({
          id: draft.id,
          kind: draft.kind,
          startFrameIndex: draft.startFrameIndex,
          endFrameIndex: draft.endFrameIndex,
          categoryId: draft.categoryId,
          comment: draft.comment,
          status: draft.status,
          priority: null,
          screenshotPath,
          screenshotFrameIndex,
        });

        set({
          project: result.project,
          selection: selectionOf(result.annotation),
          selectedAnnotationId: result.annotation.id,
          editingAnnotationId: null,
          saveState: "saved",
          savedAt: result.project.updatedAt,
          busy: false,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error), busy: false });
      }
    },

    deleteAnnotation: async (annotationId) => {
      set({ busy: true, error: null });

      try {
        const project = await ipc.deleteAnnotation(annotationId);

        set({
          project,
          selection: null,
          selectedAnnotationId: null,
          editingAnnotationId: null,
          saveState: "saved",
          savedAt: project.updatedAt,
          busy: false,
        });
      } catch (error) {
        set({ error: ipc.toIpcError(error), busy: false });
      }
    },

    setDialogOpen: (open) => set({ dialogOpen: open }),

    setCategoryDialogOpen: (open) => set({ categoryDialogOpen: open }),

    setSettingsDialogOpen: (open) => set({ settingsDialogOpen: open }),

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
          `${safeName || "wichframe"}-feedback.${format}`,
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
