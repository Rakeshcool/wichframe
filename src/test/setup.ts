import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => path,
  invoke: vi.fn(),
}));

vi.mock("@/lib/ipc", async () => {
  const { createIpcMock } = await import("@/test/ipcMock");
  return createIpcMock();
});

class ResizeObserverStub {
  private readonly callback: ResizeObserverCallback;

  constructor(callback: ResizeObserverCallback) {
    this.callback = callback;
  }

  observe(target: Element) {
    Object.defineProperty(target, "clientWidth", {
      configurable: true,
      value: 1080,
    });
    this.callback(
      [
        {
          target,
          contentRect: { width: 1080 } as DOMRectReadOnly,
        } as ResizeObserverEntry,
      ],
      this as unknown as ResizeObserver,
    );
  }

  unobserve() {}

  disconnect() {}
}

vi.stubGlobal("ResizeObserver", ResizeObserverStub);

const capturedPointers = new Set<number>();

Element.prototype.setPointerCapture = function (pointerId: number) {
  capturedPointers.add(pointerId);
};

Element.prototype.hasPointerCapture = function (pointerId: number) {
  return capturedPointers.has(pointerId);
};

Element.prototype.releasePointerCapture = function (pointerId: number) {
  capturedPointers.delete(pointerId);
};

afterEach(() => {
  capturedPointers.clear();
  cleanup();
});
