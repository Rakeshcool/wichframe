import { beforeEach, describe, expect, it, vi } from "vitest";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";
import {
  makeFrameIndex,
  makeMedia,
  makeProject,
  resetWorkspace,
} from "@/test/fixtures";
import { settingsFixture } from "@/test/ipcMock";
import type { IndexMediaResult } from "@/types/project";

describe("preview quality switching", () => {
  beforeEach(() => {
    resetWorkspace();
    vi.mocked(ipc.indexMedia).mockReset();
    vi.mocked(ipc.frameIndex).mockReset();
    vi.mocked(ipc.setPreviewQuality).mockReset();
    vi.mocked(ipc.frameIndex).mockResolvedValue(null);
    vi.mocked(ipc.setPreviewQuality).mockImplementation(async (quality) =>
      settingsFixture(undefined, undefined, { previewQuality: quality }),
    );
  });

  it("drops an index run that finishes after the quality changed", async () => {
    const media = makeMedia();

    useWorkspaceStore.setState({
      project: makeProject({ media }),
      frameIndex: null,
      previewQuality: "full",
    });

    const pending: ((value: IndexMediaResult) => void)[] = [];

    vi.mocked(ipc.indexMedia).mockImplementation(
      () =>
        new Promise<IndexMediaResult>((resolve) => {
          pending.push(resolve);
        }),
    );

    const stale = useWorkspaceStore.getState().startIndexing(true);

    await useWorkspaceStore.getState().setPreviewQuality("half");

    pending[0]({ project: makeProject({ media }), index: makeFrameIndex() });
    await stale;

    const state = useWorkspaceStore.getState();

    expect(state.previewQuality).toBe("half");
    expect(state.frameIndex).toBeNull();
  });

  it("lets the last of two rapid switches win", async () => {
    const media = makeMedia();
    let persisted: string | null = null;

    vi.mocked(ipc.setPreviewQuality).mockImplementation(async (quality) => {
      await new Promise((resolve) =>
        setTimeout(resolve, quality === "half" ? 20 : 2),
      );
      persisted = quality;

      return settingsFixture(undefined, undefined, { previewQuality: quality });
    });

    useWorkspaceStore.setState({
      project: makeProject({ media }),
      frameIndex: makeFrameIndex(),
      previewQuality: "full",
    });
    vi.mocked(ipc.frameIndex).mockResolvedValue(makeFrameIndex());

    const first = useWorkspaceStore.getState().setPreviewQuality("half");
    const second = useWorkspaceStore.getState().setPreviewQuality("third");

    await Promise.all([first, second]);

    expect(
      vi.mocked(ipc.setPreviewQuality).mock.calls.map(([quality]) => quality),
    ).toEqual(["half", "third"]);
    expect(persisted).toBe("third");
    expect(useWorkspaceStore.getState().previewQuality).toBe("third");
    expect(ipc.frameIndex).toHaveBeenCalledTimes(1);
  });

  it("loads a cached level without starting another index", async () => {
    const media = makeMedia();
    const cached = makeFrameIndex(30);

    useWorkspaceStore.setState({
      project: makeProject({ media }),
      frameIndex: makeFrameIndex(),
      previewQuality: "full",
    });
    vi.mocked(ipc.frameIndex).mockResolvedValue(cached);

    await useWorkspaceStore.getState().setPreviewQuality("half");

    expect(useWorkspaceStore.getState().frameIndex).toBe(cached);
    expect(ipc.indexMedia).not.toHaveBeenCalled();
  });
});
