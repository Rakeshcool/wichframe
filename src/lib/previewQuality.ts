import type { PreviewQuality, PreviewQualityInfo } from "@/types/project";

export const PREVIEW_QUALITY_ORDER: PreviewQuality[] = [
  "full",
  "half",
  "third",
  "quarter",
];

const PREVIEW_QUALITY_LABELS: Record<PreviewQuality, string> = {
  full: "Full",
  half: "Half",
  third: "Third",
  quarter: "Quarter",
};

export interface PreviewQualityOption {
  value: PreviewQuality;
  label: string;
  height: number | null;
}

export function previewQualityOptions(
  qualities: PreviewQualityInfo[],
): PreviewQualityOption[] {
  return PREVIEW_QUALITY_ORDER.map((value) => ({
    value,
    label: PREVIEW_QUALITY_LABELS[value],
    height: qualities.find((entry) => entry.quality === value)?.height ?? null,
  }));
}

export function previewQualityOption(
  quality: PreviewQuality,
  qualities: PreviewQualityInfo[],
): PreviewQualityOption {
  const options = previewQualityOptions(qualities);

  return options.find((option) => option.value === quality) ?? options[0];
}
