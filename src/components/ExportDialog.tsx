import { useRef, useState } from "react";
import { Button } from "@/components/ui/Button";
import { useDialogFocus } from "@/lib/dialogFocus";
import { useWorkspaceStore } from "@/store/workspace";
import type { ExportFormat } from "@/types/project";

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
];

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
              })
            }
          >
            Export {format.toUpperCase()}
          </Button>
        </div>
      </div>
    </div>
  );
}
