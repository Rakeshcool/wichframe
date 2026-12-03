import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsDialog } from "@/components/SettingsDialog";
import * as ipc from "@/lib/ipc";
import { useWorkspaceStore } from "@/store/workspace";
import { resetWorkspace } from "@/test/fixtures";
import {
  defaultCacheDir,
  defaultProjectDir,
  settingsFixture,
} from "@/test/ipcMock";

function openSettings() {
  useWorkspaceStore.setState({ settingsDialogOpen: true });
  render(<SettingsDialog />);
}

describe("settings dialog", () => {
  beforeEach(() => {
    resetWorkspace();
    vi.mocked(ipc.getSettings).mockResolvedValue(settingsFixture());
    vi.mocked(ipc.setCacheDir).mockImplementation(async (cacheDir) =>
      settingsFixture(cacheDir ?? undefined),
    );
    vi.mocked(ipc.setProjectDir).mockImplementation(async (projectDir) =>
      settingsFixture(undefined, projectDir ?? undefined),
    );
    vi.mocked(ipc.pickDirectory).mockResolvedValue(null);
  });

  it("shows the current and default project and cache locations", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue(
      settingsFixture("D:\\Wichframe cache", "E:\\Wichframe projects"),
    );
    openSettings();

    expect(
      await screen.findByText("E:\\Wichframe projects"),
    ).toBeInTheDocument();
    expect(screen.getByText("D:\\Wichframe cache")).toBeInTheDocument();
    expect(screen.getByText(defaultProjectDir)).toBeInTheDocument();
    expect(screen.getByText(defaultCacheDir)).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Use default project folder" }),
    ).toBeEnabled();
    expect(
      screen.getByRole("button", { name: "Use default cache folder" }),
    ).toBeEnabled();
  });

  it("chooses a custom project folder", async () => {
    vi.mocked(ipc.pickDirectory).mockResolvedValue("F:\\Wichframe projects");
    vi.mocked(ipc.setProjectDir).mockResolvedValue(
      settingsFixture(undefined, "F:\\Wichframe projects"),
    );
    openSettings();

    const choose = await screen.findByRole("button", {
      name: "Choose project folder...",
    });
    await waitFor(() => expect(choose).toBeEnabled());
    fireEvent.click(choose);

    await waitFor(() => {
      expect(ipc.setProjectDir).toHaveBeenCalledWith("F:\\Wichframe projects");
    });
    expect(ipc.pickDirectory).toHaveBeenCalledWith(
      "Choose project folder",
      defaultProjectDir,
    );
    expect(
      await screen.findByText("F:\\Wichframe projects"),
    ).toBeInTheDocument();
  });

  it("chooses a custom cache folder", async () => {
    vi.mocked(ipc.pickDirectory).mockResolvedValue("E:\\Wichframe cache");
    vi.mocked(ipc.setCacheDir).mockResolvedValue(
      settingsFixture("E:\\Wichframe cache"),
    );
    openSettings();

    const choose = await screen.findByRole("button", {
      name: "Choose cache folder...",
    });
    await waitFor(() => expect(choose).toBeEnabled());
    fireEvent.click(choose);

    await waitFor(() => {
      expect(ipc.setCacheDir).toHaveBeenCalledWith("E:\\Wichframe cache");
    });
    expect(ipc.pickDirectory).toHaveBeenCalledWith(
      "Choose cache folder",
      defaultCacheDir,
    );
    expect(
      await screen.findByText("E:\\Wichframe cache"),
    ).toBeInTheDocument();
  });

  it("marks a missing project folder and resets it", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue(
      settingsFixture(undefined, "E:\\Disconnected", {
        projectDirAvailable: false,
      }),
    );
    openSettings();

    expect(await screen.findByText("Missing")).toBeInTheDocument();
    expect(
      screen.getByText(
        "This folder is unavailable. Choose another folder or use the default.",
      ),
    ).toBeInTheDocument();
    fireEvent.click(
      screen.getByRole("button", { name: "Use default project folder" }),
    );

    await waitFor(() => {
      expect(ipc.setProjectDir).toHaveBeenCalledWith(null);
    });
    await waitFor(() => {
      expect(
        screen.queryByText("Missing"),
      ).not.toBeInTheDocument();
    });
  });

  it("marks a missing cache folder and resets it", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue(
      settingsFixture("D:\\Disconnected", undefined, {
        cacheDirAvailable: false,
      }),
    );
    openSettings();

    expect(await screen.findByText("Missing")).toBeInTheDocument();
    fireEvent.click(
      screen.getByRole("button", { name: "Use default cache folder" }),
    );

    await waitFor(() => {
      expect(ipc.setCacheDir).toHaveBeenCalledWith(null);
    });
    await waitFor(() => {
      expect(
        screen.queryByText("Missing"),
      ).not.toBeInTheDocument();
    });
  });

  it("restores the default project location", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue(
      settingsFixture(undefined, "E:\\Wichframe projects"),
    );
    openSettings();

    const restore = await screen.findByRole("button", {
      name: "Use default project folder",
    });
    fireEvent.click(restore);

    await waitFor(() => {
      expect(ipc.setProjectDir).toHaveBeenCalledWith(null);
    });
    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Use default project folder" }),
      ).toBeDisabled();
    });
  });

  it("restores the default cache location", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue(
      settingsFixture("D:\\Wichframe cache"),
    );
    openSettings();

    const restore = await screen.findByRole("button", {
      name: "Use default cache folder",
    });
    fireEvent.click(restore);

    await waitFor(() => {
      expect(ipc.setCacheDir).toHaveBeenCalledWith(null);
    });
    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Use default cache folder" }),
      ).toBeDisabled();
    });
  });
});
