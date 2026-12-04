import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { formatDuration } from "@/lib/format";
import { previewQualityOptions } from "@/lib/previewQuality";
import { useWorkspaceStore } from "@/store/workspace";
import type { IndexingStatus, PreviewQuality } from "@/types/project";

const MIN_CELL_WIDTH = 16;
const MAX_CELL_WIDTH = 220;
const DEFAULT_CELL_WIDTH = 56;
const OVERSCAN = 8;
const LABEL_MIN_CELL_WIDTH = 78;
const RULER_MIN_SPACING = 96;

const STATUS_TEXT: Record<IndexingStatus, string> = {
  not_indexed: "Not indexed",
  indexing: "Indexing",
  partially_indexed: "Partially indexed",
  fully_indexed: "Indexed",
  failed: "Index failed",
};

interface FrameCellProps {
  index: number;
  width: number;
  src: string;
  timecode: string;
  selected: boolean;
  onSelect: (index: number) => void;
}

const FrameCell = memo(function FrameCell({
  index,
  width,
  src,
  timecode,
  selected,
  onSelect,
}: FrameCellProps) {
  const [failed, setFailed] = useState(false);
  const showLabel = width >= LABEL_MIN_CELL_WIDTH - 1;

  return (
    <button
      type="button"
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onSelect(index);
        }
      }}
      title={`Frame ${index}`}
      aria-label={`Frame ${index}`}
      aria-pressed={selected}
      className={`absolute top-0 bottom-0 flex flex-col overflow-hidden rounded-[3px] border text-left transition-colors focus-visible:z-10 focus-visible:outline-offset-[-2px] ${
        selected
          ? "border-[#5b8cff] bg-[#16203a]"
          : "border-[#1f2530] bg-[#12161d] hover:border-[#384354]"
      }`}
      style={{ left: index * width, width: Math.max(1, width - 1) }}
    >
      <span className="relative block min-h-0 flex-1 overflow-hidden">
        {failed ? (
          <span className="block h-full w-full bg-[repeating-linear-gradient(135deg,#161b23_0px,#161b23_4px,#1b212b_4px,#1b212b_8px)]" />
        ) : (
          <img
            src={src}
            alt={`Frame ${index}`}
            draggable={false}
            loading="lazy"
            decoding="async"
            onError={() => setFailed(true)}
            className="h-full w-full object-cover"
          />
        )}
      </span>
      {showLabel ? (
        <span className="flex h-4 shrink-0 items-center justify-between gap-1 px-1 font-mono text-[9px] text-faint">
          <span>{index}</span>
          <span className="truncate">{timecode}</span>
        </span>
      ) : null}
    </button>
  );
});

export function Filmstrip() {
  const project = useWorkspaceStore((state) => state.project);
  const frameIndex = useWorkspaceStore((state) => state.frameIndex);
  const indexProgress = useWorkspaceStore((state) => state.indexProgress);
  const playheadFrame = useWorkspaceStore((state) => state.playheadFrame);
  const selection = useWorkspaceStore((state) => state.selection);
  const selectedAnnotationId = useWorkspaceStore(
    (state) => state.selectedAnnotationId,
  );
  const requestSeek = useWorkspaceStore((state) => state.requestSeek);
  const setSelection = useWorkspaceStore((state) => state.setSelection);
  const selectAnnotation = useWorkspaceStore(
    (state) => state.selectAnnotation,
  );
  const startIndexing = useWorkspaceStore((state) => state.startIndexing);
  const previewQuality = useWorkspaceStore((state) => state.previewQuality);
  const previewQualities = useWorkspaceStore(
    (state) => state.previewQualities,
  );
  const setPreviewQuality = useWorkspaceStore(
    (state) => state.setPreviewQuality,
  );

  const media = project?.media ?? null;
  const previewOptions = previewQualityOptions(previewQualities);
  const scrollerRef = useRef<HTMLDivElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<{ anchor: number } | null>(null);
  const pendingMoveRef = useRef<number | null>(null);
  const moveFrameRef = useRef(0);
  const [cellWidth, setCellWidth] = useState(DEFAULT_CELL_WIDTH);
  const [scrollLeft, setScrollLeft] = useState(0);
  const [viewportWidth, setViewportWidth] = useState(0);

  const seconds = frameIndex?.seconds ?? null;
  const frameCount = seconds?.length ?? 0;
  const totalWidth = frameCount * cellWidth;

  useEffect(() => {
    const node = scrollerRef.current;

    if (!node) {
      return;
    }

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setViewportWidth(entry.contentRect.width);
      }
    });

    observer.observe(node);
    setViewportWidth(node.clientWidth);

    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const node = scrollerRef.current;

    if (!node) {
      return;
    }

    const onWheel = (event: WheelEvent) => {
      if (!event.ctrlKey) {
        return;
      }

      event.preventDefault();
      setCellWidth((value) =>
        Math.min(
          MAX_CELL_WIDTH,
          Math.max(MIN_CELL_WIDTH, value - event.deltaY * 0.25),
        ),
      );
    };

    node.addEventListener("wheel", onWheel, { passive: false });

    return () => node.removeEventListener("wheel", onWheel);
  }, []);

  useEffect(() => {
    const node = scrollerRef.current;

    if (!node || playheadFrame === null || frameCount === 0) {
      return;
    }

    const left = playheadFrame * cellWidth;
    const visibleRight = node.scrollLeft + node.clientWidth;

    if (left < node.scrollLeft || left + cellWidth > visibleRight) {
      node.scrollLeft = Math.max(
        0,
        left - node.clientWidth / 2 + cellWidth / 2,
      );
    }
  }, [playheadFrame, cellWidth, frameCount]);

  const thumbnailUrl = useCallback(
    (index: number) => {
      if (!frameIndex) {
        return "";
      }

      const name = `${String(index + 1).padStart(
        frameIndex.thumbnailDigits,
        "0",
      )}.${frameIndex.thumbnailExtension}`;

      return convertFileSrc(`${frameIndex.thumbnailDir}/${name}`);
    },
    [frameIndex],
  );

  const start = Math.max(0, Math.floor(scrollLeft / cellWidth) - OVERSCAN);
  const end = Math.min(
    frameCount,
    Math.ceil((scrollLeft + viewportWidth) / cellWidth) + OVERSCAN,
  );
  const visible: number[] = [];

  for (let index = start; index < end; index += 1) {
    visible.push(index);
  }

  const rulerStep = Math.max(1, Math.ceil(RULER_MIN_SPACING / cellWidth));
  const ticks: number[] = [];

  if (seconds) {
    for (
      let index = Math.floor(start / rulerStep) * rulerStep;
      index < end;
      index += rulerStep
    ) {
      ticks.push(index);
    }
  }

  const frameAt = (clientX: number) => {
    const node = contentRef.current;

    if (!node) {
      return 0;
    }

    const offset = clientX - node.getBoundingClientRect().left;
    const index = Math.floor(offset / cellWidth);

    return Math.min(frameCount - 1, Math.max(0, index));
  };

  const selectFrame = useCallback(
    (index: number) => {
      if (!seconds) {
        return;
      }

      setSelection({ start: index, end: index + 1 });
      requestSeek(seconds[index]);
    },
    [seconds, setSelection, requestSeek],
  );

  const flushDragMove = () => {
    moveFrameRef.current = 0;
    const drag = dragRef.current;
    const index = pendingMoveRef.current;

    if (!drag || index === null) {
      return;
    }

    const next = {
      start: Math.min(drag.anchor, index),
      end: Math.max(drag.anchor, index) + 1,
    };
    const current = useWorkspaceStore.getState().selection;

    if (current && current.start === next.start && current.end === next.end) {
      return;
    }

    setSelection(next);
  };

  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !seconds || frameCount === 0) {
      return;
    }

    const index = frameAt(event.clientX);

    dragRef.current = { anchor: index };
    event.currentTarget.setPointerCapture(event.pointerId);
    setSelection({ start: index, end: index + 1 });
    requestSeek(seconds[index]);
  };

  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current || !seconds) {
      return;
    }

    pendingMoveRef.current = frameAt(event.clientX);

    if (moveFrameRef.current) {
      return;
    }

    moveFrameRef.current = requestAnimationFrame(flushDragMove);
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current) {
      return;
    }

    if (moveFrameRef.current) {
      cancelAnimationFrame(moveFrameRef.current);
      moveFrameRef.current = 0;
      flushDragMove();
    }

    pendingMoveRef.current = null;
    dragRef.current = null;
    event.currentTarget.releasePointerCapture(event.pointerId);

    const finalSelection = useWorkspaceStore.getState().selection;

    if (finalSelection && seconds) {
      requestSeek(
        seconds[Math.min(finalSelection.start, seconds.length - 1)],
      );
    }
  };

  const selectedStart = selection?.start ?? -1;
  const selectedEnd = selection?.end ?? -1;
  const selectionLabel = (() => {
    if (!selection || !seconds) {
      return "No selection";
    }

    const first = Math.min(selection.start, frameCount - 1);
    const last = Math.min(selection.end - 1, frameCount - 1);

    return first === last
      ? `Frame ${first} · ${formatDuration(seconds[first])}`
      : `Frames ${first}–${last} · ${formatDuration(seconds[first])} – ${formatDuration(seconds[last])}`;
  })();

  const indexing = indexProgress?.status === "indexing";
  const percent =
    indexProgress && indexProgress.framesTotal > 0
      ? Math.min(
          100,
          Math.round((indexProgress.framesDone / indexProgress.framesTotal) * 100),
        )
      : 0;
  const failed =
    !indexing &&
    (indexProgress?.status === "failed" || media?.indexingStatus === "failed");
  const partial =
    !indexing &&
    !failed &&
    (indexProgress?.status === "partially_indexed" ||
      media?.indexingStatus === "partially_indexed" ||
      frameIndex?.indexingStatus === "partially_indexed");
  const availableFrames = frameIndex?.frameCount ?? media?.indexedFrameCount ?? 0;
  const failureDetail = (
    indexProgress?.message ??
    media?.warnings.find((warning) => warning.startsWith("Frame indexing failed:")) ??
    "Frame indexing did not finish."
  ).replace(/^Frame indexing failed:\s*/, "");
  const partialDetail =
    media?.declaredFrameCount !== null &&
    media?.declaredFrameCount !== undefined &&
    media.declaredFrameCount > availableFrames
      ? `Only ${availableFrames} of ${media.declaredFrameCount} declared frames were decoded; missing frames are not shown.`
      : `Only ${availableFrames} frames were decoded; missing frames are not shown.`;
  const statusLabel = indexing
    ? `Indexing ${indexProgress.framesDone} / ${indexProgress.framesTotal || "?"} frames`
    : media
      ? `${STATUS_TEXT[media.indexingStatus]}${frameIndex ? `: ${frameCount} frames` : ""}`
      : "No media";

  const annotations = project?.annotations ?? [];
  const categoryColors = new Map(
    (project?.categories ?? []).map((category) => [
      category.id,
      category.color,
    ]),
  );
  const visibleAnnotations = useMemo(
    () =>
      annotations.filter(
        (annotation) =>
          annotation.startFrameIndex < end &&
          (annotation.kind === "point"
            ? annotation.startFrameIndex >= start
            : annotation.endFrameIndex > start),
      ),
    [annotations, start, end],
  );

  return (
    <section className="flex h-[236px] shrink-0 flex-col border-t border-edge bg-surface">
      <div className="flex h-9 shrink-0 items-center gap-3 px-4">
        <h2 className="text-[11px] font-semibold tracking-[0.14em] text-faint uppercase">
          Timeline
        </h2>
        <span role="status" className="text-[11px] text-muted">
          {statusLabel}
        </span>
        <span className="min-w-0 truncate font-mono text-[10px] text-faint">
          {selectionLabel}
        </span>

        <div className="ml-auto flex items-center gap-3">
          <label className="flex items-center gap-1.5 font-mono text-[10px] text-faint">
            <span>Preview</span>
            <select
              aria-label="Preview quality"
              value={previewQuality}
              onChange={(event) =>
                void setPreviewQuality(event.target.value as PreviewQuality)
              }
              disabled={!media || indexing}
              title="Lower quality re-indexes with smaller thumbnails and uses less disk."
              className="h-6 rounded border border-edge bg-canvas px-1.5 font-mono text-[10px] text-muted hover:border-edge-strong hover:text-ink disabled:opacity-40"
            >
              {previewOptions.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.height === null
                    ? option.label
                    : `${option.label} · ${option.height}px`}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            aria-label="Zoom out filmstrip"
            onClick={() =>
              setCellWidth((value) => Math.max(MIN_CELL_WIDTH, value / 1.5))
            }
            disabled={!frameIndex}
            className="grid size-6 place-items-center rounded border border-edge bg-canvas text-[13px] text-muted hover:text-ink disabled:opacity-40"
          >
            -
          </button>
          <input
            type="range"
            aria-label="Filmstrip zoom"
            min={MIN_CELL_WIDTH}
            max={MAX_CELL_WIDTH}
            step={1}
            value={Math.round(cellWidth)}
            disabled={!frameIndex}
            onChange={(event) => setCellWidth(Number(event.target.value))}
            className="h-1 w-28 accent-[#5b8cff]"
          />
          <button
            type="button"
            aria-label="Zoom in filmstrip"
            onClick={() =>
              setCellWidth((value) => Math.min(MAX_CELL_WIDTH, value * 1.5))
            }
            disabled={!frameIndex}
            className="grid size-6 place-items-center rounded border border-edge bg-canvas text-[13px] text-muted hover:text-ink disabled:opacity-40"
          >
            +
          </button>
          <span className="w-14 text-right font-mono text-[10px] text-faint">
            {Math.round(cellWidth)} px
          </span>
        </div>
      </div>

      {indexing ? (
        <div className="h-0.5 shrink-0 bg-canvas">
          <div
            className="h-full bg-accent transition-[width] duration-150"
            style={{ width: `${percent}%` }}
          />
        </div>
      ) : null}

      {failed || partial ? (
        <div
          role="status"
          className={`flex shrink-0 items-start gap-3 border-b px-4 py-2 ${
            failed
              ? "border-[#4a2226] bg-[#2a1518]"
              : "border-[#4a3a1a] bg-[#2a2010]"
          }`}
        >
          <div className="min-w-0 flex-1">
            <p className="text-[11px] font-semibold text-ink">
              {failed ? "Indexing failed" : "Partial index"}
            </p>
            <p
              className={`text-[11px] ${
                failed ? "text-[#fecaca]" : "text-[#fbbf24]"
              }`}
            >
              {failed ? failureDetail : partialDetail}
            </p>
          </div>
          <button
            type="button"
            onClick={() => void startIndexing(true)}
            className="shrink-0 rounded border border-edge bg-raised px-2.5 py-1 text-[11px] text-ink hover:border-edge-strong"
          >
            {failed ? "Retry indexing" : "Re-index"}
          </button>
        </div>
      ) : null}

      <div
        ref={scrollerRef}
        onScroll={(event) => setScrollLeft(event.currentTarget.scrollLeft)}
        className="relative min-h-0 flex-1 overflow-x-auto overflow-y-hidden bg-canvas"
      >
        {seconds && frameCount > 0 ? (
          <div
            ref={contentRef}
            role="group"
            aria-label="Filmstrip frames"
            onPointerDown={onPointerDown}
            onPointerMove={onPointerMove}
            onPointerUp={onPointerUp}
            onPointerCancel={onPointerUp}
            className="relative h-full touch-none select-none"
            style={{ width: totalWidth }}
          >
            {ticks.map((index) => (
              <span
                key={`tick-${index}`}
                className="pointer-events-none absolute top-0.5 font-mono text-[10px] text-faint"
                style={{ left: index * cellWidth + 3 }}
              >
                {formatDuration(seconds[index])}
              </span>
            ))}

            {visibleAnnotations.map((annotation) => {
              const span =
                (annotation.kind === "point"
                  ? annotation.startFrameIndex + 1
                  : annotation.endFrameIndex) - annotation.startFrameIndex;

              return (
                <button
                  key={annotation.id}
                  type="button"
                  onPointerDown={(event) => event.stopPropagation()}
                  onClick={(event) => {
                    event.stopPropagation();
                    selectAnnotation(annotation.id);
                  }}
                  title={`${annotation.comment} (frames ${annotation.startFrameIndex}–${Math.max(annotation.startFrameIndex, annotation.endFrameIndex - 1)})`}
                  aria-label={`Feedback at frame ${annotation.startFrameIndex}`}
                  className={`absolute top-[18px] h-1.5 rounded-full ${
                    annotation.id === selectedAnnotationId
                      ? "ring-1 ring-white/70"
                      : "opacity-75 hover:opacity-100"
                  }`}
                  style={{
                    left: annotation.startFrameIndex * cellWidth,
                    width: Math.max(4, span * cellWidth),
                    backgroundColor:
                      categoryColors.get(annotation.categoryId) ?? "#9ca3af",
                  }}
                />
              );
            })}

            <div className="absolute inset-x-0 top-[26px] bottom-0">
              {visible.map((index) => {
                const inSelection =
                  selection !== null &&
                  index >= selectedStart &&
                  index < selectedEnd;

                return (
                  <FrameCell
                    key={index}
                    index={index}
                    width={cellWidth}
                    src={thumbnailUrl(index)}
                    timecode={formatDuration(seconds[index])}
                    selected={inSelection}
                    onSelect={selectFrame}
                  />
                );
              })}
            </div>

            {playheadFrame !== null && playheadFrame < frameCount ? (
              <div
                className="pointer-events-none absolute top-[22px] bottom-0 w-px bg-[#5b8cff]"
                style={{ left: playheadFrame * cellWidth + cellWidth / 2 }}
              />
            ) : null}
          </div>
        ) : (
          <div className="flex h-full items-center justify-center px-6">
            <div className="max-w-md space-y-1 text-center">
              <p className="text-[12px] text-muted">
                {media
                  ? failed
                    ? "No indexed frames are available."
                    : "Decoding every presentation frame and writing one thumbnail per frame."
                  : "The filmstrip builds here from the imported source frames."}
              </p>
              <p className="text-[11px] leading-relaxed text-faint">
                Every source frame gets its own cell, keyed to its decoded
                presentation timestamp.
              </p>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
