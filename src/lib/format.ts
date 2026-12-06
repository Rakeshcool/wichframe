import type { Rational } from "@/types/project";

function pad(value: number): string {
  return value.toString().padStart(2, "0");
}

export function formatTimecode(frameIndex: number, fps: Rational | null): string {
  if (!fps || fps.num <= 0 || fps.den <= 0) {
    return "00:00:00:00";
  }

  const fpsValue = fps.num / fps.den;
  const nominalRate = Math.max(1, Math.round(fpsValue));
  const safeFrame = Math.max(0, Math.floor(frameIndex));
  const totalSeconds = Math.floor(safeFrame / fpsValue);
  const frames = safeFrame % nominalRate;
  const seconds = totalSeconds % 60;
  const minutes = Math.floor(totalSeconds / 60) % 60;
  const hours = Math.floor(totalSeconds / 3600);

  return `${pad(hours)}:${pad(minutes)}:${pad(seconds)}:${pad(frames)}`;
}

export function formatFrameReference(
  frameIndex: number,
  fps: Rational | null,
): string {
  const frame = Math.max(0, Math.floor(frameIndex));

  return `frame ${frame} · ${formatTimecode(frame, fps)}`;
}

export function formatTimecodeRange(
  startFrame: number,
  lastFrame: number,
  fps: Rational | null,
): string {
  if (lastFrame <= startFrame) {
    return formatTimecode(startFrame, fps);
  }

  return `${formatTimecode(startFrame, fps)} – ${formatTimecode(lastFrame, fps)}`;
}

export function formatDuration(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) {
    return "--:--.-";
  }

  const wholeMinutes = Math.floor(seconds / 60);
  const remainingSeconds = seconds - wholeMinutes * 60;
  const paddedSeconds = remainingSeconds.toFixed(3).padStart(6, "0");

  return `${pad(wholeMinutes)}:${paddedSeconds}`;
}

export function formatFrameCount(frames: number | null): string {
  if (frames === null || !Number.isFinite(frames)) {
    return "--";
  }

  return Math.trunc(frames).toLocaleString("en-US");
}
