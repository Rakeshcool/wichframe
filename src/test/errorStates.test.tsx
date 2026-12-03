import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "@/App";
import { VideoPreview } from "@/components/VideoPreview";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";
import {
  makeFrameIndex,
  makeProject,
  resetWorkspace,
} from "@/test/fixtures";

async function renderApp() {
  render(<App />);
  await waitFor(() => {
    expect(useWorkspaceStore.getState().appInfo).not.toBeNull();
  });
}

describe("error states", () => {
  beforeEach(() => {
    resetWorkspace();
    vi.mocked(ipc.mediaSourceStatus).mockResolvedValue({
      available: true,
      path: "/fixtures/source.mp4",
      sizeBytes: 1024,
    });
    vi.mocked(ipc.saveCategory).mockResolvedValue(makeProject());
  });

  it("announces an error and dismisses it", async () => {
    await renderApp();

    act(() => {
      useWorkspaceStore.setState({
        error: { code: "save_failed", message: "Project could not be saved" },
      });
    });

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("save_failed");
    expect(alert).toHaveTextContent("Project could not be saved");

    fireEvent.click(screen.getByLabelText("Dismiss error"));

    await waitFor(() => {
      expect(screen.queryByRole("alert")).toBeNull();
    });
  });

  it("offers relink when the source video is unavailable", async () => {
    vi.mocked(ipc.mediaSourceStatus).mockResolvedValue({
      available: false,
      path: "/fixtures/source.mp4",
      sizeBytes: null,
    });
    useWorkspaceStore.setState({
      project: makeProject(),
      frameIndex: makeFrameIndex(),
    });

    render(<VideoPreview />);

    expect(
      await screen.findByText("Source video is unavailable"),
    ).toBeInTheDocument();
    const relink = screen.getByRole("button", { name: "Relink video" });
    expect(relink).toBeEnabled();
  });

  it("surfaces a backend rejection without changing the project", async () => {
    vi.mocked(ipc.saveCategory).mockRejectedValue({
      code: "invalid_annotation",
      message: "a category needs a name",
    });
    await renderApp();
    act(() => {
      useWorkspaceStore.setState({
        project: makeProject(),
        frameIndex: makeFrameIndex(),
      });
    });
    const categoriesBefore =
      useWorkspaceStore.getState().project?.categories.length ?? 0;

    await act(async () => {
      await useWorkspaceStore
        .getState()
        .saveCategory({ id: null, name: "   ", color: "#5b8cff" });
    });

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("invalid_annotation");
    expect(alert).toHaveTextContent("a category needs a name");

    fireEvent.click(screen.getByLabelText("Dismiss error"));
    await waitFor(() => {
      expect(screen.queryByRole("alert")).toBeNull();
    });
    expect(useWorkspaceStore.getState().project?.categories).toHaveLength(
      categoriesBefore,
    );
  });
});
