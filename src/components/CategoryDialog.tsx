import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/Button";
import { useDialogFocus } from "@/lib/dialogFocus";
import { useWorkspaceStore } from "@/store/workspace";
import type { Category } from "@/types/project";

const DEFAULT_NEW_COLOR = "#64748b";
const NO_CATEGORIES: Category[] = [];

function CategoryRow({
  category,
  busy,
}: {
  category: Category;
  busy: boolean;
}) {
  const saveCategory = useWorkspaceStore((state) => state.saveCategory);
  const [name, setName] = useState(category.name);
  const [color, setColor] = useState(category.color);

  useEffect(() => {
    setName(category.name);
    setColor(category.color);
  }, [category.name, category.color]);

  const dirty =
    name.trim() !== category.name ||
    color.toLowerCase() !== category.color.toLowerCase();

  return (
    <form
      className="flex items-center gap-2"
      onSubmit={(event) => {
        event.preventDefault();

        if (dirty && name.trim().length > 0) {
          void saveCategory({ id: category.id, name, color });
        }
      }}
    >
      <input
        type="color"
        aria-label={`Color for ${category.name}`}
        value={color}
        onChange={(event) => setColor(event.target.value)}
        className="h-7 w-9 cursor-pointer rounded border border-edge bg-canvas p-0.5"
      />
      <input
        aria-label={`Name for ${category.name}`}
        value={name}
        onChange={(event) => setName(event.target.value)}
        maxLength={60}
        className="h-8 min-w-0 flex-1 rounded-md border border-edge bg-canvas px-2.5 text-[12px] text-ink"
      />
      <Button
        size="sm"
        type="submit"
        disabled={!dirty || busy || name.trim().length === 0}
      >
        Save
      </Button>
    </form>
  );
}

function NewCategory({ busy }: { busy: boolean }) {
  const saveCategory = useWorkspaceStore((state) => state.saveCategory);
  const [name, setName] = useState("");
  const [color, setColor] = useState(DEFAULT_NEW_COLOR);

  return (
    <form
      className="flex items-center gap-2"
      onSubmit={(event) => {
        event.preventDefault();

        if (name.trim().length === 0) {
          return;
        }

        void saveCategory({ id: null, name, color });
        setName("");
        setColor(DEFAULT_NEW_COLOR);
      }}
    >
      <input
        type="color"
        aria-label="Color for new category"
        value={color}
        onChange={(event) => setColor(event.target.value)}
        className="h-7 w-9 cursor-pointer rounded border border-edge bg-canvas p-0.5"
      />
      <input
        aria-label="New category name"
        value={name}
        onChange={(event) => setName(event.target.value)}
        placeholder="New category"
        maxLength={60}
        className="h-8 min-w-0 flex-1 rounded-md border border-edge bg-canvas px-2.5 text-[12px] text-ink placeholder:text-faint"
      />
      <Button
        size="sm"
        variant="primary"
        type="submit"
        disabled={busy || name.trim().length === 0}
      >
        Add
      </Button>
    </form>
  );
}

export function CategoryDialog() {
  const open = useWorkspaceStore((state) => state.categoryDialogOpen);
  const setOpen = useWorkspaceStore((state) => state.setCategoryDialogOpen);
  const categories = useWorkspaceStore(
    (state) => state.project?.categories,
  );
  const busy = useWorkspaceStore((state) => state.busy);
  const list = categories ?? NO_CATEGORIES;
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
        aria-labelledby="category-dialog-title"
        className="w-full max-w-[520px] rounded-xl border border-edge bg-surface shadow-2xl"
      >
        <div className="border-b border-edge px-5 py-4">
          <h2
            id="category-dialog-title"
            className="text-[14px] font-medium text-ink"
          >
            Categories
          </h2>
          <p className="mt-1 text-[11px] text-faint">
            Category names and colors are stored with the project and labels are
            always shown next to the color.
          </p>
        </div>

        <div className="space-y-2 px-5 py-4">
          {list.map((category) => (
            <CategoryRow
              key={category.id}
              category={category}
              busy={busy}
            />
          ))}

          <div className="mt-3 border-t border-edge pt-3">
            <NewCategory busy={busy} />
          </div>
        </div>

        <div className="flex justify-end border-t border-edge px-5 py-3">
          <Button size="sm" onClick={() => setOpen(false)}>
            Done
          </Button>
        </div>
      </div>
    </div>
  );
}
