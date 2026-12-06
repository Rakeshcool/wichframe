import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { FeedbackPanel } from "@/components/FeedbackPanel";
import { VideoPreview } from "@/components/VideoPreview";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";
import type { Project } from "@/types/project";
import {
  FRAME_COUNT,
  makeAnnotation,
  makeFrameIndex,
  makeMedia,
  makeProject,
  resetWorkspace,
} from "@/test/fixtures";

const index = makeFrameIndex();

function mountVideo() {
  let mediaTime = 0;
  useWorkspaceStore.setState({
    project: makeProject({
      media: makeMedia({ indexedFrameCount: FRAME_COUNT }),
      annotations: [],
    }),
    frameIndex: index,
    playheadFrame: null,
  });
  const result = render(<VideoPreview />);
  const video = result.container.querySelector("video");

  if (!video) {
    throw new Error("video element missing");
  }

  Object.defineProperty(video, "currentTime", {
    configurable: true,
    get: () => mediaTime,
    set: (value: number) => {
      mediaTime = value;
    },
  });

  return {
    ...result,
    video,
    setTime: (value: number) => {
      mediaTime = value;
    },
  };
}

function mockAnimationFrames() {
  const callbacks: FrameRequestCallback[] = [];

  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    callbacks.push(callback);
    return callbacks.length;
  });
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {});

  return callbacks;
}

describe("review loop", () => {
  beforeEach(() => {
    resetWorkspace();
    vi.spyOn(HTMLMediaElement.prototype, "play").mockImplementation(function (
      this: HTMLMediaElement,
    ) {
      this.dispatchEvent(new Event("play"));
      return Promise.resolve();
    });
    vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(function (
      this: HTMLMediaElement,
    ) {
      this.dispatchEvent(new Event("pause"));
    });
  });

  it("restarts playback at the start of the looped selection", async () => {
    const callbacks = mockAnimationFrames();
    useWorkspaceStore.setState({
      selection: { start: 10, end: 12 },
      loopSelection: true,
    });
    const { video, setTime } = mountVideo();

    fireEvent.click(screen.getByLabelText("Play"));

    setTime(index.seconds[12] + 0.001);

    const callback = callbacks.shift();
    expect(callback).toBeTypeOf("function");

    await act(async () => {
      callback?.(0);
    });

    expect(video.currentTime).toBe(index.seconds[10]);
    expect(useWorkspaceStore.getState().playheadFrame).toBe(10);
  });

  it("runs the selection only while loop is enabled", async () => {
    const callbacks = mockAnimationFrames();
    useWorkspaceStore.setState({ selection: { start: 10, end: 12 } });
    const { video, setTime } = mountVideo();

    fireEvent.click(screen.getByLabelText("Play"));

    setTime(index.seconds[12] + 0.001);

    const callback = callbacks.shift();
    await act(async () => {
      callback?.(0);
    });

    expect(video.currentTime).toBe(index.seconds[12] + 0.001);
  });

  it("steps with J, pauses with K and plays with L", async () => {
    const { video, setTime } = mountVideo();

    setTime(index.seconds[20]);
    fireEvent.timeUpdate(video);

    fireEvent.keyDown(window, { key: "j" });
    expect(video.currentTime).toBe(index.seconds[19]);

    fireEvent.keyDown(window, { key: "j", shiftKey: true });
    expect(video.currentTime).toBe(index.seconds[9]);

    fireEvent.keyDown(window, { key: "l" });
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalled();
    expect(screen.getByLabelText("Pause")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "k" });
    expect(HTMLMediaElement.prototype.pause).toHaveBeenCalled();
  });

  it("copies the current frame and timecode", async () => {
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    const { video, setTime } = mountVideo();

    setTime(index.seconds[10] + 0.002);
    fireEvent.timeUpdate(video);
    fireEvent.click(screen.getByLabelText("Copy frame and timecode"));

    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith("frame 10 · 00:00:00:10");
    });
    await waitFor(() => {
      expect(useWorkspaceStore.getState().notice).toBe(
        "Copied frame 10 · 00:00:00:10",
      );
    });
  });

  it("restores a deleted entry through undo", async () => {
    const original = makeAnnotation({
      id: "annotation-deleted",
      comment: "restore me",
      priority: "high",
      screenshotPath: "/fixtures/shot.png",
    });
    let project: Project = makeProject({ annotations: [original] });

    useWorkspaceStore.setState({ project });
    vi.mocked(ipc.deleteAnnotation).mockImplementation(async () => {
      project = { ...project, annotations: [] };
      return project;
    });
    vi.mocked(ipc.saveAnnotation).mockImplementation(async (input) => {
      const annotation = makeAnnotation({
        id: "annotation-restored",
        comment: input.comment,
        status: input.status,
        priority: input.priority,
      });
      project = { ...project, annotations: [annotation] };
      return { project, annotation };
    });

    await useWorkspaceStore.getState().deleteAnnotation(original.id);

    expect(useWorkspaceStore.getState().lastDeletedAnnotation?.id).toBe(
      original.id,
    );
    expect(useWorkspaceStore.getState().notice).toBe(
      "Deleted feedback on frame 10.",
    );

    await useWorkspaceStore.getState().undoDelete();

    expect(ipc.saveAnnotation).toHaveBeenCalledWith(
      expect.objectContaining({
        id: null,
        comment: "restore me",
        priority: "high",
        screenshotPath: null,
      }),
    );
    expect(useWorkspaceStore.getState().lastDeletedAnnotation).toBeNull();
    expect(useWorkspaceStore.getState().notice).toBe(
      "Feedback restored without its screenshot.",
    );
    expect(useWorkspaceStore.getState().project?.annotations).toHaveLength(1);
  });

  it("saves the priority chosen in the editor", async () => {
    const user = userEvent.setup();
    useWorkspaceStore.setState({
      project: makeProject(),
      frameIndex: index,
      selection: { start: 10, end: 11 },
      playheadFrame: 10,
    });
    vi.mocked(ipc.saveAnnotation).mockImplementation(async (input) => {
      const annotation = makeAnnotation({
        id: "annotation-priority",
        comment: input.comment,
        priority: input.priority,
        screenshotPath: input.screenshotPath,
      });
      return { project: makeProject({ annotations: [annotation] }), annotation };
    });

    render(<FeedbackPanel />);

    await user.type(await screen.findByLabelText("Comment"), "hero shot");
    await user.selectOptions(screen.getByLabelText("Priority"), "high");
    const capture = screen.getByLabelText(/Attach a screenshot/);

    if ((capture as HTMLInputElement).checked) {
      await user.click(capture);
    }

    await user.click(screen.getByRole("button", { name: "Add feedback" }));

    await waitFor(() => {
      expect(ipc.saveAnnotation).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(ipc.saveAnnotation).mock.calls[0][0]).toMatchObject({
      comment: "hero shot",
      priority: "high",
    });
  });
});
