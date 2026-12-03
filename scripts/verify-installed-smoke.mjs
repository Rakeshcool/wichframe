import { execFileSync, spawn } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  statSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const defaultApp =
  process.platform === "win32"
    ? join(process.env.ProgramFiles ?? "C:\\Program Files", "Wichframe", "wichframe.exe")
    : "";

function assert(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

function parseArguments(argv) {
  const options = {
    app: process.env.WICHFRAME_APP ?? defaultApp,
    video: join(repoRoot, "demo.mp4"),
    port: 9225,
    timeoutSeconds: 900,
    help: false,
  };

  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];

    const value = () => {
      index += 1;
      const next = argv[index];

      if (!next) {
        throw new Error(`${argument} requires a value`);
      }

      return next;
    };

    switch (argument) {
      case "--app":
        options.app = resolve(value());
        break;
      case "--video":
        options.video = resolve(value());
        break;
      case "--port":
        options.port = Number(value());
        break;
      case "--timeout":
        options.timeoutSeconds = Number(value());
        break;
      case "--help":
      case "-h":
        options.help = true;
        break;
      default:
        throw new Error(`Unknown argument: ${argument}`);
    }
  }

  assert(
    Number.isInteger(options.port) && options.port > 1024 && options.port < 65536,
    "The CDP port must be an integer between 1025 and 65535",
  );
  assert(
    Number.isFinite(options.timeoutSeconds) && options.timeoutSeconds > 0,
    "The timeout must be a positive number of seconds",
  );

  return options;
}

function printUsage() {
  console.log(`Usage: npm run verify:installed -- [options]

Options:
  --app <path>      Installed Wichframe executable (default: %ProgramFiles%\\Wichframe\\wichframe.exe)
  --video <path>    Video used for the import/index/export check (default: demo.mp4)
  --port <number>   CDP port for the launched app (default: 9225)
  --timeout <secs>  Maximum time for the IPC workflow (default: 900)
  --help            Show this help

The check refuses to run while another Wichframe process is open and leaves its
project and exports under the OS temp directory.`);
}

function findRunningApp() {
  if (process.platform !== "win32") {
    return false;
  }

  try {
    const output = execFileSync(
      "tasklist",
      ["/FI", "IMAGENAME eq wichframe.exe", "/FO", "CSV", "/NH"],
      { encoding: "utf8", windowsHide: true },
    );

    return output.toLowerCase().includes("wichframe.exe");
  } catch (error) {
    throw new Error(`Could not check for running Wichframe instances: ${error.message}`);
  }
}

async function findCdpPage(port) {
  try {
    const response = await fetch(`http://127.0.0.1:${port}/json/list`, {
      signal: AbortSignal.timeout(1500),
    });

    if (!response.ok) {
      return null;
    }

    const pages = await response.json();

    return pages.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl) ?? null;
  } catch {
    return null;
  }
}

async function waitForPage(port, child, timeoutMs) {
  const deadline = Date.now() + timeoutMs;

  while (Date.now() < deadline) {
    if (child.exitCode !== null) {
      throw new Error(`The installed app exited before CDP was ready (code ${child.exitCode})`);
    }

    const page = await findCdpPage(port);

    if (page?.url.startsWith("http://tauri.localhost")) {
      return page;
    }

    await delay(500);
  }

  throw new Error(`The installed app did not expose CDP on port ${port}`);
}

async function openCdp(url, timeoutMs) {
  assert(
    typeof WebSocket === "function",
    "Node.js 22 or newer is required because global WebSocket is missing",
  );

  const socket = new WebSocket(url);

  await new Promise((resolveOpen, rejectOpen) => {
    const timer = setTimeout(() => {
      rejectOpen(new Error("The CDP connection timed out"));
    }, timeoutMs);

    socket.addEventListener(
      "open",
      () => {
        clearTimeout(timer);
        resolveOpen();
      },
      { once: true },
    );
    socket.addEventListener(
      "error",
      () => {
        clearTimeout(timer);
        rejectOpen(new Error("The CDP connection failed"));
      },
      { once: true },
    );
  });

  return socket;
}

function describeException(details) {
  const exception = details.exception;
  const properties = exception?.preview?.properties ?? [];
  const message = properties.find((property) => property.name === "message")?.value;
  const code = properties.find((property) => property.name === "code")?.value;

  if (message) {
    return code ? `${code}: ${message}` : message;
  }

  return exception?.description ?? details.text ?? "The evaluation failed";
}

async function evaluate(socket, expression, timeoutMs) {
  const requestId = 1;

  return new Promise((resolveEvaluation, rejectEvaluation) => {
    let timer;

    const finish = (callback, value) => {
      clearTimeout(timer);
      socket.removeEventListener("message", onMessage);
      socket.removeEventListener("close", onClose);
      socket.removeEventListener("error", onError);
      callback(value);
    };

    const onMessage = (event) => {
      const message = JSON.parse(event.data);

      if (message.id !== requestId) {
        return;
      }

      if (message.error) {
        finish(rejectEvaluation, new Error(message.error.message));
        return;
      }

      if (message.result.exceptionDetails) {
        finish(rejectEvaluation, new Error(describeException(message.result.exceptionDetails)));
        return;
      }

      finish(resolveEvaluation, message.result.result.value);
    };
    const onClose = () => {
      finish(rejectEvaluation, new Error("The CDP connection closed"));
    };
    const onError = () => {
      finish(rejectEvaluation, new Error("The CDP connection failed"));
    };

    timer = setTimeout(() => {
      finish(rejectEvaluation, new Error(`CDP evaluation timed out after ${timeoutMs} ms`));
    }, timeoutMs);

    socket.addEventListener("message", onMessage);
    socket.addEventListener("close", onClose);
    socket.addEventListener("error", onError);
    socket.send(
      JSON.stringify({
        id: requestId,
        method: "Runtime.evaluate",
        params: {
          expression,
          awaitPromise: true,
          returnByValue: true,
          userGesture: true,
        },
      }),
    );
  });
}

function buildExpression({ root, videoPath, projectName }) {
  const rootLiteral = JSON.stringify(root.replaceAll("\\", "/"));
  const videoLiteral = JSON.stringify(videoPath.replaceAll("\\", "/"));
  const nameLiteral = JSON.stringify(projectName);

  return `(async () => {
    for (let attempt = 0; attempt < 120 && !window.__TAURI_INTERNALS__; attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, 250));
    }

    if (!window.__TAURI_INTERNALS__) {
      throw new Error("The Tauri IPC bridge did not become available");
    }

    const invoke = (command, args) => window.__TAURI_INTERNALS__.invoke(command, args);
    const root = ${rootLiteral};
    const app = await invoke("app_info");
    const created = await invoke("create_project", { name: ${nameLiteral} });
    const imported = await invoke("import_media", { path: ${videoLiteral} });
    const mediaId = imported.media.id;
    const indexed = await invoke("index_media", { mediaId, force: false });
    const frameCount = indexed.index.frameCount;

    if (!Number.isInteger(frameCount) || frameCount < 1) {
      throw new Error("Indexing returned no presentation frames");
    }

    const reindexed = await invoke("index_media", { mediaId, force: true });

    if (reindexed.index.frameCount !== frameCount) {
      throw new Error("Forced re-indexing changed the presentation frame count");
    }

    const startFrameIndex = Math.min(10, frameCount - 1);
    const saved = await invoke("save_annotation", {
      input: {
        kind: "point",
        startFrameIndex,
        endFrameIndex: startFrameIndex,
        categoryId: "visual-changes",
        comment: "Installed build smoke annotation",
        status: "open",
        priority: null,
        screenshotPath: null,
        screenshotFrameIndex: null
      }
    });
    const options = { includeResolved: true, includeScreenshots: true };
    const json = await invoke("export_project", {
      format: "json",
      options,
      path: root + "/exports/check.json"
    });
    const csv = await invoke("export_project", {
      format: "csv",
      options,
      path: root + "/exports/check.csv"
    });
    const pdf = await invoke("export_project", {
      format: "pdf",
      options,
      path: root + "/exports/check.pdf"
    });

    return {
      url: location.href,
      app,
      project: {
        id: created.project.id,
        name: created.project.name
      },
      media: {
        filename: imported.media.filename,
        width: imported.media.width,
        height: imported.media.height,
        timeBase: imported.media.timeBase
      },
      index: {
        frameCount,
        reindexedFrameCount: reindexed.index.frameCount,
        secondsCount: indexed.index.seconds.length,
        thumbnailDir: indexed.index.thumbnailDir,
        thumbnailDigits: indexed.index.thumbnailDigits,
        thumbnailExtension: indexed.index.thumbnailExtension,
        indexingStatus: indexed.index.indexingStatus
      },
      annotation: {
        startFrameIndex,
        startPts: saved.annotation.startPts,
        comment: saved.annotation.comment,
        persisted: saved.project.annotations.length
      },
      exports: { json, csv, pdf }
    };
  })()`;
}

function verifySummary(summary) {
  assert(summary.url.startsWith("http://tauri.localhost"), `Unexpected app URL: ${summary.url}`);
  assert(summary.app.name === "Wichframe", `Unexpected app name: ${summary.app.name}`);
  assert(summary.media.width > 0 && summary.media.height > 0, "Media dimensions are missing");
  assert(
    (summary.media.timeBase?.den ?? summary.media.timeBase?.denominator) > 0,
    "The media time base is missing",
  );
  assert(summary.index.frameCount > 0, "The index is empty");
  assert(
    summary.index.reindexedFrameCount === summary.index.frameCount,
    "Forced re-indexing changed the frame count",
  );
  assert(
    summary.index.secondsCount === summary.index.frameCount,
    "The index timestamp count does not match the frame count",
  );
  assert(summary.index.indexingStatus === "fully_indexed", "The index is not fully indexed");
  assert(/^-?\d+$/.test(summary.annotation.startPts), "The annotation PTS is not an integer");
  assert(summary.annotation.persisted === 1, "The annotation was not persisted");
  assert(
    [summary.exports.json, summary.exports.csv, summary.exports.pdf].every(
      (result) => result.annotationCount === 1,
    ),
    "An export dropped the annotation",
  );
}

function verifyArtifacts(summary, root) {
  const json = JSON.parse(readFileSync(join(root, "exports", "check.json"), "utf8"));
  const csvLines = readFileSync(join(root, "exports", "check.csv"), "utf8")
    .trimEnd()
    .split(/\r?\n/);
  const pdf = readFileSync(join(root, "exports", "check.pdf"));
  const extension = summary.index.thumbnailExtension.replace(/^\./, "");
  const thumbnailNames = readdirSync(summary.index.thumbnailDir).filter((name) =>
    name.endsWith(`.${extension}`),
  );
  const thumbnailSet = new Set(thumbnailNames);

  assert(typeof json.exportSchemaVersion === "number", "The JSON export has no schema version");
  assert(
    json.media?.indexedFrameCount === summary.index.frameCount,
    "The JSON export has the wrong indexed frame count",
  );
  assert(
    json.annotations?.length === 1 &&
      json.annotations[0].startPts === summary.annotation.startPts,
    "The JSON export does not contain the saved annotation",
  );
  assert(csvLines.length === 2, "The CSV export does not contain exactly one annotation row");
  assert(
    csvLines[1].includes(summary.annotation.comment),
    "The CSV export does not contain the annotation comment",
  );
  assert(pdf.subarray(0, 5).toString() === "%PDF-", "The PDF export has no PDF header");
  assert(
    thumbnailNames.length === summary.index.frameCount,
    `Expected ${summary.index.frameCount} thumbnails but found ${thumbnailNames.length}`,
  );

  for (let index = 1; index <= summary.index.frameCount; index += 1) {
    const expected = `${String(index).padStart(summary.index.thumbnailDigits, "0")}.${extension}`;

    assert(thumbnailSet.has(expected), `Missing thumbnail ${expected}`);
    assert(
      statSync(join(summary.index.thumbnailDir, expected)).size > 0,
      `Thumbnail ${expected} is empty`,
    );
  }
}

async function stopChild(child) {
  if (!child || child.exitCode !== null || child.signalCode !== null) {
    return;
  }

  child.kill();

  const deadline = Date.now() + 5000;

  while (child.exitCode === null && child.signalCode === null && Date.now() < deadline) {
    await delay(100);
  }

  if (
    child.exitCode === null &&
    child.signalCode === null &&
    process.platform === "win32"
  ) {
    try {
      execFileSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], {
        stdio: "ignore",
        windowsHide: true,
      });
    } catch {}
  }
}

async function main() {
  const options = parseArguments(process.argv.slice(2));

  if (options.help) {
    printUsage();
    return;
  }

  assert(
    process.platform === "win32",
    "The installed-build smoke check currently targets Windows installers",
  );
  assert(
    existsSync(options.app),
    `Installed app not found at ${options.app}; build and install the MSI first`,
  );
  assert(existsSync(options.video), `Video not found at ${options.video}`);
  assert(
    !findRunningApp(),
    "Close every running Wichframe instance before running the installed smoke check",
  );
  assert(
    !(await findCdpPage(options.port)),
    `Port ${options.port} is already in use; pass a different --port`,
  );

  const stamp = new Date().toISOString().replaceAll(":", "-").replaceAll(".", "-");
  const runRoot = join(tmpdir(), `wichframe-installed-smoke-${stamp}`);
  const videoPath = join(runRoot, "media", basename(options.video));
  const projectName = `Installed smoke ${stamp}`;

  mkdirSync(join(runRoot, "media"), { recursive: true });
  mkdirSync(join(runRoot, "exports"), { recursive: true });
  copyFileSync(options.video, videoPath);

  let child = null;
  let socket = null;

  try {
    console.log(`Launching ${options.app}`);
    child = spawn(options.app, [], {
      env: {
        ...process.env,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${options.port}`,
      },
      stdio: "ignore",
      windowsHide: true,
    });

    const page = await waitForPage(options.port, child, 60000);
    socket = await openCdp(page.webSocketDebuggerUrl, 15000);
    const summary = await evaluate(
      socket,
      buildExpression({
        root: runRoot,
        videoPath,
        projectName,
      }),
      options.timeoutSeconds * 1000,
    );

    verifySummary(summary);
    verifyArtifacts(summary, runRoot);

    console.log(`App: ${summary.app.name} ${summary.app.version}`);
    console.log(`Project: ${summary.project.name} (${summary.project.id})`);
    console.log(
      `Media: ${summary.media.filename} ${summary.media.width}x${summary.media.height}`,
    );
    console.log(
      `Index: ${summary.index.frameCount} frames (forced re-index ${summary.index.reindexedFrameCount}), ${summary.index.secondsCount} timestamps, ${summary.index.indexingStatus}`,
    );
    console.log(
      `Annotation: frame ${summary.annotation.startFrameIndex}, PTS ${summary.annotation.startPts}`,
    );
    console.log(
      `Exports: JSON ${summary.exports.json.byteSize} B, CSV ${summary.exports.csv.byteSize} B, PDF ${summary.exports.pdf.byteSize} B`,
    );
    console.log(`Artifacts: ${runRoot}`);
    console.log("Installed smoke check passed.");
  } finally {
    socket?.close();
    await stopChild(child);
  }
}

main().catch((error) => {
  console.error(`Installed smoke check failed: ${error.message}`);
  process.exitCode = 1;
});
