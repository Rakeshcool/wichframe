import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/Button";
import { useDialogFocus } from "@/lib/dialogFocus";
import { useWorkspaceStore } from "@/store/workspace";

export function ProjectDialog() {
  const dialogOpen = useWorkspaceStore((state) => state.dialogOpen);
  const recentProjects = useWorkspaceStore((state) => state.recentProjects);
  const busy = useWorkspaceStore((state) => state.busy);
  const createProject = useWorkspaceStore((state) => state.createProject);
  const openProject = useWorkspaceStore((state) => state.openProject);
  const openProjectFromDialog = useWorkspaceStore(
    (state) => state.openProjectFromDialog,
  );
  const setDialogOpen = useWorkspaceStore((state) => state.setDialogOpen);

  const [name, setName] = useState("");
  const panelRef = useRef<HTMLDivElement>(null);

  useDialogFocus(dialogOpen, panelRef, () => setDialogOpen(false));

  useEffect(() => {
    if (dialogOpen) {
      setName("");
    }
  }, [dialogOpen]);

  if (!dialogOpen) {
    return null;
  }

  const canCreate = name.trim().length > 0 && !busy;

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
        aria-labelledby="project-dialog-title"
        className="w-full max-w-[460px] rounded-xl border border-edge bg-surface shadow-2xl"
      >
        <div className="border-b border-edge px-5 py-4">
          <h2
            id="project-dialog-title"
            className="text-[14px] font-medium text-ink"
          >
            New review project
          </h2>
          <p className="mt-1 text-[11px] text-faint">
            Projects are stored locally. Source video stays where it is on disk.
          </p>
        </div>

        <form
          className="space-y-4 px-5 py-4"
          onSubmit={(event) => {
            event.preventDefault();

            if (canCreate) {
              void createProject(name.trim());
            }
          }}
        >
          <div className="space-y-1.5">
            <label
              htmlFor="project-name"
              className="block text-[11px] font-medium text-muted"
            >
              Project name
            </label>
            <input
              id="project-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="Spring campaign cut 3"
              autoComplete="off"
              className="h-9 w-full rounded-md border border-edge bg-canvas px-3 text-[13px] text-ink placeholder:text-faint"
            />
          </div>

          <div className="flex items-center justify-between">
            <Button
              size="sm"
              variant="ghost"
              onClick={() => void openProjectFromDialog()}
              disabled={busy}
            >
              Open existing file
            </Button>
            <div className="flex gap-2">
              <Button size="sm" onClick={() => setDialogOpen(false)}>
                Cancel
              </Button>
              <Button
                size="sm"
                variant="primary"
                type="submit"
                disabled={!canCreate}
              >
                Create project
              </Button>
            </div>
          </div>
        </form>

        {recentProjects.length > 0 ? (
          <div className="border-t border-edge px-5 py-3">
            <h3 className="text-[11px] font-semibold tracking-[0.14em] text-faint uppercase">
              Recent
            </h3>
            <ul className="mt-2 space-y-1">
              {recentProjects.slice(0, 5).map((item) => (
                <li key={item.id}>
                  <button
                    type="button"
                    onClick={() => void openProject(item.path)}
                    className="flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left hover:bg-raised"
                  >
                    <span className="truncate text-[12px] text-ink">
                      {item.name}
                    </span>
                    <span className="ml-3 shrink-0 font-mono text-[10px] text-faint">
                      {new Date(item.updatedAt).toLocaleDateString()}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ) : null}
      </div>
    </div>
  );
}
