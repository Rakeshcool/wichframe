import { fireEvent, render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "@/App";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";
import type { Project } from "@/types/project";
import {
  makeAnnotation,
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

describe("keyboard shortcuts", () => {
  beforeEach(() => {
    resetWorkspace();
    vi.mocked(ipc.mediaSourceStatus).mockResolvedValue({
      available: true,
      path: "/fixtures/source.mp4",
      sizeBytes: 1024,
    });
  });

  it("deletes the feedback being edited when Delete is pressed", async () => {
    const original = makeAnnotation({
      id: "annotation-keyboard-delete",
      screenshotPath: "/fixtures/shot.png",
    });
    let project: Project = makeProject({ annotations: [original] });

    useWorkspaceStore.setState({
      project,
      frameIndex: makeFrameIndex(),
      selection: { start: original.startFrameIndex, end: original.startFrameIndex + 1 },
      selectedAnnotationId: original.id,
      editingAnnotationId: original.id,
    });
    vi.mocked(ipc.deleteAnnotation).mockImplementation(async () => {
      project = { ...project, annotations: [] };
      return project;
    });

    await renderApp();
    fireEvent.keyDown(window, { key: "Delete" });

    await waitFor(() => {
      expect(ipc.deleteAnnotation).toHaveBeenCalledWith(original.id);
    });
    expect(useWorkspaceStore.getState().lastDeletedAnnotation?.id).toBe(
      original.id,
    );
    expect(useWorkspaceStore.getState().editingAnnotationId).toBeNull();
  });

  it("leaves a saved entry alone when it is only selected", async () => {
    const saved = makeAnnotation({ id: "annotation-keyboard-saved" });

    useWorkspaceStore.setState({
      project: makeProject({ annotations: [saved] }),
      frameIndex: makeFrameIndex(),
      selection: { start: saved.startFrameIndex, end: saved.startFrameIndex + 1 },
      selectedAnnotationId: saved.id,
      editingAnnotationId: null,
    });

    await renderApp();
    fireEvent.keyDown(window, { key: "Delete" });

    expect(ipc.deleteAnnotation).not.toHaveBeenCalled();
  });

  it("ignores Delete when nothing is open", async () => {
    useWorkspaceStore.setState({
      project: makeProject({ annotations: [makeAnnotation()] }),
      frameIndex: makeFrameIndex(),
    });

    await renderApp();
    fireEvent.keyDown(window, { key: "Delete" });

    expect(ipc.deleteAnnotation).not.toHaveBeenCalled();
  });

  it("undoes the last delete with Ctrl+Z", async () => {
    const original = makeAnnotation({ id: "annotation-keyboard-undo" });
    let project: Project = makeProject({ annotations: [] });

    useWorkspaceStore.setState({
      project,
      frameIndex: makeFrameIndex(),
      lastDeletedAnnotation: original,
    });
    vi.mocked(ipc.restoreAnnotation).mockImplementation(async () => {
      project = { ...project, annotations: [original] };
      return { project, annotation: original };
    });

    await renderApp();
    fireEvent.keyDown(window, { key: "z", ctrlKey: true });

    await waitFor(() => {
      expect(ipc.restoreAnnotation).toHaveBeenCalledWith(original.id);
    });
    expect(useWorkspaceStore.getState().lastDeletedAnnotation).toBeNull();
    expect(useWorkspaceStore.getState().project?.annotations).toHaveLength(1);
  });

  it("leaves Ctrl+Z to a focused text field", async () => {
    useWorkspaceStore.setState({
      project: makeProject(),
      frameIndex: makeFrameIndex(),
      lastDeletedAnnotation: makeAnnotation({ id: "annotation-typing" }),
    });

    await renderApp();
    const textarea = document.createElement("textarea");
    document.body.appendChild(textarea);
    textarea.focus();
    fireEvent.keyDown(textarea, { key: "z", ctrlKey: true });
    textarea.remove();

    expect(ipc.restoreAnnotation).not.toHaveBeenCalled();
  });
});
