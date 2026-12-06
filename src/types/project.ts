export interface Rational {
  num: number;
  den: number;
}

export type IndexingStatus =
  | "not_indexed"
  | "indexing"
  | "partially_indexed"
  | "fully_indexed"
  | "failed";

export interface MediaAsset {
  id: string;
  projectId: string;
  sourcePath: string;
  filename: string;
  durationSeconds: number | null;
  width: number | null;
  height: number | null;
  videoCodec: string | null;
  pixelFormat: string | null;
  nominalFrameRate: Rational | null;
  averageFrameRate: Rational | null;
  timeBase: Rational | null;
  streamStartTime: number | null;
  declaredFrameCount: number | null;
  indexedFrameCount: number | null;
  isVariableFrameRate: boolean | null;
  mediaFingerprint: string | null;
  indexingStatus: IndexingStatus;
  rotationDegrees: number;
  hasAudio: boolean;
  audioCodec: string | null;
  warnings: string[];
}

export interface Category {
  id: string;
  name: string;
  color: string;
  sortOrder: number;
  isDefault: boolean;
}

export type AnnotationKind = "point" | "range";

export type AnnotationStatus = "open" | "in_progress" | "resolved" | "approved";

export type AnnotationPriority = "low" | "normal" | "high";

export interface Annotation {
  id: string;
  projectId: string;
  mediaId: string;
  kind: AnnotationKind;
  startFrameIndex: number;
  endFrameIndex: number;
  startPts: string;
  endPts: string;
  categoryId: string;
  comment: string;
  status: AnnotationStatus;
  priority: AnnotationPriority | null;
  screenshotPath: string | null;
  screenshotFrameIndex: number | null;
  createdAt: string;
  updatedAt: string;
}

export interface CategoryInput {
  id: string | null;
  name: string;
  color: string;
}

export interface AnnotationInput {
  id: string | null;
  kind: AnnotationKind;
  startFrameIndex: number;
  endFrameIndex: number;
  categoryId: string;
  comment: string;
  status: AnnotationStatus;
  priority: AnnotationPriority | null;
  screenshotPath: string | null;
  screenshotFrameIndex: number | null;
}

export interface AnnotationResult {
  project: Project;
  annotation: Annotation;
}

export interface Project {
  id: string;
  name: string;
  createdAt: string;
  updatedAt: string;
  schemaVersion: number;
  media: MediaAsset | null;
  categories: Category[];
  annotations: Annotation[];
}

export interface ProjectSummary {
  id: string;
  name: string;
  path: string;
  createdAt: string;
  updatedAt: string;
}

export interface OpenProjectResult {
  project: Project;
  summary: ProjectSummary;
}

export interface ImportMediaResult {
  project: Project;
  media: MediaAsset;
}

export interface MediaSourceStatus {
  available: boolean;
  path: string;
  sizeBytes: number | null;
}

export interface FrameIndexSummary {
  mediaId: string;
  frameCount: number;
  seconds: number[];
  thumbnailDir: string;
  thumbnailExtension: string;
  thumbnailDigits: number;
  indexingStatus: IndexingStatus;
}

export interface IndexMediaResult {
  project: Project;
  index: FrameIndexSummary;
}

export type ExportFormat = "json" | "csv" | "pdf" | "markdown";

export type PdfQuality = "high" | "medium" | "low" | "ultra_low";

export type PdfImageFormat = "png" | "jpeg";

export interface ExportOptions {
  includeResolved: boolean;
  includeScreenshots: boolean;
  pdfQuality: PdfQuality;
  pdfImageFormat: PdfImageFormat;
}

export interface ExportResult {
  path: string;
  format: ExportFormat;
  annotationCount: number;
  byteSize: number;
}

export interface AppInfo {
  name: string;
  version: string;
  schemaVersion: number;
  projectFileExtension: string;
  appDataDir: string;
}

export type PreviewQuality = "full" | "half" | "third" | "quarter";

export interface PreviewQualityInfo {
  quality: PreviewQuality;
  height: number;
}

export interface AppSettings {
  cacheDir: string;
  defaultCacheDir: string;
  projectDir: string;
  defaultProjectDir: string;
  cacheDirAvailable: boolean;
  projectDirAvailable: boolean;
  previewQuality: PreviewQuality;
  previewQualities: PreviewQualityInfo[];
  pdfQuality: PdfQuality;
  pdfImageFormat: PdfImageFormat;
}
