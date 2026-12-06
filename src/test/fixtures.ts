import { useWorkspaceStore } from "@/store/workspace";
import type {
  Annotation,
  AnnotationStatus,
  Category,
  FrameIndexSummary,
  MediaAsset,
  Project,
} from "@/types/project";

export const PROJECT_ID = "project-fixture";
export const MEDIA_ID = "media-fixture";
export const CATEGORY_ID = "category-fixture";
export const FRAME_COUNT = 60;
export const FRAME_RATE = 30;
export const THUMBNAIL_DIR = "/fixtures/frames";
export const THUMBNAIL_DIGITS = 6;
export const THUMBNAIL_EXTENSION = "jpg";

export const category: Category = {
  id: CATEGORY_ID,
  name: "Continuity",
  color: "#5b8cff",
  sortOrder: 0,
  isDefault: true,
};

export function frameSeconds(index: number) {
  return Number((index / FRAME_RATE).toFixed(6));
}

export function thumbnailFile(index: number) {
  return `${String(index + 1).padStart(THUMBNAIL_DIGITS, "0")}.${THUMBNAIL_EXTENSION}`;
}

export function makeFrameIndex(frameCount = FRAME_COUNT): FrameIndexSummary {
  return {
    mediaId: MEDIA_ID,
    frameCount,
    seconds: Array.from({ length: frameCount }, (_, index) =>
      frameSeconds(index),
    ),
    thumbnailDir: THUMBNAIL_DIR,
    thumbnailExtension: THUMBNAIL_EXTENSION,
    thumbnailDigits: THUMBNAIL_DIGITS,
    indexingStatus: "fully_indexed",
  };
}

export function makeMedia(overrides: Partial<MediaAsset> = {}): MediaAsset {
  return {
    id: MEDIA_ID,
    projectId: PROJECT_ID,
    sourcePath: "/fixtures/source.mp4",
    filename: "source.mp4",
    durationSeconds: 2,
    width: 1280,
    height: 720,
    videoCodec: "h264",
    pixelFormat: "yuv420p",
    nominalFrameRate: { num: 30, den: 1 },
    averageFrameRate: { num: 30, den: 1 },
    timeBase: { num: 1, den: 30 },
    streamStartTime: 0,
    declaredFrameCount: FRAME_COUNT,
    indexedFrameCount: FRAME_COUNT,
    isVariableFrameRate: false,
    mediaFingerprint: "fixture",
    indexingStatus: "fully_indexed",
    rotationDegrees: 0,
    hasAudio: false,
    audioCodec: null,
    warnings: [],
    ...overrides,
  };
}

export function makeAnnotation(
  overrides: Partial<Annotation> = {},
): Annotation {
  return {
    id: "annotation-fixture",
    projectId: PROJECT_ID,
    mediaId: MEDIA_ID,
    kind: "point",
    startFrameIndex: 10,
    endFrameIndex: 10,
    startPts: "10",
    endPts: "10",
    categoryId: CATEGORY_ID,
    comment: "fixture comment",
    status: "open" as AnnotationStatus,
    priority: null,
    screenshotPath: null,
    screenshotFrameIndex: null,
    createdAt: "2026-12-03T00:00:00Z",
    updatedAt: "2026-12-03T00:00:00Z",
    ...overrides,
  };
}

export function makeProject(overrides: Partial<Project> = {}): Project {
  return {
    id: PROJECT_ID,
    name: "Integration fixture",
    createdAt: "2026-12-03T00:00:00Z",
    updatedAt: "2026-12-03T00:00:00Z",
    schemaVersion: 1,
    media: makeMedia(),
    categories: [category],
    annotations: [],
    ...overrides,
  };
}

export function resetWorkspace() {
  useWorkspaceStore.setState({
    appInfo: null,
    project: null,
    projectPath: null,
    recentProjects: [],
    saveState: "idle",
    savedAt: null,
    busy: false,
    dialogOpen: false,
    categoryDialogOpen: false,
    exportDialogOpen: false,
    settingsDialogOpen: false,
    previewQuality: "full",
    previewQualities: [],
    pdfQuality: "high",
    pdfImageFormat: "jpeg",
    notice: null,
    error: null,
    frameIndex: null,
    indexProgress: null,
    playheadFrame: null,
    seekRequest: null,
    selection: null,
    selectedAnnotationId: null,
    editingAnnotationId: null,
    loopSelection: false,
    shortcutHelpOpen: false,
    lastDeletedAnnotation: null,
    commentFocusToken: 0,
  });
}
