import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { FeedbackPanel } from "@/components/FeedbackPanel";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";
import type { Project } from "@/types/project";
import {
  makeAnnotation,
  makeFrameIndex,
  makeProject,
  resetWorkspace,
} from "@/test/fixtures";

let project: Project;

function openProject() {
  project = makeProject();
  useWorkspaceStore.setState({
    project,
    frameIndex: makeFrameIndex(),
    selection: { start: 10, end: 11 },
    playheadFrame: 10,
  });
}

function annotationRowOrNull(text: string) {
  const match = screen
    .queryAllByText(text)
    .find((element) => element.closest("button") !== null);
  return match?.closest("button") ?? null;
}

function annotationRow(text: string) {
  const row = annotationRowOrNull(text);
  if (!row) {
    throw new Error("annotation row missing");
  }
  return row;
}

async function detachScreenshot(
  user: ReturnType<typeof userEvent.setup>,
) {
  const capture = screen.getByLabelText(/Attach a screenshot/);
  if ((capture as HTMLInputElement).checked) {
    await user.click(capture);
  }
}

describe("FeedbackPanel annotation flow", () => {
  beforeEach(() => {
    resetWorkspace();
    vi.mocked(ipc.saveAnnotation).mockImplementation(async (input) => {
      const annotation = makeAnnotation({
        id: "annotation-1",
        kind: input.kind,
        startFrameIndex: input.startFrameIndex,
        endFrameIndex: input.endFrameIndex,
        categoryId: input.categoryId,
        comment: input.comment,
        status: input.status,
        screenshotPath: input.screenshotPath,
        screenshotFrameIndex: input.screenshotFrameIndex,
      });
      project = {
        ...project,
        annotations: [
          ...project.annotations.filter((entry) => entry.id !== annotation.id),
          annotation,
        ],
      };
      return { project, annotation };
    });
    vi.mocked(ipc.deleteAnnotation).mockImplementation(async (annotationId) => {
      project = {
        ...project,
        annotations: project.annotations.filter(
          (entry) => entry.id !== annotationId,
        ),
      };
      return project;
    });
    openProject();
  });

  it("creates, edits, filters and deletes a point annotation", async () => {
    const user = userEvent.setup();
    render(<FeedbackPanel />);

    const comment = await screen.findByLabelText("Comment");
    await user.type(comment, "live create");
    await user.selectOptions(screen.getByLabelText("Status"), "in_progress");
    await detachScreenshot(user);
    await user.click(screen.getByRole("button", { name: "Add feedback" }));

    await waitFor(() => {
      expect(ipc.saveAnnotation).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(ipc.saveAnnotation).mock.calls[0][0]).toMatchObject({
      kind: "point",
      startFrameIndex: 10,
      endFrameIndex: 10,
      status: "in_progress",
      comment: "live create",
      screenshotPath: null,
    });
    await waitFor(() => {
      expect(annotationRowOrNull("live create")).not.toBeNull();
    });
    expect(within(annotationRow("live create")).getByText("In progress"))
      .toBeInTheDocument();

    await user.click(annotationRow("live create"));
    const editComment = await screen.findByLabelText("Comment");
    await user.clear(editComment);
    await user.type(editComment, "live edit");
    await user.selectOptions(screen.getByLabelText("Status"), "resolved");
    await detachScreenshot(user);
    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => {
      expect(ipc.saveAnnotation).toHaveBeenCalledTimes(2);
    });
    expect(vi.mocked(ipc.saveAnnotation).mock.calls[1][0]).toMatchObject({
      id: "annotation-1",
      status: "resolved",
      comment: "live edit",
    });
    await waitFor(() => {
      expect(annotationRowOrNull("live edit")).not.toBeNull();
    });

    await user.click(screen.getByRole("button", { name: "Resolved" }));
    expect(screen.getByRole("button", { name: "Resolved" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(annotationRowOrNull("live edit")).not.toBeNull();

    await user.click(screen.getByRole("button", { name: "Open" }));
    await waitFor(() => {
      expect(annotationRowOrNull("live edit")).toBeNull();
    });
    expect(
      screen.getByText("No feedback matches this status filter."),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Show all feedback" }));
    expect(annotationRowOrNull("live edit")).not.toBeNull();

    await user.click(annotationRow("live edit"));
    await user.click(await screen.findByRole("button", { name: "Delete" }));
    expect(screen.getByRole("button", { name: "Confirm delete" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Confirm delete" }));

    await waitFor(() => {
      expect(annotationRowOrNull("live edit")).toBeNull();
    });
    expect(ipc.deleteAnnotation).toHaveBeenCalledWith("annotation-1");
    expect(useWorkspaceStore.getState().project?.annotations).toHaveLength(0);
    expect(useWorkspaceStore.getState().selection).toBeNull();
  });
});
