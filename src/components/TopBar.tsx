import { Button } from "@/components/ui/Button";
import { formatDuration, formatFrameCount } from "@/lib/format";
import { frameRateLabel } from "@/lib/frames";
import { useWorkspaceStore } from "@/store/workspace";
import type { IndexingStatus } from "@/types/project";

const INDEXING_LABELS: Record<IndexingStatus, string> = {
  not_indexed: "Not indexed",
  indexing: "Indexing",
  partially_indexed: "Partially indexed",
  fully_indexed: "Indexed",
  failed: "Index failed",
};

function SaveStatus() {
  const saveState = useWorkspaceStore((state) => state.saveState);
  const savedAt = useWorkspaceStore((state) => state.savedAt);

  const label =
    saveState === "saving"
      ? "Saving"
      : saveState === "saved"
        ? `Saved ${savedAt ? new Date(savedAt).toLocaleTimeString() : ""}`.trim()
        : saveState === "failed"
          ? "Save failed"
          : "Unsaved";

  const tone =
    saveState === "failed"
      ? "text-[#f87171] border-[#4a2226] bg-[#2a1518]"
      : saveState === "saved"
        ? "text-[#6ee7a8] border-[#1e3f2f] bg-[#12241b]"
        : "text-muted border-edge bg-raised";

  return (
    <span
      role="status"
      className={`inline-flex h-6 items-center gap-1.5 rounded-full border px-2.5 text-[11px] font-medium ${tone}`}
    >
      <span className="size-1.5 rounded-full bg-current" />
      {label || "Idle"}
    </span>
  );
}

export function TopBar() {
  const project = useWorkspaceStore((state) => state.project);
  const busy = useWorkspaceStore((state) => state.busy);
  const saveProject = useWorkspaceStore((state) => state.saveProject);
  const openProjectFromDialog = useWorkspaceStore(
    (state) => state.openProjectFromDialog,
  );
  const setDialogOpen = useWorkspaceStore((state) => state.setDialogOpen);
  const setExportDialogOpen = useWorkspaceStore(
    (state) => state.setExportDialogOpen,
  );
  const setSettingsDialogOpen = useWorkspaceStore(
    (state) => state.setSettingsDialogOpen,
  );
  const closeProject = useWorkspaceStore((state) => state.closeProject);
  const setShortcutHelpOpen = useWorkspaceStore(
    (state) => state.setShortcutHelpOpen,
  );

  const media = project?.media ?? null;
  const indexProgress = useWorkspaceStore((state) => state.indexProgress);

  return (
    <header className="flex h-12 shrink-0 items-center gap-4 border-b border-edge bg-surface px-4">
      <div className="flex min-w-0 items-center gap-3">
        <span className="text-[12px] font-semibold tracking-[0.18em] text-faint uppercase">
          Wichframe
        </span>
        <span className="h-4 w-px bg-edge" />
        <span className="truncate text-[13px] font-medium text-ink">
          {project?.name ?? "No project open"}
        </span>
        {project ? (
          <button
            type="button"
            onClick={() => void closeProject()}
            className="text-[11px] text-faint hover:text-muted"
          >
            Close
          </button>
        ) : null}
      </div>

      <div className="min-w-0 flex-1 text-center text-[11px] text-muted">
        {media ? (
          <div
            className="flex items-center justify-center gap-2 truncate"
            title={media.warnings.length > 0 ? media.warnings.join("\n") : undefined}
          >
            <span className="truncate text-ink">{media.filename}</span>
            <span className="text-faint">|</span>
            <span>
              {media.width ?? "--"}x{media.height ?? "--"}
            </span>
            <span className="text-faint">|</span>
            <span>{frameRateLabel(media.nominalFrameRate)}</span>
            <span className="text-faint">|</span>
            <span>{media.videoCodec ?? "--"}</span>
            <span className="text-faint">|</span>
            <span>
              {formatFrameCount(
                media.indexedFrameCount ?? media.declaredFrameCount,
              )}{" "}
              frames
              {media.indexedFrameCount === null &&
              media.declaredFrameCount !== null
                ? " (declared)"
                : ""}
            </span>
            <span className="text-faint">|</span>
            <span>{formatDuration(media.durationSeconds)}</span>
            {media.isVariableFrameRate ? (
              <span className="rounded border border-[#4a3a1a] bg-[#2a2010] px-1.5 py-0.5 text-[10px] text-[#fbbf24]">
                VFR
              </span>
            ) : null}
            {media.warnings.length > 0 ? (
              <span className="rounded border border-[#4a3a1a] bg-[#2a2010] px-1.5 py-0.5 text-[10px] text-[#fbbf24]">
                {media.warnings.length} note{media.warnings.length === 1 ? "" : "s"}
              </span>
            ) : null}
            <span className="rounded border border-edge bg-raised px-1.5 py-0.5 text-[10px] text-muted">
              {indexProgress?.status === "indexing"
                ? `${INDEXING_LABELS.indexing} ${indexProgress.framesDone}/${indexProgress.framesTotal || "?"}`
                : INDEXING_LABELS[media.indexingStatus]}
            </span>
          </div>
        ) : (
          <span className="text-faint">No media imported</span>
        )}
      </div>

      <div className="flex items-center gap-2">
        <SaveStatus />
        <Button
          size="sm"
          variant="ghost"
          aria-label="Keyboard shortcuts"
          aria-keyshortcuts="?"
          title="Keyboard shortcuts (?)"
          onClick={() => setShortcutHelpOpen(true)}
        >
          ?
        </Button>
        <Button size="sm" variant="ghost" onClick={() => setSettingsDialogOpen(true)}>
          Settings
        </Button>
        <Button size="sm" onClick={() => setDialogOpen(true)}>
          New
        </Button>
        <Button
          size="sm"
          aria-keyshortcuts="Control+O"
          onClick={() => void openProjectFromDialog()}
          disabled={busy}
        >
          Open
        </Button>
        <Button
          size="sm"
          aria-keyshortcuts="Control+S"
          onClick={() => void saveProject()}
          disabled={!project || busy}
        >
          Save
        </Button>
        <Button
          size="sm"
          variant="primary"
          aria-keyshortcuts="E"
          onClick={() => setExportDialogOpen(true)}
          disabled={!project || busy}
        >
          Export
        </Button>
      </div>
    </header>
  );
}
