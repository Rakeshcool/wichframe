# Wichframe --- Product & Implementation Specification

## 1. Product Overview

Build **Wichframe**, a local-first desktop application that lets
non-technical clients give precise, visual feedback on video content.

A client should be able to import a video, inspect it through a
frame-by-frame filmstrip timeline, select the exact frame or frame range
that needs attention, add a comment, assign a color-coded category, and
export a structured review for an editor.

The product solves a communication problem: clients often describe
feedback using approximate seconds or vague visual descriptions, while
editors need precise, actionable time and frame references.

**Core principle:** one source-video frame corresponds to one timeline
frame cell. The filmstrip must represent every frame in the source
sequence, in order. Do not substitute periodic representative
thumbnails, repeat frames to fill gaps, or silently skip frames.

The first release is a standalone desktop application. Architect the
project and annotation data so a future client-sharing or cloud-review
mode can be added without replacing the core timeline and project model.

## 2. Product Goals

### Primary goals

-   Make video feedback understandable to non-technical users.
-   Provide a visually accurate, frame-by-frame filmstrip timeline.
-   Support both point comments and selected frame ranges.
-   Make feedback easy to scan using color-coded categories.
-   Keep the workflow local-first, responsive, and simple.
-   Produce precise, portable feedback that editors can use in their
    editing software.

### Non-goals for the MVP

-   Full video editing, trimming, compositing, or rendering.
-   Real-time multi-user collaboration.
-   User accounts, cloud storage, or subscriptions.
-   AI-generated feedback or automatic creative decisions.
-   Replacing Premiere Pro, After Effects, DaVinci Resolve, or other
    NLEs.

## 3. Target Users and Main Workflow

### Users

1.  **Client / reviewer:** watches a video and marks sections that need
    changes.
2.  **Editor / producer:** receives the review and uses the precise
    timecodes, frame numbers, screenshots, categories, and comments to
    make revisions.

### Main workflow

1.  Create a review project.
2.  Import one video file.
3.  Read its media metadata.
4.  Generate and cache a thumbnail image for every source frame.
5.  Open the video in the preview player.
6.  Scrub through the filmstrip timeline.
7.  Select a frame or drag across a frame range.
8.  Add a comment and choose a category.
9.  Review, edit, resolve, or delete annotations.
10. Save the project locally and export feedback as JSON, CSV, or PDF.

## 4. UX and Visual Direction

Create a minimal, professional desktop interface. It should feel like a
focused review tool, not a complicated video editor.

### Design principles

-   Dark neutral workspace by default, with restrained contrast.
-   Clear typography and generous spacing.
-   Avoid unnecessary panels, toolbars, gradients, and decoration.
-   Use color only where it communicates annotation category or status.
-   Make the primary actions obvious: Import, Play/Pause, Add Feedback,
    Export.
-   Support keyboard navigation and accessible control labels.
-   Keep the video preview visually dominant.
-   Ensure the timeline remains usable at different window sizes.

### Main workspace layout

1.  **Top bar**
    -   Project name.
    -   Video filename and media information.
    -   Save status.
    -   Export action.
    -   Optional project settings.
2.  **Video preview**
    -   Video playback.
    -   Current timecode and frame number.
    -   Play/pause.
    -   Step one frame backward or forward.
    -   Playback speed.
    -   Fit-to-window option.
    -   Optional audio mute/volume control.
3.  **Timeline**
    -   Time ruler.
    -   Frame-by-frame filmstrip.
    -   Playhead.
    -   Horizontal scrolling and zoom.
    -   Frame/range selection.
    -   Color-coded annotation overlays or tracks.
    -   Visible annotation markers.
4.  **Feedback panel**
    -   List of annotations.
    -   Category, comment, time/frame range, and status.
    -   Click an item to seek to its location.
    -   Edit, resolve/reopen, or delete actions.
    -   Filter by category and status.
5.  **Add-feedback interface**
    -   Comment text.
    -   Category.
    -   Optional priority.
    -   Selected frame or range shown clearly.
    -   Optional captured reference frame.
    -   Save and cancel actions.

## 5. Filmstrip Timeline --- Critical Requirement

The filmstrip is the central interaction of the application.

### 5.1 Exact frame representation

Every source frame must have its own timeline cell. Each cell must
display the actual image content of that corresponding source frame.

For a constant-frame-rate 30 FPS video, the sequence begins:

-   Frame index 0: first decoded frame.
-   Frame index 1: second decoded frame.
-   Frame index 2: third decoded frame.
-   Frame index 3: fourth decoded frame.

Continue in source presentation order until the final frame.

Do not: - Extract one image every 1, 2, or 5 seconds and present it as a
complete filmstrip. - Duplicate a thumbnail to fill timeline space. -
Skip frames because they look visually similar. - Infer frame positions
from rounded seconds. - Change the source frame order. - Treat a
periodic thumbnail strip as the authoritative frame timeline.

A lower-resolution image is acceptable for timeline display, but it must
be derived from the exact corresponding source frame. It is a scaled
frame image, not a substitute image from another timestamp.

### 5.2 Frame identity and timing

Every decoded frame needs a stable identity within the imported media:

-   Source frame index / decode sequence index.
-   Presentation timestamp (PTS), where available.
-   Time base.
-   Exact presentation time.
-   Duration, where available.
-   Derived display timecode.
-   Thumbnail cache key/path.

Do not assume all media is constant-frame-rate. Variable-frame-rate
(VFR) media must preserve actual presentation timestamps. Frame index
and timestamp are different concepts and both must be retained.

Use rational time values where practical. Avoid floating-point rounding
as the authoritative representation of frame time.

For constant-frame-rate media, frame rate should be represented as a
rational value (for example, 30000/1001), not rounded to 30. For VFR
media, use decoded frame timestamps and the stream time base.

### 5.3 Zoom behavior

The user should be able to zoom from an overview of the complete video
to a close-up view of individual frames.

-   **Overview:** all frames remain represented in the timeline
    sequence, but individual cells may become too narrow to display
    their images legibly. At this scale, use a compressed visual
    overview while retaining the exact frame mapping and annotation
    positions. Do not claim that every frame is individually visible
    when the available screen width cannot display them.
-   **Medium zoom:** show a sequence of actual frame images with
    readable cells.
-   **Close zoom:** show individual consecutive frames at larger sizes.
-   **Frame-level zoom:** make individual frame cells easy to select and
    inspect.

Zoom changes visual scale only. It must never change, resample, or
discard the underlying frame sequence.

### 5.4 Scrubbing and selection

-   Clicking a frame cell seeks the preview to that exact frame.
-   Dragging the playhead seeks continuously using the correct frame
    timestamps.
-   Dragging across the filmstrip creates a frame-range selection.
-   A click without a drag can create a point annotation.
-   Show selection start/end timecodes and frame numbers.
-   Keep the playhead visually distinct from the selection.
-   Support horizontal scrolling without accidental annotation creation.
-   Use a clear hover state and optional enlarged hover preview.
-   Keep the selected range aligned with frame boundaries.

### 5.5 Performance strategy

A ten-minute video at 30 FPS contains approximately 18,000 frames. The
application must represent all of them without loading every
full-resolution image into memory at once.

Use: - One lightweight thumbnail generated from each actual source
frame. - Virtualized rendering: mount/render only visible timeline cells
plus a small overscan region. - Lazy image decoding and loading. -
Bounded in-memory cache with an eviction strategy. - Disk-backed
thumbnail cache. - Background thumbnail generation with progress
reporting. - Cancellation when the user removes or replaces the source
media. - Responsive scrubbing while thumbnail generation is still
running, where feasible. - A placeholder for frames whose thumbnail has
not yet been generated; never fill missing cells with a neighboring
frame.

Do not generate only periodic thumbnails as a performance shortcut.
Optimize storage, image dimensions, decoding, caching, and rendering
instead.

## 6. Video Import and Media Processing

### Import behavior

-   Support common formats through FFmpeg, including MP4, MOV, and MKV
    where the installed FFmpeg build supports their codecs.
-   Copying the source video into the project should be optional. Prefer
    referencing the original file by default to avoid unnecessary
    duplication.
-   Clearly detect when the source file has moved or is unavailable.
-   Display import and indexing progress.
-   Handle unsupported codecs and corrupt media with useful error
    messages.
-   Never silently create an incomplete filmstrip and mark the project
    as fully indexed.

### Media metadata

Use FFprobe / FFmpeg to inspect: - Container duration. - Video stream
dimensions. - Codec and pixel format. - Nominal and average frame rate,
when available. - Time base. - Stream start time. - Frame count, when
reliably available. - Audio stream metadata. - Rotation/display
orientation. - Variable-frame-rate indicators where determinable.

Do not assume container duration multiplied by nominal FPS is always the
exact frame count.

### Frame extraction

Use FFmpeg decoding to obtain every displayed video frame in
presentation order.

Requirements: - Preserve PTS and stream time-base information. - Handle
B-frames and decode order versus presentation order correctly. - Account
for stream start times and non-zero timestamps. - Respect
rotation/display metadata. - Handle VFR sources without forcing an
inaccurate constant frame rate. - Store a stable frame record for each
decoded presentation frame. - Generate a small image for each exact
frame for filmstrip use. - Optionally generate a larger still image when
a user creates an annotation. - Make extraction restartable and safe
after interruption.

The implementation must validate the extracted frame count against the
decoder's completed output and report uncertainty when the source does
not provide a reliable declared count.

### Audio and playback

For the MVP, use a reliable video playback layer that supports the
formats targeted by the application. Keep playback position synchronized
with the timeline.

The timeline's authoritative seek target should be a source presentation
timestamp / frame identity, not a rounded display string. Verify the
displayed frame after seeking, particularly for VFR sources and
keyframe-based seeking.

## 7. Annotation System

Support two annotation types:

### Point annotation

Used when feedback refers to one specific frame or moment.

Fields: - Annotation ID. - Frame index. - Presentation timestamp. -
Category. - Comment. - Status. - Created/updated timestamps. - Optional
priority. - Optional reference screenshot.

### Range annotation

Used when feedback applies to a section of the video.

Fields: - Annotation ID. - Start frame index. - End frame index. - Start
presentation timestamp. - End presentation timestamp. - Category. -
Comment. - Status. - Created/updated timestamps. - Optional priority. -
Optional reference screenshot.

Define range semantics consistently. Prefer inclusive start and
exclusive end frame boundaries internally, or document another
convention and apply it everywhere. The UI should show an understandable
start and end point. Never create ambiguity about whether the final
selected frame is included.

### Default categories

Use editable categories with names and colors:

  -----------------------------------------------------------------------
  Category                Suggested color         Meaning
  ----------------------- ----------------------- -----------------------
  Visual changes          Red                     Animation, composition,
                                                  graphics, or visual
                                                  treatment

  Timing / Pacing         Amber                   Speed, duration,
                                                  rhythm, or transition
                                                  timing

  Text / Typography       Blue                    Copy, font, hierarchy,
                                                  position, or
                                                  readability

  Audio                   Purple                  Music, voiceover, sound
                                                  effects, or
                                                  synchronization

  General feedback        Gray                    Other suggestions

  Approved                Green                   Reviewed and approved
                                                  section
  -----------------------------------------------------------------------

Store category colors as data, not hard-coded UI logic. Allow users to
customize category names and colors. Do not rely on color alone: always
display a category label or icon as well.

### Annotation statuses

-   Open
-   In progress
-   Resolved
-   Approved

A resolved annotation should remain in the project and be available in
exports unless the user explicitly excludes it.

### Screenshot capture

When an annotation is created, offer to capture the currently displayed
source frame. For range annotations, capture the selected start frame by
default and allow the user to choose another frame in the range.

The screenshot is supporting context. It must not replace the exact
frame/timecode reference.

## 8. Project Data Model

Use SQLite for project metadata and annotations. Keep generated
thumbnails and optional screenshots in a project-managed cache/assets
directory.

Suggested entities:

### Project

-   `id`
-   `name`
-   `created_at`
-   `updated_at`
-   `schema_version`

### MediaAsset

-   `id`
-   `project_id`
-   `source_path`
-   `filename`
-   `duration`
-   `width`
-   `height`
-   `video_codec`
-   `nominal_frame_rate_num`
-   `nominal_frame_rate_den`
-   `time_base_num`
-   `time_base_den`
-   `is_variable_frame_rate`
-   `media_fingerprint`
-   `indexing_status`

### VideoFrame

-   `media_id`
-   `frame_index`
-   `pts`
-   `time_base_num`
-   `time_base_den`
-   `presentation_time`
-   `duration`, if known
-   `thumbnail_path`
-   `thumbnail_status`

### Annotation

-   `id`
-   `project_id`
-   `media_id`
-   `type` (`point` or `range`)
-   `start_frame_index`
-   `end_frame_index`
-   `start_pts`
-   `end_pts`
-   `category_id`
-   `comment`
-   `status`
-   `priority`
-   `screenshot_path`
-   `created_at`
-   `updated_at`

### Category

-   `id`
-   `project_id` or global/default scope
-   `name`
-   `color`
-   `sort_order`
-   `is_default`

Use database migrations and include a schema version. Use transactions
for project and annotation changes. Add indexes for media/frame lookups
and annotation range queries.

## 9. Recommended Technology Stack

  Area                          Technology
  ----------------------------- ----------------------------------------------
  Desktop shell                 Tauri 2
  Core/backend                  Rust
  Frontend                      React + TypeScript
  Styling                       Tailwind CSS
  UI primitives                 shadcn/ui, adapted to the product
  Video metadata and decoding   FFmpeg / FFprobe
  Local database                SQLite
  Timeline rendering            HTML Canvas or a carefully virtualized DOM
  Frontend state                Zustand or an equivalent lightweight store
  Validation                    Rust-side validation plus TypeScript schemas

### Architecture principles

-   Keep media decoding and filesystem operations out of React
    components.
-   Keep timeline calculations in a testable domain layer.
-   Use typed Tauri commands and events.
-   Keep UI state separate from persisted project state.
-   Use Rust for project management, media indexing orchestration, cache
    management, and export generation.
-   Use a playback component for preview; do not build a custom codec or
    video decoder for the MVP.
-   Avoid introducing a server or cloud dependency in the first release.

## 10. Suggested Application Modules

Organize the codebase into clear modules. Adapt the exact folder
structure to the chosen starter repository, but preserve these
boundaries.

### Rust backend

-   `project`: create, open, save, close, and migrate projects.
-   `media`: import, validate, inspect, relink, and remove media.
-   `decoder`: FFmpeg process or library integration.
-   `frame_index`: enumerate presentation frames and retain timing
    metadata.
-   `thumbnail`: generate, cache, retrieve, and evict frame images.
-   `timeline`: frame/time conversion and range calculations.
-   `annotation`: create, update, delete, filter, and resolve
    annotations.
-   `export`: JSON, CSV, and PDF generation.
-   `storage`: SQLite access and filesystem layout.
-   `events`: progress, cancellation, and task status reporting.

### Frontend

-   `workspace`: main application layout.
-   `video-preview`: playback controls and time/frame display.
-   `filmstrip`: virtualized frame cells, ruler, playhead, zoom, and
    scrolling.
-   `selection`: point and range selection interactions.
-   `annotation-panel`: feedback list and filters.
-   `annotation-editor`: create/edit feedback.
-   `category-manager`: category labels and colors.
-   `project-dialogs`: create/open/relink project.
-   `export-dialog`: choose export format and options.

## 11. Export Formats

### JSON

JSON is the canonical machine-readable export. Include: - Project and
media information. - Frame rate and time-base information. - VFR
indicator. - Frame indices and exact PTS/time values. - Annotation type
and range semantics. - Category name and color. - Comment and status. -
Screenshot reference, if included. - Export schema version.

Do not export only rounded seconds. Include exact frame and timestamp
data.

### CSV

Provide one row per annotation with columns such as: - Type - Start
frame - End frame - Start time - End time - Category - Status -
Priority - Comment

### PDF

Create a readable review report containing: - Project and video
details. - A summary of open/resolved annotations. - Ordered feedback
entries. - Timecodes and frame ranges. - Category labels and colors. -
Optional captured screenshots.

### Future editor integrations

Design exports so that future integrations can map feedback to: - Adobe
Premiere Pro markers. - After Effects composition markers. - DaVinci
Resolve markers or interchange formats. - Other editorial handoff
formats.

Do not claim native project-file integration in the MVP unless it is
implemented and tested.

## 12. Reliability, Error Handling, and Edge Cases

Handle and test: - Constant-frame-rate video. - Variable-frame-rate
video. - Fractional frame rates such as 24000/1001 and 30000/1001. -
Non-zero stream start timestamps. - Missing or unreliable declared frame
counts. - Long-GOP codecs and B-frames. - Rotated video. - Very long
videos. - High-resolution video. - Audio-only files and files with no
video stream. - Corrupt or truncated media. - Missing source files after
project creation. - Interrupted thumbnail generation. - Disk-full and
permission errors. - Duplicate imports. - User cancellation during
indexing. - App shutdown during background processing.

A project must clearly distinguish between: - Not indexed. - Indexing. -
Partially indexed. - Fully indexed. - Indexing failed.

Never label a partially indexed filmstrip as complete.

## 13. Performance and Resource Requirements

-   Keep the UI responsive during media inspection and thumbnail
    extraction.
-   Run indexing and thumbnail generation off the UI thread.
-   Use bounded concurrency to avoid exhausting CPU, memory, or disk.
-   Avoid retaining full-resolution decoded frames in memory.
-   Use small, consistent thumbnail dimensions appropriate for the
    timeline.
-   Virtualize filmstrip cells and use overscan.
-   Cache thumbnails on disk and decode only visible images.
-   Debounce zoom and resize work.
-   Cancel obsolete work when the source media or project changes.
-   Provide progress and meaningful error states.
-   Benchmark large projects, including a ten-minute 30 FPS source with
    approximately 18,000 frames.

## 14. MVP Acceptance Criteria

The MVP is not complete until all of the following are verified:

1.  A user can create and reopen a local project.
2.  A user can import a supported video.
3.  The app reads and displays useful media metadata.
4.  The app indexes every decoded presentation frame.
5.  Every indexed frame has its own thumbnail derived from that exact
    frame.
6.  The filmstrip preserves the complete source frame order.
7.  No periodic thumbnail sampling is used as a substitute for the
    frame-by-frame filmstrip.
8.  The timeline can be zoomed and scrolled without changing frame
    identity or timing.
9.  Clicking a frame seeks the preview to the corresponding frame.
10. The playhead remains synchronized with video playback.
11. Users can create point and range annotations.
12. Annotations retain exact frame references and presentation
    timestamps.
13. Users can assign categories and colors.
14. Users can edit, delete, filter, and resolve annotations.
15. Projects persist after the application closes.
16. JSON export retains exact timing and frame information.
17. The UI remains responsive while indexing a large video.
18. Missing thumbnails are shown as pending/error states rather than
    replaced with duplicated neighboring images.
19. VFR media is not incorrectly mapped using a rounded constant frame
    rate.
20. Errors are visible, actionable, and do not silently corrupt project
    data.

## 15. Testing Strategy

### Unit tests

-   Frame index and timestamp conversions.
-   Rational time-base arithmetic.
-   Range boundary semantics.
-   Annotation validation.
-   Category validation.
-   Project serialization and migrations.
-   Export schema validation.

### Integration tests

-   FFprobe metadata extraction.
-   Full frame enumeration on known test clips.
-   Thumbnail-to-frame identity verification.
-   Seeking to known frame positions.
-   Project save/reopen.
-   JSON and CSV round trips.
-   Interrupted indexing and recovery.

### Test media

Create or obtain small test clips with: - A visible frame counter burned
into every frame. - A constant 30 FPS sequence. - A fractional
frame-rate sequence. - A VFR sequence. - A rotated clip. - A clip with a
non-zero start timestamp, where practical.

Use the burned-in frame counter to verify that each filmstrip cell
displays the correct source frame. This is essential: a visually
plausible filmstrip is not proof of frame accuracy.

## 16. Implementation Phases

### Phase 1 --- Desktop foundation

-   Set up Tauri 2, Rust, React, and TypeScript.
-   Establish project structure and typed command/event contracts.
-   Build the main workspace and local project lifecycle.

### Phase 2 --- Media inspection and playback

-   Integrate FFprobe.
-   Import and validate video.
-   Display video metadata.
-   Implement preview playback and synchronized time display.

### Phase 3 --- Frame indexing and filmstrip

-   Decode every presentation frame.
-   Preserve frame identity, PTS, and time base.
-   Generate one thumbnail per actual frame.
-   Implement disk caching and indexing progress.
-   Build the virtualized, zoomable, horizontally scrollable filmstrip.
-   Verify exact frame-to-cell mapping with test media.

This phase is the highest-risk technical milestone. Validate it before
spending time polishing the rest of the interface.

### Phase 4 --- Annotation experience

-   Implement frame seeking and frame stepping.
-   Add point and range selection.
-   Add categories, colors, comments, and statuses.
-   Add screenshot capture.
-   Build the feedback list and navigation.

### Phase 5 --- Persistence and exports

-   Persist projects and annotations in SQLite.
-   Add project recovery and missing-media relinking.
-   Implement JSON and CSV exports.
-   Add PDF review reports.

### Phase 6 --- Polish and validation

-   Test large and VFR videos.
-   Improve keyboard accessibility.
-   Profile memory, CPU, and disk use.
-   Refine error states and empty states.
-   Validate all MVP acceptance criteria.

## 17. Development Rules

-   Build the smallest complete vertical slice before adding secondary
    features.
-   Prioritize frame accuracy over visual polish.
-   Never fake frame-level precision using rounded seconds.
-   Never use sampled thumbnails as the authoritative filmstrip.
-   Keep every displayed frame cell traceable to its source frame
    identity and timestamp.
-   Do not block the UI while decoding or indexing.
-   Do not add cloud services, accounts, analytics, or AI features to
    the MVP.
-   Keep media processing, persistence, timeline logic, and UI
    responsibilities separated.
-   Write tests for timing and frame mapping before relying on them in
    the interface.
-   Document any format limitations rather than silently degrading
    behavior.

## 18. Definition of Success

A non-technical client can import a video, visually locate the exact
moment they want changed, select one frame or a continuous range, write
a simple comment, and export feedback.

An editor can open that feedback and immediately understand: - Which
video is being reviewed. - Exactly which frame or range is affected. -
The precise timecode and frame references. - What category the feedback
belongs to. - What the client wants changed. - Which sections are still
open or already resolved.

**Wichframe should make precise video feedback feel as simple as
pointing at a moment on screen.**
