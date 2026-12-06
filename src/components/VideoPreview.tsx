import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/Button";
import { copyText } from "@/lib/clipboard";
import {
  formatDuration,
  formatFrameReference,
  formatTimecode,
} from "@/lib/format";
import {
  frameAtSeconds,
  frameIndexAtTime,
  frameRateLabel,
  isValidRate,
  timeOfFrame,
} from "@/lib/frames";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";

const SPEEDS = [0.5, 1, 1.25, 1.5, 2];

export function VideoPreview() {
  const project = useWorkspaceStore((state) => state.project);
  const busy = useWorkspaceStore((state) => state.busy);
  const importMediaFromDialog = useWorkspaceStore(
    (state) => state.importMediaFromDialog,
  );
  const relinkMediaFromDialog = useWorkspaceStore(
    (state) => state.relinkMediaFromDialog,
  );

  const frameIndex = useWorkspaceStore((state) => state.frameIndex);
  const seekRequest = useWorkspaceStore((state) => state.seekRequest);
  const setPlayheadFrame = useWorkspaceStore(
    (state) => state.setPlayheadFrame,
  );
  const requestSeek = useWorkspaceStore((state) => state.requestSeek);
  const selection = useWorkspaceStore((state) => state.selection);
  const loopSelection = useWorkspaceStore((state) => state.loopSelection);
  const setLoopSelection = useWorkspaceStore(
    (state) => state.setLoopSelection,
  );
  const setNotice = useWorkspaceStore((state) => state.setNotice);

  const media = project?.media ?? null;
  const rate = media?.nominalFrameRate ?? null;
  const sourcePath = media?.sourcePath ?? null;

  const frameSeconds = frameIndex?.seconds ?? null;

  const videoRef = useRef<HTMLVideoElement>(null);
  const scrubTrackRef = useRef<HTMLDivElement>(null);
  const [currentTime, setCurrentTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const [volume, setVolume] = useState(1);
  const [muted, setMuted] = useState(false);
  const [sourceAvailable, setSourceAvailable] = useState(true);
  const [showBurnIn, setShowBurnIn] = useState(false);

  const frame = frameSeconds
    ? frameAtSeconds(frameSeconds, currentTime)
    : isValidRate(rate)
      ? frameIndexAtTime(currentTime, rate)
      : 0;

  useEffect(() => {
    setCurrentTime(0);
    setPlaying(false);
    setSpeed(1);

    if (!sourcePath) {
      setSourceAvailable(true);
      return;
    }

    let cancelled = false;

    void ipc
      .mediaSourceStatus(sourcePath)
      .then((status) => {
        if (!cancelled) {
          setSourceAvailable(status.available);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setSourceAvailable(true);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [sourcePath]);

  useEffect(() => {
    if (!media) {
      setPlayheadFrame(null);
      return;
    }

    setPlayheadFrame(frame);
  }, [frame, media, setPlayheadFrame]);

  useEffect(() => {
    if (!seekRequest) {
      return;
    }

    const video = videoRef.current;

    if (!video) {
      return;
    }

    const limit = Number.isFinite(video.duration)
      ? video.duration
      : seekRequest.seconds;

    video.pause();
    video.currentTime = Math.min(seekRequest.seconds, limit);
    setCurrentTime(video.currentTime);
  }, [seekRequest]);

  const loopRange = useMemo(() => {
    if (!loopSelection || !selection || !frameSeconds) {
      return null;
    }

    const startFrame = Math.max(
      0,
      Math.min(selection.start, frameSeconds.length - 1),
    );
    const lastFrame = Math.max(
      startFrame,
      Math.min(selection.end - 1, frameSeconds.length - 1),
    );
    const start = frameSeconds[startFrame];
    const end =
      lastFrame + 1 < frameSeconds.length
        ? frameSeconds[lastFrame + 1]
        : (media?.durationSeconds ?? start);

    return end > start ? { start, end } : null;
  }, [
    loopSelection,
    selection?.start,
    selection?.end,
    frameSeconds,
    media?.durationSeconds,
  ]);

  useEffect(() => {
    if (!playing) {
      return;
    }

    let handle = 0;

    const tick = () => {
      const video = videoRef.current;

      if (video) {
        if (loopRange && video.currentTime >= loopRange.end) {
          video.currentTime = loopRange.start;
        }

        setCurrentTime(video.currentTime);
      }

      handle = requestAnimationFrame(tick);
    };

    handle = requestAnimationFrame(tick);

    return () => cancelAnimationFrame(handle);
  }, [playing, loopRange]);

  const applyPlaybackSettings = useCallback(() => {
    const video = videoRef.current;

    if (!video) {
      return;
    }

    video.playbackRate = speed;
    video.volume = volume;
    video.muted = muted;
  }, [speed, volume, muted]);

  useEffect(() => {
    applyPlaybackSettings();
  }, [applyPlaybackSettings]);

  const togglePlayback = useCallback(() => {
    const video = videoRef.current;

    if (!video) {
      return;
    }

    if (video.paused) {
      void video.play();
    } else {
      video.pause();
    }
  }, []);

  const stepFrames = useCallback(
    (delta: number) => {
      const video = videoRef.current;

      const fallbackRate = isValidRate(rate) ? rate : null;

      if (!video) {
        return;
      }

      let currentFrame: number;

      if (frameSeconds) {
        currentFrame = frameAtSeconds(frameSeconds, video.currentTime);
      } else if (fallbackRate) {
        currentFrame = frameIndexAtTime(video.currentTime, fallbackRate);
      } else {
        return;
      }

      video.pause();

      const limit = frameSeconds ? frameSeconds.length - 1 : Number.MAX_SAFE_INTEGER;
      const nextFrame = Math.min(limit, Math.max(0, currentFrame + delta));
      const target = frameSeconds
        ? frameSeconds[nextFrame]
        : fallbackRate
          ? timeOfFrame(nextFrame, fallbackRate)
          : 0;

      video.currentTime = Number.isFinite(video.duration)
        ? Math.min(target, video.duration)
        : target;
      setCurrentTime(video.currentTime);
    },
    [rate, frameSeconds],
  );

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;

      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }

      if (!media || event.ctrlKey || event.metaKey || event.altKey) {
        return;
      }

      const state = useWorkspaceStore.getState();

      if (
        state.dialogOpen ||
        state.categoryDialogOpen ||
        state.exportDialogOpen ||
        state.settingsDialogOpen ||
        state.shortcutHelpOpen
      ) {
        return;
      }

      if (event.code === "Space") {
        event.preventDefault();
        togglePlayback();
      } else if (event.code === "ArrowLeft") {
        event.preventDefault();
        stepFrames(event.shiftKey ? -10 : -1);
      } else if (event.code === "ArrowRight") {
        event.preventDefault();
        stepFrames(event.shiftKey ? 10 : 1);
      } else if (event.key.toLowerCase() === "j") {
        event.preventDefault();
        stepFrames(event.shiftKey ? -10 : -1);
      } else if (event.key.toLowerCase() === "k") {
        event.preventDefault();
        videoRef.current?.pause();
      } else if (event.key.toLowerCase() === "l") {
        event.preventDefault();
        void videoRef.current?.play();
      }
    };

    window.addEventListener("keydown", onKeyDown);

    return () => window.removeEventListener("keydown", onKeyDown);
  }, [media, togglePlayback, stepFrames]);

  const copyReference = useCallback(async () => {
    const reference = formatFrameReference(frame, rate);
    const copied = await copyText(reference);

    setNotice(copied ? `Copied ${reference}` : "Could not copy the frame reference.");
  }, [frame, rate, setNotice]);

  const frameLabel = frameSeconds
    ? `frame ${frame} of ${frameSeconds.length}`
    : media?.isVariableFrameRate
      ? `~frame ${frame}`
      : `frame ${frame}`;

  const durationSeconds = media?.durationSeconds ?? null;
  const clipProgress =
    durationSeconds && durationSeconds > 0
      ? Math.min(1, Math.max(0, currentTime / durationSeconds))
      : 0;

  const seekFromPointer = useCallback(
    (clientX: number) => {
      const track = scrubTrackRef.current;

      if (!track || !durationSeconds) {
        return;
      }

      const rect = track.getBoundingClientRect();
      const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));

      requestSeek(ratio * durationSeconds);
    },
    [durationSeconds, requestSeek],
  );

  return (
    <section className="flex min-h-0 flex-1 flex-col bg-canvas">
      <div className="relative flex min-h-0 flex-1 items-center justify-center p-6">
        {media && sourceAvailable ? (
          <video
            ref={videoRef}
            src={convertFileSrc(media.sourcePath)}
            className="h-full w-full rounded-lg bg-black object-contain"
            playsInline
            onLoadedMetadata={applyPlaybackSettings}
            onPlay={() => setPlaying(true)}
            onPause={() => setPlaying(false)}
            onEnded={() => {
              if (loopRange && videoRef.current) {
                videoRef.current.currentTime = loopRange.start;
                setCurrentTime(loopRange.start);
                void videoRef.current.play();
                return;
              }

              setPlaying(false);
            }}
            onTimeUpdate={(event) => setCurrentTime(event.currentTarget.currentTime)}
          />
        ) : media ? (
          <div className="flex max-w-md flex-col items-center gap-3 text-center">
            <div className="grid size-11 place-items-center rounded-lg border border-[#4a2226] bg-[#2a1518] text-[#f87171]">
              <svg
                viewBox="0 0 24 24"
                className="size-5"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.5"
                aria-hidden="true"
              >
                <path d="M12 9v4m0 4h.01M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0Z" />
              </svg>
            </div>
            <div className="space-y-1">
              <h2 className="text-[14px] font-medium text-ink">
                Source video is unavailable
              </h2>
              <p className="break-all text-[11px] leading-relaxed text-muted">
                {media.sourcePath}
              </p>
              <p className="text-[11px] text-faint">
                Move the file back, or relink the project to a new location.
              </p>
            </div>
            <Button
              variant="primary"
              size="sm"
              onClick={() => void relinkMediaFromDialog()}
              disabled={busy}
            >
              Relink video
            </Button>
          </div>
        ) : (
          <div className="flex flex-col items-center gap-4 text-center">
            <div className="grid size-12 place-items-center rounded-lg border border-edge bg-surface text-faint">
              <svg
                viewBox="0 0 24 24"
                className="size-5"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.5"
                aria-hidden="true"
              >
                <rect x="3" y="5" width="18" height="14" rx="2" />
                <path d="M10 10.5v3l3.5-1.5-3.5-1.5Z" fill="currentColor" stroke="none" />
              </svg>
            </div>
            <div className="space-y-1">
              <h2 className="text-[15px] font-medium text-ink">
                Import a video to start a review
              </h2>
              <p className="max-w-sm text-[12px] leading-relaxed text-muted">
                Wichframe reads the exact frame rate, time base and stream timing,
                then maps one timeline cell to one source frame.
              </p>
            </div>
            <Button
              variant="primary"
              onClick={() => void importMediaFromDialog()}
              disabled={!project || busy}
              title={
                project
                  ? "Import a video file"
                  : "Create or open a project before importing video"
              }
              className="mt-1"
            >
              {busy ? "Reading media..." : "Import video"}
            </Button>
          </div>
        )}
        {media && sourceAvailable && showBurnIn ? (
          <div className="pointer-events-none absolute left-8 top-8 rounded bg-black/70 px-2 py-1 font-mono text-[11px] tabular-nums text-[#e5e7eb]">
            {formatTimecode(frame, rate)} · F{frame}
          </div>
        ) : null}
      </div>

      {media ? (
        <div
          role="progressbar"
          aria-label="Clip playhead"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(clipProgress * 100)}
          aria-valuetext={formatDuration(currentTime)}
          onPointerDown={(event) => {
            if (event.button !== 0) {
              return;
            }

            event.currentTarget.setPointerCapture(event.pointerId);
            seekFromPointer(event.clientX);
          }}
          onPointerMove={(event) => {
            if (event.currentTarget.hasPointerCapture(event.pointerId)) {
              seekFromPointer(event.clientX);
            }
          }}
          className="relative h-8 shrink-0 cursor-pointer touch-none"
        >
          <div
            ref={scrubTrackRef}
            className="absolute inset-x-2.5 top-2 h-[3px] bg-[#1f2530]"
          >
            <div
              className="h-full bg-[#22c55e]"
              style={{ width: `${clipProgress * 100}%` }}
            />
            <svg
              viewBox="0 0 20 20"
              aria-hidden="true"
              className="absolute top-0 h-5 w-5 -translate-x-1/2 text-[#22c55e]"
              style={{ left: `${clipProgress * 100}%` }}
            >
              <path d="M0 0h20L10 9 0 0Z" fill="currentColor" />
              <rect x="9.3" y="8.4" width="1.4" height="11.6" fill="currentColor" />
            </svg>
          </div>
        </div>
      ) : null}

      <div className="flex h-12 shrink-0 items-center gap-4 border-t border-edge bg-surface px-4">
        <div className="flex items-baseline gap-2 font-mono text-[13px] tabular-nums text-ink">
          <span>{formatTimecode(frame, rate)}</span>
          <span className="text-[11px] text-muted">{frameLabel}</span>
          <button
            type="button"
            aria-label="Copy frame and timecode"
            title="Copy frame and timecode"
            onClick={() => void copyReference()}
            disabled={!media}
            className="grid size-6 place-items-center self-center rounded text-faint transition-colors hover:bg-raised hover:text-ink disabled:opacity-40"
          >
            <svg viewBox="0 0 24 24" className="size-3.5" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
              <rect x="9" y="9" width="11" height="11" rx="2" />
              <path d="M5 15V5a2 2 0 0 1 2-2h8" />
            </svg>
          </button>
        </div>

        <span className="h-5 w-px bg-edge" />

        <div className="flex items-center gap-1">
          <button
            type="button"
            aria-label="Step back one frame"
            title="Step back one frame (Left arrow)"
            onClick={() => stepFrames(-1)}
            disabled={!media}
            className="grid size-7 place-items-center rounded-md text-muted transition-colors hover:bg-raised hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
          >
            <svg viewBox="0 0 24 24" className="size-4" fill="currentColor" aria-hidden="true">
              <path d="M7 5h2v14H7zM18 5v14l-9-7 9-7Z" />
            </svg>
          </button>
          <button
            type="button"
            aria-label={playing ? "Pause" : "Play"}
            title={playing ? "Pause (Space)" : "Play (Space)"}
            onClick={togglePlayback}
            disabled={!media || !sourceAvailable}
            className="grid size-8 place-items-center rounded-full border border-edge bg-raised text-ink transition-colors hover:border-edge-strong hover:bg-[#1d222b] disabled:cursor-not-allowed disabled:opacity-40"
          >
            {playing ? (
              <svg viewBox="0 0 24 24" className="size-3.5" fill="currentColor" aria-hidden="true">
                <path d="M7 5h4v14H7zM13 5h4v14h-4z" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" className="size-3.5" fill="currentColor" aria-hidden="true">
                <path d="M8 5v14l11-7L8 5Z" />
              </svg>
            )}
          </button>
          <button
            type="button"
            aria-label="Step forward one frame"
            title="Step forward one frame (Right arrow)"
            onClick={() => stepFrames(1)}
            disabled={!media}
            className="grid size-7 place-items-center rounded-md text-muted transition-colors hover:bg-raised hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
          >
            <svg viewBox="0 0 24 24" className="size-4" fill="currentColor" aria-hidden="true">
              <path d="M15 5h2v14h-2zM6 5v14l9-7-9-7Z" />
            </svg>
          </button>
          <span className="mx-1 h-4 w-px bg-edge" />
          <button
            type="button"
            aria-label="Loop selection"
            aria-pressed={loopSelection && Boolean(selection)}
            title={
              selection
                ? loopSelection
                  ? "Stop looping the selected range"
                  : "Loop the selected range"
                : "Select a frame or range to loop"
            }
            onClick={() => setLoopSelection(!loopSelection)}
            disabled={!selection}
            className={`grid size-7 place-items-center rounded-md transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
              loopSelection && selection
                ? "bg-[#12241b] text-[#6ee7a8]"
                : "text-muted hover:bg-raised hover:text-ink disabled:hover:bg-transparent"
            }`}
          >
            <svg viewBox="0 0 24 24" className="size-4" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
              <path d="M17 3l3.5 3.5L17 10" />
              <path d="M20.5 6.5H7.5a3.5 3.5 0 0 0 0 7h1" />
              <path d="M7 21l-3.5-3.5L7 14" />
              <path d="M3.5 17.5h13a3.5 3.5 0 0 0 0-7h-1" />
            </svg>
          </button>
        </div>

        <span className="font-mono text-[11px] tabular-nums text-faint">
          {formatDuration(currentTime)} / {formatDuration(media?.durationSeconds ?? null)}
        </span>

        <div className="ml-auto flex items-center gap-3 text-[11px] text-muted">
          <button
            type="button"
            aria-pressed={showBurnIn}
            title="Show the timecode and frame number over the video"
            onClick={() => setShowBurnIn((value) => !value)}
            disabled={!media}
            className={`rounded-md border px-2 py-0.5 text-[11px] transition-colors disabled:opacity-40 ${
              showBurnIn
                ? "border-edge-strong bg-raised text-ink"
                : "border-transparent text-faint hover:text-muted"
            }`}
          >
            Burn-in
          </button>
          <span className="font-mono text-[11px] text-faint">
            {frameRateLabel(rate)}
          </span>
          <select
            aria-label="Playback speed"
            value={speed}
            onChange={(event) => setSpeed(Number(event.target.value))}
            disabled={!media}
            className="h-6 rounded border border-edge bg-raised px-1.5 font-mono text-[11px] text-ink disabled:opacity-40"
          >
            {SPEEDS.map((option) => (
              <option key={option} value={option}>
                {option.toFixed(2)}x
              </option>
            ))}
          </select>
          {media?.hasAudio ? (
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                aria-label={muted ? "Unmute" : "Mute"}
                onClick={() => setMuted((value) => !value)}
                className="grid size-6 place-items-center rounded text-muted hover:bg-raised hover:text-ink"
              >
                <svg viewBox="0 0 24 24" className="size-4" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true">
                  <path d="M11 5 6 9H3v6h3l5 4V5Z" />
                  {muted ? (
                    <path d="m16 9 5 6m0-6-5 6" />
                  ) : (
                    <path d="M15.5 8.5a5 5 0 0 1 0 7" />
                  )}
                </svg>
              </button>
              <input
                type="range"
                aria-label="Volume"
                min={0}
                max={1}
                step={0.05}
                value={volume}
                onChange={(event) => {
                  setVolume(Number(event.target.value));
                  setMuted(false);
                }}
                className="h-1 w-16 accent-[#5b8cff]"
              />
            </div>
          ) : null}
        </div>
      </div>
    </section>
  );
}
