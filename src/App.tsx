import { useEffect } from "react";
import { CategoryDialog } from "@/components/CategoryDialog";
import { ExportDialog } from "@/components/ExportDialog";
import { FeedbackPanel } from "@/components/FeedbackPanel";
import { Filmstrip } from "@/components/Filmstrip";
import { ProjectDialog } from "@/components/ProjectDialog";
import { SettingsDialog } from "@/components/SettingsDialog";
import { ShortcutsDialog } from "@/components/ShortcutsDialog";
import { TopBar } from "@/components/TopBar";
import { VideoPreview } from "@/components/VideoPreview";
import { isDesktopShell } from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";

function ShellNotice() {
  const error = useWorkspaceStore((state) => state.error);
  const project = useWorkspaceStore((state) => state.project);
  const saveState = useWorkspaceStore((state) => state.saveState);
  const saveProject = useWorkspaceStore((state) => state.saveProject);
  const dismissError = useWorkspaceStore((state) => state.dismissError);
  const notice = useWorkspaceStore((state) => state.notice);
  const dismissNotice = useWorkspaceStore((state) => state.dismissNotice);
  const lastDeletedAnnotation = useWorkspaceStore(
    (state) => state.lastDeletedAnnotation,
  );
  const undoDelete = useWorkspaceStore((state) => state.undoDelete);

  if (error) {
    return (
      <div
        role="alert"
        className="flex shrink-0 items-start gap-3 border-b border-[#4a2226] bg-[#2a1518] px-4 py-2"
      >
        <span className="mt-0.5 font-mono text-[10px] text-[#f87171]">
          {error.code}
        </span>
        <p className="min-w-0 flex-1 text-[12px] text-[#fecaca]">
          {error.message}
        </p>
        {saveState === "failed" && project ? (
          <button
            type="button"
            onClick={() => void saveProject()}
            className="text-[11px] text-[#fca5a5] hover:text-white"
          >
            Retry save
          </button>
        ) : null}
        <button
          type="button"
          onClick={dismissError}
          aria-label="Dismiss error"
          className="text-[11px] text-[#f87171] hover:text-[#fecaca]"
        >
          Dismiss
        </button>
      </div>
    );
  }

  if (notice) {
    return (
      <div
        role="status"
        className="flex shrink-0 items-center gap-3 border-b border-[#1e3f2f] bg-[#12241b] px-4 py-2"
      >
        <span className="size-1.5 rounded-full bg-[#6ee7a8]" />
        <p className="min-w-0 flex-1 truncate text-[12px] text-[#a7f3c9]">
          {notice}
        </p>
        {lastDeletedAnnotation && notice.startsWith("Deleted feedback") ? (
          <button
            type="button"
            onClick={() => void undoDelete()}
            className="shrink-0 text-[11px] font-medium text-[#6ee7a8] hover:text-white"
          >
            Undo
          </button>
        ) : null}
        <button
          type="button"
          onClick={dismissNotice}
          aria-label="Dismiss notice"
          className="text-[11px] text-[#6ee7a8] hover:text-[#d1fae5]"
        >
          Dismiss
        </button>
      </div>
    );
  }

  if (!isDesktopShell()) {
    return (
      <div className="flex shrink-0 items-center gap-2 border-b border-edge bg-raised px-4 py-2 text-[11px] text-muted">
        <span className="size-1.5 rounded-full bg-accent" />
        Browser preview only. Run{" "}
        <code className="font-mono text-ink">npm run tauri dev</code> for project
        commands and the native window.
      </div>
    );
  }

  return null;
}

export default function App() {
  const bootstrap = useWorkspaceStore((state) => state.bootstrap);

  useEffect(() => {
    void bootstrap();
  }, [bootstrap]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const state = useWorkspaceStore.getState();
      const target = event.target as HTMLElement | null;
      const typing =
        target !== null &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);
      const blocked =
        typing ||
        state.dialogOpen ||
        state.exportDialogOpen ||
        state.categoryDialogOpen ||
        state.settingsDialogOpen ||
        state.shortcutHelpOpen;

      if (event.ctrlKey || event.metaKey) {
        if (event.key.toLowerCase() === "z" && !blocked && !state.busy) {
          event.preventDefault();
          void state.undoDelete();

          return;
        }

        if (event.key.toLowerCase() === "s") {
          event.preventDefault();
          void state.saveProject();
        }

        if (event.key.toLowerCase() === "o") {
          event.preventDefault();
          void state.openProjectFromDialog();
        }

        return;
      }

      if (event.key === "Escape") {
        if (state.editingAnnotationId) {
          state.setEditingAnnotation(null);
        } else if (state.selection) {
          state.setSelection(null);
        } else {
          return;
        }

        event.preventDefault();

        return;
      }

      if (blocked || event.altKey) {
        return;
      }

      if (event.key === "?") {
        event.preventDefault();
        state.setShortcutHelpOpen(true);

        return;
      }

      if (event.key.toLowerCase() === "e" && state.project && !state.busy) {
        event.preventDefault();
        state.setExportDialogOpen(true);

        return;
      }

      if (
        event.key.toLowerCase() === "n" &&
        state.project &&
        state.frameIndex &&
        !state.busy
      ) {
        event.preventDefault();

        if (!state.selection) {
          const frame = Math.min(
            state.playheadFrame ?? 0,
            state.frameIndex.frameCount - 1,
          );

          state.setSelection({ start: frame, end: frame + 1 });
        }

        state.focusComment();
      }

      if (event.key === "Delete" && state.project && !state.busy) {
        const annotationId =
          state.editingAnnotationId ?? state.selectedAnnotationId;

        if (!annotationId) {
          return;
        }

        event.preventDefault();
        void state.deleteAnnotation(annotationId);
      }
    };

    window.addEventListener("keydown", onKeyDown);

    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <div className="flex h-full flex-col overflow-hidden bg-canvas text-ink">
      <TopBar />
      <ShellNotice />
      <main className="flex min-h-0 flex-1">
        <div className="flex min-w-0 flex-1 flex-col">
          <VideoPreview />
          <Filmstrip />
        </div>
        <FeedbackPanel />
      </main>
      <ProjectDialog />
      <CategoryDialog />
      <ExportDialog />
      <SettingsDialog />
      <ShortcutsDialog />
    </div>
  );
}
