import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "@/App";
import { Filmstrip } from "@/components/Filmstrip";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";
import {
  MEDIA_ID,
  makeFrameIndex,
  makeMedia,
  makeProject,
  resetWorkspace,
} from "@/test/fixtures";

describe("failure recovery", () => {
  beforeEach(() => {
    resetWorkspace();
    vi.mocked(ipc.indexMedia).mockReset();
    vi.mocked(ipc.saveProject).mockReset();
  });

  it("keeps a retry action after a failed index and forces a fresh decode", async () => {
    vi.mocked(ipc.indexMedia)
      .mockRejectedValueOnce({
        code: "index_failed",
        message: "ffmpeg decoded no frames",
      })
      .mockResolvedValueOnce({
        project: makeProject({ media: makeMedia() }),
        index: makeFrameIndex(),
      });

    useWorkspaceStore.setState({
      project: makeProject({
        media: makeMedia({ indexingStatus: "failed", indexedFrameCount: null }),
      }),
      frameIndex: null,
      indexProgress: {
        status: "failed",
        framesTotal: 0,
        framesDone: 0,
        message: "ffmpeg decoded no frames",
      },
    });

    render(<Filmstrip />);

    expect(screen.getByText("Indexing failed")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Retry indexing" }));

    await waitFor(() =>
      expect(ipc.indexMedia).toHaveBeenNthCalledWith(1, MEDIA_ID, true),
    );
    await waitFor(() =>
      expect(screen.getByText("ffmpeg decoded no frames")).toBeInTheDocument(),
    );

    fireEvent.click(screen.getByRole("button", { name: "Retry indexing" }));

    await waitFor(() =>
      expect(ipc.indexMedia).toHaveBeenNthCalledWith(2, MEDIA_ID, true),
    );
    await waitFor(() =>
      expect(screen.getByText("Indexed: 60 frames")).toBeInTheDocument(),
    );
    expect(useWorkspaceStore.getState().project?.media?.indexingStatus).toBe(
      "fully_indexed",
    );
  });

  it("labels a partial index and offers re-indexing", () => {
    useWorkspaceStore.setState({
      project: makeProject({
        media: makeMedia({
          indexingStatus: "partially_indexed",
          indexedFrameCount: 24,
        }),
      }),
      frameIndex: {
        ...makeFrameIndex(24),
        indexingStatus: "partially_indexed",
      },
    });

    render(<Filmstrip />);

    expect(
      screen.getByText("Partially indexed: 24 frames"),
    ).toBeInTheDocument();
    expect(screen.getByText("Partial index")).toBeInTheDocument();
    expect(
      screen.getByText(
        "Only 24 of 60 declared frames were decoded; missing frames are not shown.",
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Re-index" }),
    ).toBeInTheDocument();
  });

  it("preserves edits and retries after a failed save", async () => {
    const draft = makeProject({ name: "Unsaved edit" });
    const saved = {
      ...draft,
      name: "Saved edit",
      updatedAt: "2026-12-03T01:00:00Z",
    };

    vi.mocked(ipc.saveProject)
      .mockRejectedValueOnce({
        code: "database_error",
        message: "disk is full",
      })
      .mockResolvedValueOnce(saved);

    useWorkspaceStore.setState({
      project: draft,
      frameIndex: makeFrameIndex(),
      projectPath: "/fixtures/project.wichframe",
    });

    render(<App />);

    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("disk is full");
    expect(useWorkspaceStore.getState().project?.name).toBe("Unsaved edit");
    expect(useWorkspaceStore.getState().saveState).toBe("failed");

    fireEvent.click(screen.getByRole("button", { name: "Retry save" }));

    await waitFor(() => expect(ipc.saveProject).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect(useWorkspaceStore.getState().saveState).toBe("saved"),
    );
    expect(useWorkspaceStore.getState().project?.name).toBe("Saved edit");
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
