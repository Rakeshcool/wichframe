import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/Button";
import { useDialogFocus } from "@/lib/dialogFocus";
import * as ipc from "@/lib/ipc";
import {
  previewQualityOption,
  previewQualityOptions,
} from "@/lib/previewQuality";
import { useWorkspaceStore } from "@/store/workspace";
import type { IpcError } from "@/lib/ipc";
import type { AppSettings } from "@/types/project";

type DirectoryKind = "project" | "cache";

interface DirectorySettingProps {
  title: string;
  description: string;
  path: string | null;
  defaultPath: string | null;
  available: boolean;
  usingDefault: boolean;
  loading: boolean;
  disabled: boolean;
  chooseLabel: string;
  defaultLabel: string;
  onChoose: () => void;
  onUseDefault: () => void;
}

function DirectorySetting({
  title,
  description,
  path,
  defaultPath,
  available,
  usingDefault,
  loading,
  disabled,
  chooseLabel,
  defaultLabel,
  onChoose,
  onUseDefault,
}: DirectorySettingProps) {
  return (
    <section>
      <div className="flex items-start justify-between gap-3">
        <div>
          <h3 className="text-[11px] font-medium text-muted">{title}</h3>
          <p className="mt-0.5 text-[10px] text-faint">{description}</p>
        </div>
        {path ? (
          <span
            className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] ${
              available
                ? "border-edge bg-raised text-muted"
                : "border-[#4a2226] bg-[#2a1518] text-[#f87171]"
            }`}
          >
            {available ? (usingDefault ? "Default" : "Custom") : "Missing"}
          </span>
        ) : null}
      </div>

      <p className="mt-2 break-all rounded-md border border-edge bg-canvas px-3 py-2 font-mono text-[11px] leading-relaxed text-ink">
        {loading ? "Loading..." : (path ?? "Unavailable")}
      </p>

      {!loading && !available ? (
        <p
          role="status"
          className="mt-2 rounded-md border border-[#4a3a1a] bg-[#2a2010] px-3 py-2 text-[11px] leading-relaxed text-[#fbbf24]"
        >
          This folder is unavailable. Choose another folder or use the
          default.
        </p>
      ) : null}

      <Button
        size="sm"
        className="mt-2"
        onClick={onChoose}
        disabled={disabled || !path}
      >
        {chooseLabel}
      </Button>

      <div className="mt-3 flex items-start justify-between gap-3 rounded-lg border border-edge bg-raised/60 px-3 py-3">
        <div className="min-w-0">
          <h3 className="text-[11px] font-medium text-muted">
            Default location
          </h3>
          <p className="mt-1 break-all font-mono text-[10px] leading-relaxed text-faint">
            {defaultPath ?? "Unavailable"}
          </p>
        </div>
        <Button
          size="sm"
          variant="ghost"
          className="shrink-0"
          aria-label={defaultLabel}
          onClick={onUseDefault}
          disabled={disabled || !path || usingDefault}
        >
          Use default
        </Button>
      </div>
    </section>
  );
}

export function SettingsDialog() {
  const open = useWorkspaceStore((state) => state.settingsDialogOpen);
  const setOpen = useWorkspaceStore((state) => state.setSettingsDialogOpen);
  const previewQuality = useWorkspaceStore((state) => state.previewQuality);
  const previewQualities = useWorkspaceStore(
    (state) => state.previewQualities,
  );
  const setPreviewQuality = useWorkspaceStore(
    (state) => state.setPreviewQuality,
  );
  const purgeCache = useWorkspaceStore((state) => state.purgeCache);
  const indexing = useWorkspaceStore(
    (state) => state.indexProgress?.status === "indexing",
  );
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [loading, setLoading] = useState(false);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<IpcError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [confirmingPurge, setConfirmingPurge] = useState(false);
  const panelRef = useRef<HTMLDivElement>(null);

  useDialogFocus(open, panelRef, () => setOpen(false));

  useEffect(() => {
    if (!open) {
      return;
    }

    let cancelled = false;
    setLoading(true);
    setError(null);
    setStatus(null);
    setConfirmingPurge(false);

    ipc
      .getSettings()
      .then((value) => {
        if (!cancelled) {
          setSettings(value);
        }
      })
      .catch((cause) => {
        if (!cancelled) {
          setError(ipc.toIpcError(cause));
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [open]);

  if (!open) {
    return null;
  }

  const chooseFolder = async (kind: DirectoryKind) => {
    setWorking(true);
    setError(null);
    setStatus(null);

    try {
      const current =
        kind === "project" ? settings?.projectDir : settings?.cacheDir;
      const directory = await ipc.pickDirectory(
        kind === "project" ? "Choose project folder" : "Choose cache folder",
        current,
      );

      if (!directory) {
        return;
      }

      const next =
        kind === "project"
          ? await ipc.setProjectDir(directory)
          : await ipc.setCacheDir(directory);

      setSettings(next);
      setStatus(
        kind === "project"
          ? "Project location updated. New projects use this folder; existing projects stay where they are."
          : "Cache location updated. New frame indexes use this folder; existing cached frames stay in the previous folder.",
      );
    } catch (cause) {
      setError(ipc.toIpcError(cause));
    } finally {
      setWorking(false);
    }
  };

  const restoreDefault = async (kind: DirectoryKind) => {
    setWorking(true);
    setError(null);
    setStatus(null);

    try {
      const next =
        kind === "project"
          ? await ipc.setProjectDir(null)
          : await ipc.setCacheDir(null);

      setSettings(next);
      setStatus(
        kind === "project"
          ? "Default project location restored. New projects use the default folder."
          : "Default cache location restored. New frame indexes use the default folder.",
      );
    } catch (cause) {
      setError(ipc.toIpcError(cause));
    } finally {
      setWorking(false);
    }
  };

  const purge = async () => {
    setWorking(true);
    setError(null);
    setStatus(null);

    const purged = await purgeCache();

    setWorking(false);
    setConfirmingPurge(false);

    if (purged) {
      setStatus(
        "Cache purged. Cached frame thumbnails and indexes were removed for every preview quality.",
      );
    }
  };

  const disabled = loading || working;
  const usingDefaultProject =
    settings !== null && settings.projectDir === settings.defaultProjectDir;
  const usingDefaultCache =
    settings !== null && settings.cacheDir === settings.defaultCacheDir;
  const previewOptions = previewQualityOptions(previewQualities);
  const previewOption = previewQualityOption(previewQuality, previewQualities);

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
        aria-labelledby="settings-dialog-title"
        className="max-h-[calc(100vh-48px)] w-full max-w-[560px] overflow-y-auto rounded-xl border border-edge bg-surface shadow-2xl"
      >
        <div className="border-b border-edge px-5 py-4">
          <h2
            id="settings-dialog-title"
            className="text-[14px] font-medium text-ink"
          >
            Settings
          </h2>
          <p className="mt-1 text-[11px] text-faint">
            Project and cache folders are stored locally. Source videos are not
            moved.
          </p>
        </div>

        <div className="space-y-5 px-5 py-4">
          <DirectorySetting
            title="Project location"
            description="New projects are created here."
            path={settings?.projectDir ?? null}
            defaultPath={settings?.defaultProjectDir ?? null}
            available={settings?.projectDirAvailable ?? true}
            usingDefault={usingDefaultProject}
            loading={loading}
            disabled={disabled}
            chooseLabel="Choose project folder..."
            defaultLabel="Use default project folder"
            onChoose={() => void chooseFolder("project")}
            onUseDefault={() => void restoreDefault("project")}
          />

          <div className="h-px bg-edge" />

          <DirectorySetting
            title="Cache location"
            description="Frame indexes and thumbnails are cached here."
            path={settings?.cacheDir ?? null}
            defaultPath={settings?.defaultCacheDir ?? null}
            available={settings?.cacheDirAvailable ?? true}
            usingDefault={usingDefaultCache}
            loading={loading}
            disabled={disabled}
            chooseLabel="Choose cache folder..."
            defaultLabel="Use default cache folder"
            onChoose={() => void chooseFolder("cache")}
            onUseDefault={() => void restoreDefault("cache")}
          />

          <div className="h-px bg-edge" />

          <section>
            <div className="flex items-start justify-between gap-3">
              <div>
                <h3 className="text-[11px] font-medium text-muted">
                  Preview quality
                </h3>
                <p className="mt-0.5 text-[10px] text-faint">
                  Filmstrip thumbnails are generated at this height. Lower
                  quality uses less disk and keeps previews lighter.
                </p>
              </div>
              <span className="shrink-0 rounded border border-edge bg-raised px-1.5 py-0.5 font-mono text-[10px] text-muted">
                {previewOption.height === null
                  ? previewOption.label
                  : `${previewOption.height} px`}
              </span>
            </div>

            <div className="mt-2 grid grid-cols-4 gap-1.5">
              {previewOptions.map((option) => (
                <button
                  key={option.value}
                  type="button"
                  aria-pressed={option.value === previewQuality}
                  onClick={() => void setPreviewQuality(option.value)}
                  disabled={working || indexing}
                  className={`rounded-md border px-2 py-1.5 text-left transition-colors disabled:opacity-40 ${
                    option.value === previewQuality
                      ? "border-[#5b8cff] bg-[#16203a] text-ink"
                      : "border-edge bg-canvas text-muted hover:border-edge-strong hover:text-ink"
                  }`}
                >
                  <span className="block text-[11px]">{option.label}</span>
                  {option.height === null ? null : (
                    <span className="block font-mono text-[10px] text-faint">
                      {option.height} px
                    </span>
                  )}
                </button>
              ))}
            </div>

            <p className="mt-2 text-[10px] text-faint">
              Every quality keeps its own thumbnails, so switching back to one
              that was already indexed is instant. A new quality re-indexes the
              open video in the background.
            </p>
          </section>

          <div className="h-px bg-edge" />

          <section>
            <h3 className="text-[11px] font-medium text-muted">
              Cached frames
            </h3>
            <p className="mt-0.5 text-[10px] text-faint">
              Removes only Wichframe's stored thumbnails and frame indexes for
              every project and every preview quality. Other files in the cache
              folder are left alone, source videos are not touched, and the open
              video re-indexes at the current quality.
            </p>

            {confirmingPurge ? (
              <div className="mt-2 flex items-center gap-2">
                <Button
                  size="sm"
                  variant="primary"
                  onClick={() => void purge()}
                  disabled={disabled || indexing}
                >
                  Confirm purge
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => setConfirmingPurge(false)}
                  disabled={disabled}
                >
                  Cancel
                </Button>
              </div>
            ) : (
              <Button
                size="sm"
                className="mt-2"
                onClick={() => setConfirmingPurge(true)}
                disabled={disabled || indexing}
              >
                Purge cache
              </Button>
            )}
          </section>

          {error ? (
            <p
              role="alert"
              className="rounded-md border border-[#4a2226] bg-[#2a1518] px-3 py-2 text-[11px] leading-relaxed text-[#fecaca]"
            >
              {error.message}
            </p>
          ) : null}

          {status ? (
            <p
              role="status"
              className="rounded-md border border-[#1e3f2f] bg-[#12241b] px-3 py-2 text-[11px] leading-relaxed text-[#a7f3c9]"
            >
              {status}
            </p>
          ) : null}
        </div>

        <div className="flex justify-end border-t border-edge px-5 py-3">
          <Button size="sm" variant="primary" onClick={() => setOpen(false)}>
            Done
          </Button>
        </div>
      </div>
    </div>
  );
}
