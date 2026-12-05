import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { Filmstrip } from "@/components/Filmstrip";
import { useWorkspaceStore } from "@/store/workspace";
import {
  FRAME_COUNT,
  makeFrameIndex,
  makeMedia,
  makeProject,
  resetWorkspace,
  thumbnailFile,
} from "@/test/fixtures";

const index = makeFrameIndex();

function setupFilmstrip() {
  useWorkspaceStore.setState({
    project: makeProject({
      media: makeMedia({ indexedFrameCount: FRAME_COUNT }),
      annotations: [],
    }),
    frameIndex: index,
    playheadFrame: null,
  });
  const result = render(<Filmstrip />);
  const group = result.getByRole("group", { name: "Filmstrip frames" });
  const scroller = group.parentElement;
  if (!(scroller instanceof HTMLElement)) {
    throw new Error("filmstrip scroller missing");
  }
  return { ...result, scroller };
}

function cells() {
  return screen.getAllByRole("button", { name: /^Frame \d+$/ });
}

function cellFor(index: number) {
  return screen.getByRole("button", { name: `Frame ${index}` });
}

function frameLabelOf(cell: HTMLElement) {
  return Number(cell.getAttribute("aria-label")?.replace("Frame ", ""));
}

describe("Filmstrip frame identity", () => {
  beforeEach(() => {
    resetWorkspace();
  });

  it("keeps one cell per frame, each mapped to its own thumbnail", () => {
    setupFilmstrip();
    const visible = cells();

    expect(visible.length).toBeGreaterThan(0);
    visible.forEach((cell) => {
      const frame = frameLabelOf(cell);
      const image = within(cell).queryByRole("img");
      expect(image).not.toBeNull();
      expect(image?.getAttribute("src")?.endsWith(thumbnailFile(frame))).toBe(
        true,
      );
    });

    const labels = visible.map(frameLabelOf);
    labels.forEach((label, position) => {
      if (position > 0) {
        expect(label).toBe(labels[position - 1] + 1);
      }
    });
  });

  it("changes cell width without changing frame indices, thumbnails or times", () => {
    const { container } = setupFilmstrip();
    const before = cells().map((cell) => ({
      frame: frameLabelOf(cell),
      src: within(cell).getByRole("img").getAttribute("src"),
      width: cell.style.width,
    }));
    const secondsBefore = JSON.stringify(
      useWorkspaceStore.getState().frameIndex?.seconds,
    );
    const slider = container.querySelector<HTMLInputElement>(
      'input[aria-label="Filmstrip zoom"]',
    );

    if (!slider) {
      throw new Error("zoom slider missing");
    }

    fireEvent.change(slider, { target: { value: "112" } });
    const after = cells().map((cell) => ({
      frame: frameLabelOf(cell),
      src: within(cell).getByRole("img").getAttribute("src"),
      width: cell.style.width,
    }));

    expect(parseFloat(after[0].width)).toBeGreaterThan(
      parseFloat(before[0].width),
    );
    expect(after.length).toBeLessThan(before.length);

    const beforeByFrame = new Map(before.map((cell) => [cell.frame, cell]));
    after.forEach((cell) => {
      expect(cell.src?.endsWith(thumbnailFile(cell.frame))).toBe(true);
      const previous = beforeByFrame.get(cell.frame);
      if (previous) {
        expect(cell.src).toBe(previous.src);
      }
    });

    expect(new Set(after.map((cell) => cell.frame)).size).toBe(after.length);
    expect(
      JSON.stringify(useWorkspaceStore.getState().frameIndex?.seconds),
    ).toBe(secondsBefore);
  });

  it("keeps each thumbnail tied to its frame after scrolling", () => {
    const { scroller } = setupFilmstrip();

    scroller.scrollLeft = 112 * 12;
    fireEvent.scroll(scroller);

    const visible = cells();
    const labels = visible.map(frameLabelOf);

    expect(labels[0]).toBeGreaterThan(0);
    expect(labels.length).toBeGreaterThan(3);

    labels.forEach((label, position) => {
      if (position > 0) {
        expect(label).toBe(labels[position - 1] + 1);
      }
      const image = within(cellFor(label)).getByRole("img");
      expect(image.getAttribute("src")?.endsWith(thumbnailFile(label))).toBe(
        true,
      );
    });
  });

  it("replaces only the failing thumbnail with a placeholder", async () => {
    setupFilmstrip();
    const failing = cellFor(3);
    const image = within(failing).getByRole("img");

    fireEvent.error(image);

    await waitFor(() => {
      expect(within(failing).queryByRole("img")).toBeNull();
    });

    [2, 4].forEach((frame) => {
      const neighbour = within(cellFor(frame)).getByRole("img");
      expect(neighbour.getAttribute("src")?.endsWith(thumbnailFile(frame))).toBe(
        true,
      );
    });

    const placeholders = cells().filter(
      (cell) => within(cell).queryByRole("img") === null,
    );
    expect(placeholders).toHaveLength(1);
  });

  it("scrubs the clip while the left button is held and dragged", async () => {
    setupFilmstrip();
    const group = screen.getByRole("group", { name: "Filmstrip frames" });
    const cell = 56;

    group.getBoundingClientRect = () =>
      ({
        left: 0,
        width: cell * FRAME_COUNT,
      }) as DOMRect;

    fireEvent.pointerDown(group, {
      button: 0,
      clientX: cell * 3,
      pointerId: 1,
    });

    await waitFor(() => {
      expect(useWorkspaceStore.getState().seekRequest?.seconds).toBeCloseTo(
        index.seconds[3],
      );
    });

    fireEvent.pointerMove(group, { clientX: cell * 9, pointerId: 1 });

    await waitFor(() => {
      expect(useWorkspaceStore.getState().seekRequest?.seconds).toBeCloseTo(
        index.seconds[9],
      );
    });

    fireEvent.pointerMove(group, { clientX: cell * 20, pointerId: 1 });

    await waitFor(() => {
      expect(useWorkspaceStore.getState().seekRequest?.seconds).toBeCloseTo(
        index.seconds[20],
      );
    });

    fireEvent.pointerUp(group, { clientX: cell * 20, pointerId: 1 });

    expect(useWorkspaceStore.getState().seekRequest?.seconds).toBeCloseTo(
      index.seconds[20],
    );
  });
});
