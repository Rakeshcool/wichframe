import { useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/Button";
import { copyText } from "@/lib/clipboard";
import {
  formatDuration,
  formatFrameReference,
  formatTimecodeRange,
} from "@/lib/format";
import { useWorkspaceStore, type FrameSelection } from "@/store/workspace";
import type {
  Annotation,
  AnnotationKind,
  AnnotationPriority,
  AnnotationStatus,
  Category,
} from "@/types/project";

const PRIORITY_LABELS: Record<AnnotationPriority, string> = {
  low: "Low",
  normal: "Normal",
  high: "High",
};

const STATUS_LABELS: Record<AnnotationStatus, string> = {
  open: "Open",
  in_progress: "In progress",
  resolved: "Resolved",
  approved: "Approved",
};

const STATUS_TONES: Record<AnnotationStatus, string> = {
  open: "border-[#4a3a1a] bg-[#2a2010] text-[#fbbf24]",
  in_progress: "border-[#1e3a55] bg-[#10202e] text-[#60a5fa]",
  resolved: "border-[#1e3f2f] bg-[#12241b] text-[#6ee7a8]",
  approved: "border-[#1e3f2f] bg-[#12241b] text-[#34d399]",
};

const PRIORITY_TONES: Record<AnnotationPriority, string> = {
  low: "border-edge bg-canvas text-faint",
  normal: "border-edge bg-raised text-muted",
  high: "border-[#4a2226] bg-[#2a1518] text-[#fca5a5]",
};

const FILTERS: Array<{ id: "all" | AnnotationStatus; label: string }> = [
  { id: "all", label: "All" },
  { id: "open", label: "Open" },
  { id: "in_progress", label: "In progress" },
  { id: "resolved", label: "Resolved" },
  { id: "approved", label: "Approved" },
];

interface EditorProps {
  annotation: Annotation | null;
  selection: FrameSelection;
  categories: Category[];
  busy: boolean;
  onCancel: () => void;
}

function AnnotationEditor({
  annotation,
  selection,
  categories,
  busy,
  onCancel,
}: EditorProps) {
  const saveAnnotation = useWorkspaceStore((state) => state.saveAnnotation);
  const deleteAnnotation = useWorkspaceStore((state) => state.deleteAnnotation);
  const seconds = useWorkspaceStore(
    (state) => state.frameIndex?.seconds ?? null,
  );

  const kind: AnnotationKind =
    annotation?.kind ??
    (selection.end - selection.start > 1 ? "range" : "point");
  const start = annotation?.startFrameIndex ?? selection.start;
  const end =
    kind === "range"
      ? annotation?.endFrameIndex ?? selection.end
      : start;
  const last = kind === "range" ? Math.max(start, end - 1) : start;

  const [categoryId, setCategoryId] = useState(
    annotation?.categoryId ?? categories[0]?.id ?? "",
  );
  const [status, setStatus] = useState<AnnotationStatus>(
    annotation?.status ?? "open",
  );
  const [comment, setComment] = useState(annotation?.comment ?? "");
  const [priority, setPriority] = useState<AnnotationPriority | null>(
    annotation?.priority ?? null,
  );
  const [capture, setCapture] = useState(!annotation?.screenshotPath);
  const [shotFrame, setShotFrame] = useState(
    annotation?.screenshotFrameIndex ?? start,
  );
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const commentFocusToken = useWorkspaceStore(
    (state) => state.commentFocusToken,
  );
  const commentRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    if (commentFocusToken > 0) {
      commentRef.current?.focus();
      commentRef.current?.select();
    }
  }, [commentFocusToken]);

  useEffect(() => {
    if (shotFrame < start || shotFrame > last) {
      setShotFrame(start);
    }
  }, [shotFrame, start, last]);

  const target =
    kind === "range"
      ? `Frames ${start}–${last} (${last - start + 1} frames)`
      : `Frame ${start}`;
  const timecode =
    seconds && last < seconds.length
      ? kind === "range"
        ? `${formatDuration(seconds[start])} – ${formatDuration(seconds[last])}`
        : formatDuration(seconds[start])
      : null;

  const canSave = comment.trim().length > 0 && categoryId.length > 0 && !busy;
  const frameRate = useWorkspaceStore(
    (state) => state.project?.media?.nominalFrameRate ?? null,
  );
  const setNotice = useWorkspaceStore((state) => state.setNotice);
  const reference =
    kind === "range"
      ? `frames ${start}–${last} · ${formatTimecodeRange(start, last, frameRate)}`
      : formatFrameReference(start, frameRate);

  const copyReference = async () => {
    const copied = await copyText(reference);

    setNotice(
      copied ? `Copied ${reference}` : "Could not copy the frame reference.",
    );
  };

  return (
    <form
      className="space-y-2.5"
      onSubmit={(event) => {
        event.preventDefault();

        if (!canSave) {
          return;
        }

        void saveAnnotation({
          id: annotation?.id ?? null,
          kind,
          startFrameIndex: start,
          endFrameIndex: end,
          categoryId,
          comment: comment.trim(),
          status,
          priority,
          screenshotPath: annotation?.screenshotPath ?? null,
          screenshotFrameIndex: kind === "range" ? shotFrame : start,
          captureScreenshot: capture,
        });
      }}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <p className="truncate text-[11px] text-muted">{target}</p>
          {timecode ? (
            <p className="font-mono text-[10px] text-faint">{timecode}</p>
          ) : null}
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            aria-label="Copy frame reference"
            title="Copy frame and timecode"
            onClick={() => void copyReference()}
            className="rounded px-1 py-0.5 text-[10px] text-faint hover:bg-raised hover:text-ink"
          >
            Copy
          </button>
          <span className="rounded border border-edge bg-canvas px-1.5 py-0.5 text-[10px] text-faint">
            {kind === "range" ? "Range" : "Point"}
          </span>
        </div>
      </div>

      <textarea
        ref={commentRef}
        aria-label="Comment"
        rows={3}
        value={comment}
        onChange={(event) => setComment(event.target.value)}
        placeholder="What needs to change?"
        className="w-full resize-none rounded-md border border-edge bg-canvas px-2.5 py-2 text-[12px] text-ink placeholder:text-faint focus:border-edge-strong focus:outline-none"
      />

      <div className="flex gap-2">
        <label className="flex h-8 min-w-0 flex-1 items-center gap-1.5 rounded-md border border-edge bg-canvas px-2 text-[12px]">
          <span
            className="size-1.5 shrink-0 rounded-full"
            style={{
              backgroundColor:
                categories.find((category) => category.id === categoryId)
                  ?.color ?? "#9ca3af",
            }}
          />
          <select
            aria-label="Category"
            value={categoryId}
            onChange={(event) => setCategoryId(event.target.value)}
            className="min-w-0 flex-1 bg-transparent text-[12px] text-ink focus:outline-none"
          >
            {categories.map((category) => (
              <option key={category.id} value={category.id}>
                {category.name}
              </option>
            ))}
          </select>
        </label>

        <select
          aria-label="Status"
          value={status}
          onChange={(event) =>
            setStatus(event.target.value as AnnotationStatus)
          }
          className="h-8 rounded-md border border-edge bg-canvas px-1.5 text-[12px] text-ink focus:outline-none"
        >
          {(Object.keys(STATUS_LABELS) as AnnotationStatus[]).map((value) => (
            <option key={value} value={value}>
              {STATUS_LABELS[value]}
            </option>
          ))}
        </select>
      </div>

      <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted">
        <select
          aria-label="Priority"
          value={priority ?? "none"}
          onChange={(event) =>
            setPriority(
              event.target.value === "none"
                ? null
                : (event.target.value as AnnotationPriority),
            )
          }
          className="h-8 rounded-md border border-edge bg-canvas px-1.5 text-[12px] text-ink focus:outline-none"
        >
          <option value="none">No priority</option>
          {(Object.keys(PRIORITY_LABELS) as AnnotationPriority[]).map(
            (value) => (
              <option key={value} value={value}>
                {PRIORITY_LABELS[value]}
              </option>
            ),
          )}
        </select>
        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={capture}
            onChange={(event) => setCapture(event.target.checked)}
            className="size-3.5 accent-[#5b8cff]"
          />
          {kind === "range" ? "Attach a screenshot of frame" : "Attach a screenshot of the current frame"}
        </label>
        {kind === "range" ? (
          <label className="flex items-center gap-1.5">
            <input
              type="number"
              aria-label="Screenshot frame"
              min={start}
              max={last}
              value={shotFrame}
              disabled={!capture}
              onChange={(event) => {
                const next = Number.parseInt(event.target.value, 10);

                if (Number.isNaN(next)) {
                  return;
                }

                setShotFrame(Math.min(last, Math.max(start, next)));
              }}
              className="h-7 w-16 rounded-md border border-edge bg-canvas px-1.5 font-mono text-[11px] text-ink disabled:opacity-40 focus:outline-none"
            />
            <span className="font-mono text-[10px] text-faint">
              {start}–{last}
            </span>
          </label>
        ) : null}
      </div>

      {annotation?.screenshotPath ? (
        <div className="flex items-center gap-2">
          <img
            src={convertFileSrc(annotation.screenshotPath)}
            alt={`Screenshot for frame ${
              annotation.screenshotFrameIndex ?? start
            }`}
            onError={(event) => {
              event.currentTarget.style.display = "none";
            }}
            className="h-14 rounded border border-edge object-cover"
          />
          <span className="text-[10px] leading-tight text-faint">
            Screenshot of frame {annotation.screenshotFrameIndex ?? start}
          </span>
        </div>
      ) : null}

      <div className="flex items-center justify-between gap-2">
        {annotation ? (
          <button
            type="button"
            onClick={() => {
              if (!confirmingDelete) {
                setConfirmingDelete(true);
                return;
              }

              void deleteAnnotation(annotation.id);
            }}
            onBlur={() => setConfirmingDelete(false)}
            className="text-[11px] text-[#f87171] hover:text-[#fecaca]"
          >
            {confirmingDelete ? "Confirm delete" : "Delete"}
          </button>
        ) : (
          <span />
        )}

        <div className="flex gap-2">
          <Button size="sm" variant="ghost" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            size="sm"
            variant="primary"
            type="submit"
            disabled={!canSave}
          >
            {annotation ? "Save changes" : "Add feedback"}
          </Button>
        </div>
      </div>
    </form>
  );
}

export function FeedbackPanel() {
  const project = useWorkspaceStore((state) => state.project);
  const selection = useWorkspaceStore((state) => state.selection);
  const editingAnnotationId = useWorkspaceStore(
    (state) => state.editingAnnotationId,
  );
  const selectAnnotation = useWorkspaceStore(
    (state) => state.selectAnnotation,
  );
  const setEditingAnnotation = useWorkspaceStore(
    (state) => state.setEditingAnnotation,
  );
  const frameIndex = useWorkspaceStore((state) => state.frameIndex);
  const busy = useWorkspaceStore((state) => state.busy);
  const setCategoryDialogOpen = useWorkspaceStore(
    (state) => state.setCategoryDialogOpen,
  );

  const [filter, setFilter] = useState<"all" | AnnotationStatus>("all");

  const annotations = project?.annotations ?? [];
  const categories = project?.categories ?? [];
  const seconds = frameIndex?.seconds ?? null;
  const categoryById = useMemo(
    () => new Map(categories.map((category) => [category.id, category])),
    [categories],
  );

  const annotation =
    annotations.find((entry) => entry.id === editingAnnotationId) ?? null;
  const editorSelection = annotation
    ? {
        start: annotation.startFrameIndex,
        end:
          annotation.kind === "point"
            ? annotation.startFrameIndex + 1
            : annotation.endFrameIndex,
      }
    : selection;

  const filtered = useMemo(
    () =>
      (filter === "all"
        ? annotations
        : annotations.filter((entry) => entry.status === filter)
      )
        .slice()
        .sort((left, right) => left.startFrameIndex - right.startFrameIndex),
    [annotations, filter],
  );

  const rangeText = (entry: Annotation) => {
    const last =
      entry.kind === "point"
        ? entry.startFrameIndex
        : Math.max(entry.startFrameIndex, entry.endFrameIndex - 1);
    const startTime =
      seconds && entry.startFrameIndex < seconds.length
        ? formatDuration(seconds[entry.startFrameIndex])
        : null;
    const endTime =
      seconds && last < seconds.length ? formatDuration(seconds[last]) : null;

    if (entry.kind === "point") {
      return `frame ${entry.startFrameIndex}${startTime ? ` · ${startTime}` : ""}`;
    }

    return `frames ${entry.startFrameIndex}–${last}${
      startTime && endTime ? ` · ${startTime} – ${endTime}` : ""
    }`;
  };

  return (
    <aside className="flex w-[360px] shrink-0 flex-col border-l border-edge bg-surface">
      <div className="flex h-12 shrink-0 items-center justify-between border-b border-edge px-4">
        <h2 className="text-[11px] font-semibold tracking-[0.14em] text-faint uppercase">
          Feedback
        </h2>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setCategoryDialogOpen(true)}
            disabled={!project}
            className="text-[11px] text-faint hover:text-muted disabled:opacity-40"
          >
            Categories
          </button>
          <span
            aria-label={`${annotations.length} feedback entries`}
            className="rounded-full border border-edge bg-raised px-2 py-0.5 font-mono text-[11px] text-muted"
          >
            {annotations.length}
          </span>
        </div>
      </div>

      <div
        role="group"
        aria-label="Filter feedback by status"
        className="flex shrink-0 flex-wrap gap-1 border-b border-edge px-3 py-2"
      >
        {FILTERS.map((entry) => (
          <button
            key={entry.id}
            type="button"
            aria-pressed={filter === entry.id}
            onClick={() => setFilter(entry.id)}
            className={`rounded border px-2 py-0.5 text-[11px] ${
              filter === entry.id
                ? "border-edge-strong bg-raised text-ink"
                : "border-transparent text-faint hover:text-muted"
            }`}
          >
            {entry.label}
          </button>
        ))}
      </div>

      <div className="min-h-0 flex-1 space-y-1 overflow-y-auto px-2 py-2">
        {filtered.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 px-4">
            <p className="max-w-[240px] text-center text-[11px] leading-relaxed text-faint">
              {project
                ? annotations.length === 0
                  ? "Select a frame or drag a range on the timeline, then add a comment with a category."
                  : "No feedback matches this status filter."
                : "Create or open a project to collect frame-accurate feedback."}
            </p>
            {project && annotations.length > 0 && filtered.length === 0 ? (
              <button
                type="button"
                onClick={() => setFilter("all")}
                className="rounded border border-edge bg-raised px-2 py-0.5 text-[11px] text-ink hover:border-edge-strong"
              >
                Show all feedback
              </button>
            ) : null}
          </div>
        ) : (
          filtered.map((entry) => {
            const category = categoryById.get(entry.categoryId);
            const active = entry.id === editingAnnotationId;

            return (
              <button
                key={entry.id}
                type="button"
                onClick={() => selectAnnotation(entry.id)}
                className={`block w-full rounded-md border px-2.5 py-2 text-left transition-colors ${
                  active
                    ? "border-[#3a4a68] bg-[#161c27]"
                    : "border-transparent hover:border-edge hover:bg-raised"
                }`}
              >
                <span className="flex items-center gap-2">
                  <span
                    className="size-2 shrink-0 rounded-full"
                    style={{ backgroundColor: category?.color ?? "#9ca3af" }}
                  />
                  <span className="truncate text-[11px] text-muted">
                    {category?.name ?? "Uncategorised"}
                  </span>
                  <span
                    className={`ml-auto shrink-0 rounded border px-1.5 py-0.5 text-[10px] ${STATUS_TONES[entry.status]}`}
                  >
                    {STATUS_LABELS[entry.status]}
                  </span>
                </span>
                <span className="mt-1 line-clamp-2 block text-[12px] text-ink">
                  {entry.comment}
                </span>
                <span className="mt-1 flex items-center gap-1.5 font-mono text-[10px] text-faint">
                  <span className="truncate">{rangeText(entry)}</span>
                  {entry.priority ? (
                    <span
                      className={`shrink-0 rounded border px-1 py-0.5 font-sans text-[9px] uppercase ${PRIORITY_TONES[entry.priority]}`}
                    >
                      {PRIORITY_LABELS[entry.priority]}
                    </span>
                  ) : null}
                  {entry.screenshotPath ? (
                    <span>
                      · shot
                      {entry.screenshotFrameIndex !== null &&
                      entry.screenshotFrameIndex !== undefined
                        ? ` f${entry.screenshotFrameIndex}`
                        : ""}
                    </span>
                  ) : null}
                </span>
              </button>
            );
          })
        )}
      </div>

      <div className="shrink-0 border-t border-edge px-3 py-3">
        {editorSelection ? (
          <AnnotationEditor
            key={annotation?.id ?? "draft"}
            annotation={annotation}
            selection={editorSelection}
            categories={categories}
            busy={busy}
            onCancel={() => setEditingAnnotation(null)}
          />
        ) : (
          <div className="space-y-1 text-center">
            <p className="text-[11px] text-muted">
              {project
                ? "No frame selected"
                : "No project open"}
            </p>
            <p className="text-[10px] leading-relaxed text-faint">
              {project
                ? "Click a frame for a point note or drag across frames for a range."
                : "Open a project to write feedback against decoded frames."}
            </p>
          </div>
        )}
      </div>
    </aside>
  );
}
