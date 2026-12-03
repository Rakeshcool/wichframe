import type { Rational } from "@/types/project";

const FRAME_EPSILON = 1e-6;

export function isValidRate(rate: Rational | null | undefined): rate is Rational {
  return !!rate && rate.num > 0 && rate.den > 0;
}

export function frameIndexAtTime(seconds: number, rate: Rational): number {
  if (!isValidRate(rate) || !Number.isFinite(seconds) || seconds <= 0) {
    return 0;
  }

  return Math.floor(seconds * (rate.num / rate.den) + FRAME_EPSILON);
}

export function timeOfFrame(frame: number, rate: Rational): number {
  if (!isValidRate(rate)) {
    return 0;
  }

  return Math.max(0, Math.floor(frame)) * (rate.den / rate.num);
}

export function frameAtSeconds(seconds: number[], time: number): number {
  if (seconds.length === 0) {
    return 0;
  }

  let low = 0;
  let high = seconds.length - 1;
  let found = 0;

  while (low <= high) {
    const middle = Math.floor((low + high) / 2);

    if (seconds[middle] <= time + FRAME_EPSILON) {
      found = middle;
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }

  return found;
}

export function frameRateLabel(rate: Rational | null | undefined): string {
  if (!isValidRate(rate)) {
    return "-- fps";
  }

  return `${(rate.num / rate.den).toFixed(3)} fps`;
}
