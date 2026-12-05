import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { VideoPreview } from "@/components/VideoPreview";
import { frameAtSeconds } from "@/lib/frames";
import { useWorkspaceStore } from "@/store/workspace";
import {
  FRAME_COUNT,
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

describe("VideoPreview playhead", () => {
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

  it("maps the reported media time onto the indexed frame", async () => {
    const { video, setTime } = mountVideo();

    setTime(index.seconds[10] + 0.005);
    fireEvent.timeUpdate(video);

    await waitFor(() => {
      expect(useWorkspaceStore.getState().playheadFrame).toBe(10);
    });
    expect(screen.getByText("frame 10 of 60")).toBeInTheDocument();
  });

  it("tracks the playhead on every animation frame during playback", async () => {
    const callbacks: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
      callbacks.push(callback);
      return callbacks.length;
    });
    vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {});
    const { video, setTime } = mountVideo();

    fireEvent.click(screen.getByLabelText("Play"));

    for (const frame of [8, 15, 23]) {
      setTime(index.seconds[frame] + 0.004);
      const callback = callbacks.shift();
      expect(callback).toBeTypeOf("function");
      await act(async () => {
        callback?.(0);
      });
      await waitFor(() => {
        expect(useWorkspaceStore.getState().playheadFrame).toBe(
          frameAtSeconds(index.seconds, index.seconds[frame] + 0.004),
        );
      });
      expect(useWorkspaceStore.getState().playheadFrame).toBe(frame);
    }

    expect(video.currentTime).toBe(index.seconds[23] + 0.004);
  });

  it("reports clip progress on the timeline indicator", async () => {
    const { video, setTime } = mountVideo();

    expect(screen.getByRole("progressbar")).toHaveAttribute(
      "aria-valuenow",
      "0",
    );

    setTime(0.5);
    fireEvent.timeUpdate(video);

    await waitFor(() => {
      expect(screen.getByRole("progressbar")).toHaveAttribute(
        "aria-valuenow",
        "25",
      );
    });
  });

  it("seeks the clip when the timeline indicator is clicked or dragged", async () => {
    const { video } = mountVideo();
    const indicator = screen.getByRole("progressbar");
    const track = indicator.firstElementChild as HTMLElement;

    track.getBoundingClientRect = () =>
      ({
        left: 100,
        width: 200,
      }) as DOMRect;

    fireEvent.pointerDown(indicator, {
      button: 0,
      clientX: 200,
      pointerId: 1,
    });

    await waitFor(() => {
      expect(useWorkspaceStore.getState().seekRequest?.seconds).toBeCloseTo(1);
    });
    expect(video.currentTime).toBeCloseTo(1);

    fireEvent.pointerMove(indicator, {
      clientX: 250,
      pointerId: 1,
    });

    await waitFor(() => {
      expect(useWorkspaceStore.getState().seekRequest?.seconds).toBeCloseTo(1.5);
    });
    expect(video.currentTime).toBeCloseTo(1.5);
  });
});
