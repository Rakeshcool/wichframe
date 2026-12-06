import { useRef } from "react";
import { Button } from "@/components/ui/Button";
import { useDialogFocus } from "@/lib/dialogFocus";
import { useWorkspaceStore } from "@/store/workspace";

const SHORTCUTS: Array<{ keys: string[]; action: string }> = [
  { keys: ["Space"], action: "Play or pause" },
  { keys: ["K"], action: "Pause" },
  { keys: ["L"], action: "Play" },
  { keys: ["J"], action: "Step back one frame" },
  { keys: ["Shift", "J / L"], action: "Step ten frames back or forward" },
  { keys: ["←", "→"], action: "Step one frame back or forward" },
  { keys: ["Shift", "← / →"], action: "Step ten frames back or forward" },
  { keys: ["N"], action: "Write feedback for the current selection" },
  { keys: ["Delete"], action: "Delete the selected or edited feedback" },
  { keys: ["Ctrl", "Z"], action: "Undo the last feedback delete" },
  { keys: ["Esc"], action: "Clear the selection or close the editor" },
  { keys: ["Ctrl", "S"], action: "Save the project" },
  { keys: ["Ctrl", "O"], action: "Open a project" },
  { keys: ["E"], action: "Open the export dialog" },
  { keys: ["?"], action: "Show this shortcut list" },
];

export function ShortcutsDialog() {
  const open = useWorkspaceStore((state) => state.shortcutHelpOpen);
  const setOpen = useWorkspaceStore((state) => state.setShortcutHelpOpen);
  const panelRef = useRef<HTMLDivElement>(null);

  useDialogFocus(open, panelRef, () => setOpen(false));

  if (!open) {
    return null;
  }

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
        aria-labelledby="shortcuts-dialog-title"
        className="max-h-[calc(100vh-48px)] w-full max-w-[460px] overflow-y-auto rounded-xl border border-edge bg-surface shadow-2xl"
      >
        <div className="border-b border-edge px-5 py-4">
          <h2
            id="shortcuts-dialog-title"
            className="text-[14px] font-medium text-ink"
          >
            Keyboard shortcuts
          </h2>
          <p className="mt-1 text-[11px] text-faint">
            Shortcuts are ignored while a text field has focus.
          </p>
        </div>

        <dl className="divide-y divide-edge px-5 py-2">
          {SHORTCUTS.map((entry) => (
            <div
              key={entry.action}
              className="flex items-center justify-between gap-4 py-2"
            >
              <dt className="text-[12px] text-ink">{entry.action}</dt>
              <dd className="flex shrink-0 items-center gap-1">
                {entry.keys.map((key) => (
                  <kbd
                    key={key}
                    className="rounded border border-edge bg-canvas px-1.5 py-0.5 font-mono text-[10px] text-muted"
                  >
                    {key}
                  </kbd>
                ))}
              </dd>
            </div>
          ))}
        </dl>

        <div className="flex justify-end border-t border-edge px-5 py-3">
          <Button size="sm" variant="primary" onClick={() => setOpen(false)}>
            Done
          </Button>
        </div>
      </div>
    </div>
  );
}
