import { useRef, useState } from "react";
import { Button } from "@/components/ui/Button";
import { useDialogFocus } from "@/lib/dialogFocus";
import { useWorkspaceStore } from "@/store/workspace";
import type {
  ExportFormat,
  PdfImageFormat,
  PdfQuality,
} from "@/types/project";

const PDF_QUALITIES: Array<{
  id: PdfQuality;
  title: string;
  description: string;
}> = [
  {
    id: "high",
    title: "High - 1080p",
    description:
      "Screenshots keep up to 1080 px on the short side. Sharpest, largest file.",
  },
  {
    id: "medium",
    title: "Medium - 720p",
    description: "Up to 720 px on the short side. Crisp with a smaller file.",
  },
  {
    id: "low",
    title: "Low - 480p",
    description: "Up to 480 px on the short side. Good for quick reviews.",
  },
  {
    id: "ultra_low",
    title: "Ultra low - 240p",
    description: "Up to 240 px on the short side. Smallest file, softest images.",
  },
];

const IMAGE_FORMATS: Array<{
  id: PdfImageFormat;
  title: string;
  description: string;
}> = [
  {
    id: "png",
    title: "PNG - lossless",
    description: "Keeps every pixel exactly. Largest file.",
  },
  {
    id: "jpeg",
    title: "JPEG - smaller",
    description: "Much smaller file with slight compression artifacts.",
  },
];

const FORMATS: Array<{
  id: ExportFormat;
  title: string;
  description: string;
}> = [
  {
    id: "json",
    title: "JSON",
    description: "Canonical machine-readable export with exact PTS and frame data.",
  },
  {
    id: "csv",
    title: "CSV",
    description: "One row per annotation for spreadsheets and issue trackers.",
  },
  {
    id: "pdf",
    title: "PDF",
    description: "Readable review report with entries, timecodes and screenshots.",
  },
  {
    id: "markdown",
    title: "Markdown",
    description:
      "Editable notes for Notion, Linear or a pull request, with frame ranges and screenshots.",
  },
];

function SelectRow<T extends string>({
  id,
  label,
  description,
  value,
  options,
  disabled,
  onChange,
}: {
  id: string;
  label: string;
  description: string;
  value: T;
  options: Array<{ id: T; title: string }>;
  disabled: boolean;
  onChange: (value: T) => void;
}) {
  return (
    <div className="mt-2 flex items-center justify-between gap-3 text-[11px] text-muted">
      <label htmlFor={id} className="min-w-0">
        {label}
        <span className="mt-0.5 block text-[10px] leading-snug text-faint">
          {description}
        </span>
      </label>
      <select
        id={id}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value as T)}
        className="shrink-0 rounded-md border border-edge bg-raised px-2 py-1 text-[11px] text-ink disabled:opacity-50"
      >
        {options.map((entry) => (
          <option key={entry.id} value={entry.id}>
            {entry.title}
          </option>
        ))}
      </select>
    </div>
  );
}

export function ExportDialog() {
  const open = useWorkspaceStore((state) => state.exportDialogOpen);
  const setOpen = useWorkspaceStore((state) => state.setExportDialogOpen);
  const exportProject = useWorkspaceStore((state) => state.exportProject);
  const busy = useWorkspaceStore((state) => state.busy);
  const project = useWorkspaceStore((state) => state.project);
  const annotations = project?.annotations ?? [];
  const [format, setFormat] = useState<ExportFormat>("pdf");
  const [includeResolved, setIncludeResolved] = useState(true);
  const [includeScreenshots, setIncludeScreenshots] = useState(true);
  const pdfQuality = useWorkspaceStore((state) => state.pdfQuality);
  const pdfImageFormat = useWorkspaceStore((state) => state.pdfImageFormat);
  const setPdfPreferences = useWorkspaceStore(
    (state) => state.setPdfPreferences,
  );
  const panelRef = useRef<HTMLDivElement>(null);

  useDialogFocus(open && project !== null, panelRef, () => setOpen(false));

  if (!open || !project) {
    return null;
  }

  const included = includeResolved
    ? annotations.length
    : annotations.filter(
        (entry) => entry.status !== "resolved" && entry.status !== "approved",
      ).length;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-6 backdrop-blur-sm"
      role="presentation"
    >
      <div
        ref={panelRef}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-labelledby="export-dialog-title"
        className="w-full max-w-[520px] rounded-xl border border-edge bg-surface shadow-2xl"
      >
        <div className="border-b border-edge px-5 py-4">
          <h2
            id="export-dialog-title"
            className="text-[14px] font-medium text-ink"
          >
            Export review
          </h2>
          <p className="mt-1 text-[11px] text-faint">
            {project.name} · {included} of {annotations.length} entries included
          </p>
        </div>

        <div className="space-y-2 px-5 py-4">
          <div role="radiogroup" aria-label="Export format" className="space-y-2">
            {FORMATS.map((entry) => (
              <label
                key={entry.id}
                className={`flex cursor-pointer items-start gap-3 rounded-lg border px-3 py-2.5 transition-colors ${
                  format === entry.id
                    ? "border-[#3a4a68] bg-[#161c27]"
                    : "border-edge hover:bg-raised"
                }`}
              >
                <input
                  type="radio"
                  name="export-format"
                  value={entry.id}
                  checked={format === entry.id}
                  onChange={() => setFormat(entry.id)}
                  className="mt-0.5 size-3.5 accent-[#5b8cff]"
                />
                <span className="min-w-0">
                  <span className="block text-[12px] font-medium text-ink">
                    {entry.title}
                  </span>
                  <span className="mt-0.5 block text-[11px] leading-snug text-faint">
                    {entry.description}
                  </span>
                </span>
              </label>
            ))}
          </div>

          <label className="mt-2 flex items-center gap-2 text-[11px] text-muted">
            <input
              type="checkbox"
              checked={includeResolved}
              onChange={(event) => setIncludeResolved(event.target.checked)}
              className="size-3.5 accent-[#5b8cff]"
            />
            Include resolved and approved feedback
          </label>

          <label className="flex items-center gap-2 text-[11px] text-muted">
            <input
              type="checkbox"
              checked={includeScreenshots}
              onChange={(event) => setIncludeScreenshots(event.target.checked)}
              className="size-3.5 accent-[#5b8cff]"
            />
            Include captured screenshots
          </label>

          {format === "pdf" ? (
            <>
              <SelectRow
                id="pdf-quality"
                label="Screenshot quality"
                description={
                  PDF_QUALITIES.find((entry) => entry.id === pdfQuality)
                    ?.description ?? ""
                }
                value={pdfQuality}
                options={PDF_QUALITIES}
                disabled={!includeScreenshots}
                onChange={(value) =>
                  void setPdfPreferences(value, pdfImageFormat)
                }
              />
              <SelectRow
                id="pdf-image-format"
                label="Screenshot format"
                description={`${
                  IMAGE_FORMATS.find((entry) => entry.id === pdfImageFormat)
                    ?.description ?? ""
                } JPEG and WebP screenshots are decoded automatically.`}
                value={pdfImageFormat}
                options={IMAGE_FORMATS}
                disabled={!includeScreenshots}
                onChange={(value) =>
                  void setPdfPreferences(pdfQuality, value)
                }
              />
            </>
          ) : null}

          {included === 0 ? (
            <p
              role="status"
              className="rounded-md border border-[#4a3a1a] bg-[#2a2010] px-3 py-2 text-[11px] leading-relaxed text-[#fbbf24]"
            >
              Nothing matches these options. Include resolved feedback or add a
              comment before exporting.
            </p>
          ) : null}
        </div>

        <div className="flex justify-end gap-2 border-t border-edge px-5 py-3">
          <Button size="sm" variant="ghost" onClick={() => setOpen(false)}>
            Cancel
          </Button>
          <Button
            size="sm"
            variant="primary"
            disabled={busy || included === 0}
            onClick={() =>
              void exportProject(format, {
                includeResolved,
                includeScreenshots,
                pdfQuality,
                pdfImageFormat,
              })
            }
          >
            Export {format === "markdown" ? "Markdown" : format.toUpperCase()}
          </Button>
        </div>
      </div>
    </div>
  );
}
