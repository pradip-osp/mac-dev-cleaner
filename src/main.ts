import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

type Risk = "safe" | "optional" | "utility";
type View = "overview" | "files" | "apps" | "cleanups";

type CleanupAction = {
  id: string;
  title: string;
  detail: string;
  category: "Safe" | "Optional" | "Utility";
  risk: Risk;
  impact: string;
  scope: string;
  needsPath?: boolean;
  needsSize?: boolean;
};

type CleanupResult = {
  success: boolean;
  code: number | null;
  stdout: string;
  stderr: string;
};

type StorageReport = {
  disk: DiskSummary;
  categories: CategorySummary[];
  largeFiles: StorageItem[];
  largeApps: StorageItem[];
  recommendations: Recommendation[];
  warnings: string[];
};

type DiskSummary = {
  mount: string;
  totalBytes: number;
  usedBytes: number;
  availableBytes: number;
};

type CategorySummary = {
  id: string;
  title: string;
  detail: string;
  sizeBytes: number;
  cleanupAction: string | null;
};

type StorageItem = {
  sizeBytes: number;
  path: string;
  name: string;
  kind: string;
};

type Recommendation = {
  id: string;
  title: string;
  detail: string;
  sizeBytes: number;
  priority: string;
  cleanupAction: string | null;
  path: string | null;
};

const actions: CleanupAction[] = [
  {
    id: "safe_all",
    title: "Run all safe cleanups",
    detail: "Node, Android/Gradle, Homebrew, and macOS user caches.",
    category: "Safe",
    risk: "safe",
    impact: "Recommended",
    scope: "Runs the low-risk cleanup set in sequence.",
  },
  {
    id: "node",
    title: "Node caches",
    detail: "npm, yarn, pnpm, and node-gyp cache cleanup.",
    category: "Safe",
    risk: "safe",
    impact: "Low risk",
    scope: "Clears package-manager caches and node-gyp state.",
  },
  {
    id: "android_gradle",
    title: "Android Studio + Gradle",
    detail: "Gradle daemons, wrapper distributions, and IDE temp caches.",
    category: "Safe",
    risk: "safe",
    impact: "Low risk",
    scope: "Targets generated Gradle and Android Studio cache folders.",
  },
  {
    id: "homebrew",
    title: "Homebrew cleanup",
    detail: "Unused dependencies and old package versions.",
    category: "Safe",
    risk: "safe",
    impact: "Low risk",
    scope: "Runs Homebrew cleanup commands when brew is installed.",
  },
  {
    id: "macos",
    title: "macOS user caches/logs",
    detail: "User cache and log folders only.",
    category: "Safe",
    risk: "safe",
    impact: "Low risk",
    scope: "Empties user-level Library cache and log folders.",
  },
  {
    id: "ios_simulators",
    title: "iOS Simulator cleanup",
    detail: "Unavailable runtimes and CoreSimulator cache data.",
    category: "Optional",
    risk: "optional",
    impact: "Can be large",
    scope: "May remove simulator data that Xcode can recreate later.",
  },
  {
    id: "ai_caches",
    title: "AI tool caches",
    detail: "Codeium, Windsurf, and Gemini cache folders.",
    category: "Optional",
    risk: "optional",
    impact: "May require re-indexing",
    scope: "Removes local assistant/editor cache data.",
  },
  {
    id: "android_avd",
    title: "Android AVD cleanup",
    detail: "Emulators, virtual devices, and AVD snapshots.",
    category: "Optional",
    risk: "optional",
    impact: "Deletes virtual devices",
    scope: "Deletes Android virtual device data and snapshots.",
  },
  {
    id: "android_sdk",
    title: "Android SDK extras",
    detail: "System images, build tools, and installed platforms.",
    category: "Optional",
    risk: "optional",
    impact: "Requires re-download",
    scope: "Removes downloadable SDK components.",
  },
  {
    id: "node_modules",
    title: "node_modules sweeper",
    detail: "Recursively removes node_modules under a chosen project folder.",
    category: "Optional",
    risk: "optional",
    impact: "Choose folder",
    scope: "Scans only the absolute folder path you provide.",
    needsPath: true,
  },
  {
    id: "large_files",
    title: "Large file detector",
    detail: "Lists large files without deleting anything.",
    category: "Utility",
    risk: "utility",
    impact: "No deletion",
    scope: "Reports matching files so you can review manually.",
    needsSize: true,
  },
];

const views: { id: View; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "files", label: "Large Files" },
  { id: "apps", label: "Apps" },
  { id: "cleanups", label: "Cleanups" },
];

const app = document.querySelector<HTMLDivElement>("#app");

if (!app) {
  throw new Error("App root was not found.");
}

const appRoot = app;

let activeView: View = "overview";
let selectedAction = actions[0];
let confirmBigAction = false;
let targetPath = "";
let minSizeGb = 1;
let isRunning = false;
let isScanning = false;
let report: StorageReport | null = null;
let lastResult: CleanupResult | null = null;
let errorMessage = "";

function render() {
  const optionalSelected = selectedAction.risk === "optional";
  const canRun =
    !isRunning &&
    (!optionalSelected || confirmBigAction) &&
    (!selectedAction.needsPath || targetPath.trim().length > 0);
  const runLabel = isRunning
    ? "Running..."
    : !canRun && optionalSelected
      ? "Confirm to run"
      : !canRun && selectedAction.needsPath
        ? "Add folder"
        : "Run cleanup";

  appRoot.innerHTML = `
    <main class="app-shell">
      <header class="topbar">
        <div class="title-group">
          <div class="app-mark" aria-hidden="true">M</div>
          <div>
            <p class="eyebrow">storage manager</p>
            <h1>Mac Dev Cleaner</h1>
          </div>
        </div>
        <nav class="tabs" aria-label="Storage views">
          ${views.map(viewTab).join("")}
        </nav>
        <div class="toolbar-actions">
          <div class="status-tile" data-state="${isScanning ? "running" : isRunning ? "running" : lastResult?.success ? "ok" : lastResult ? "warn" : "idle"}">
            <span class="status-dot ${isScanning || isRunning ? "running" : lastResult?.success ? "ok" : ""}"></span>
            <div>
              <strong>${isScanning ? "Scanning" : isRunning ? "Cleaning" : report ? "Scanned" : "Ready"}</strong>
              <span>${report ? formatBytes(report.disk.availableBytes) + " available" : "Run storage scan"}</span>
            </div>
          </div>
          <button class="scan-button" ${isScanning ? "disabled" : ""} data-scan>
            ${isScanning ? "Scanning..." : "Scan Mac"}
          </button>
        </div>
      </header>

      <section class="dashboard">
        ${activeView === "overview" ? overviewView() : ""}
        ${activeView === "files" ? filesView() : ""}
        ${activeView === "apps" ? appsView() : ""}
        ${activeView === "cleanups" ? cleanupsView(canRun, runLabel) : ""}
      </section>

      <section class="terminal ${isRunning || isScanning ? "is-running" : ""}" aria-live="polite">
        <div class="terminal-bar">
          <span>${isScanning ? "scanning storage" : isRunning ? "cleaning in background" : "activity log"}</span>
          <span>${lastResult?.code === null || lastResult?.code === undefined ? "" : `exit ${lastResult.code}`}</span>
        </div>
        <pre>${terminalText()}</pre>
      </section>
    </main>
  `;

  bindEvents();
}

function viewTab(view: { id: View; label: string }) {
  return `
    <button class="tab ${activeView === view.id ? "active" : ""}" data-view="${view.id}">
      ${view.label}
    </button>
  `;
}

function overviewView() {
  if (!report) return emptyState();
  const measuredBytes = report.categories.reduce((total, category) => total + category.sizeBytes, 0);
  const recommendedBytes = report.recommendations.reduce(
    (total, recommendation) => total + recommendation.sizeBytes,
    0,
  );
  const pressureBase = report.disk.usedBytes + report.disk.availableBytes;
  const diskPressurePercent = pressureBase ? Math.round((report.disk.usedBytes / pressureBase) * 100) : 0;
  const recommendationPercent = measuredBytes
    ? Math.min(100, Math.round((recommendedBytes / measuredBytes) * 100))
    : 0;
  const topCategories = [...report.categories]
    .sort((a, b) => b.sizeBytes - a.sizeBytes)
    .slice(0, 6);

  return `
    <div class="overview-grid">
      <section class="panel disk-panel">
        <div class="panel-heading">
          <div>
            <p class="eyebrow">macOS reported</p>
            <h2>${formatBytes(report.disk.availableBytes)} available</h2>
          </div>
          <strong>${diskPressurePercent}% pressure</strong>
        </div>
        <div class="meter pressure"><span style="width: ${diskPressurePercent}%"></span></div>
        <div class="stat-row">
          <span>${formatBytes(report.disk.usedBytes)} active system data</span>
          <span>${formatBytes(report.disk.totalBytes)} APFS volume</span>
        </div>
        <p class="explain-note">macOS APFS can report purgeable space, snapshots, and paired system/data volumes separately. Treat this as pressure, not a full file-by-file total.</p>
        <div class="summary-cards">
          <article>
            <span>Scanned candidates</span>
            <strong>${formatBytes(measuredBytes)}</strong>
          </article>
          <article>
            <span>Recommended review</span>
            <strong>${formatBytes(recommendedBytes)}</strong>
          </article>
          <article>
            <span>Unreadable paths</span>
            <strong>${report.warnings.length}</strong>
          </article>
        </div>
        <div class="meter recommendations"><span style="width: ${recommendationPercent}%"></span></div>
      </section>

      <section class="panel">
        <div class="panel-heading">
          <div>
            <p class="eyebrow">recommendations</p>
            <h2>${report.recommendations.length || "No"} actions</h2>
          </div>
          <button class="ghost-button" data-view="cleanups">Manage</button>
        </div>
        <div class="recommendation-list">
          ${report.recommendations.slice(0, 4).map(recommendationCard).join("") || `<p class="muted">No cleanup areas over 512 MB were found.</p>`}
        </div>
      </section>

      <section class="panel wide">
        <div class="panel-heading">
          <div>
            <p class="eyebrow">storage map</p>
            <h2>Largest cleanup areas</h2>
          </div>
        </div>
        <div class="category-grid">
          ${topCategories.map(categoryCard).join("")}
        </div>
      </section>
    </div>
  `;
}

function filesView() {
  if (!report) return emptyState();
  return `
    <section class="panel table-panel">
      <div class="panel-heading">
        <div>
          <p class="eyebrow">review before deleting</p>
          <h2>Large files</h2>
        </div>
        <label class="compact-field">
          <span>Minimum ${minSizeGb} GB</span>
          <input data-size type="range" min="1" max="20" value="${minSizeGb}" />
        </label>
      </div>
      ${itemTable(report.largeFiles, "No large files found in common user folders.")}
    </section>
  `;
}

function appsView() {
  if (!report) return emptyState();
  return `
    <section class="panel table-panel">
      <div class="panel-heading">
        <div>
          <p class="eyebrow">applications</p>
          <h2>Largest apps</h2>
        </div>
      </div>
      ${itemTable(report.largeApps, "No applications were found.")}
    </section>
  `;
}

function cleanupsView(canRun: boolean, runLabel: string) {
  return `
    <div class="cleanup-grid">
      <section class="panel">
        <div class="panel-heading">
          <div>
            <p class="eyebrow">recommended deletes</p>
            <h2>Cleanup queue</h2>
          </div>
        </div>
        <div class="recommendation-list">
          ${report?.recommendations.map(recommendationCard).join("") || `<p class="muted">Scan your Mac to generate recommendations.</p>`}
        </div>
      </section>

      <aside class="panel inspector">
        <div class="inspector-header">
          <div>
            <span class="risk ${selectedAction.risk}">${riskLabel(selectedAction.risk)}</span>
            <h3>${selectedAction.title}</h3>
          </div>
          <strong>${selectedAction.impact}</strong>
        </div>
        <p class="detail">${selectedAction.detail}</p>
        <div class="scope-row">
          <span>Scope</span>
          <p>${selectedAction.scope}</p>
        </div>

        ${selectedAction.needsPath ? pathControl() : ""}
        ${selectedAction.needsSize ? sizeControl() : ""}
        ${selectedAction.risk === "optional" ? confirmationControl() : ""}
        ${errorMessage ? `<div class="alert">${escapeHtml(errorMessage)}</div>` : ""}

        <button class="run-button" ${canRun ? "" : "disabled"} data-run>
          <span>${runLabel}</span>
        </button>
      </aside>

      <section class="panel wide">
        <div class="panel-heading">
          <div>
            <p class="eyebrow">manual actions</p>
            <h2>All cleanup tools</h2>
          </div>
        </div>
        <div class="action-grid">
          ${actions.map(actionCard).join("")}
        </div>
      </section>
    </div>
  `;
}

function emptyState() {
  return `
    <section class="panel empty-state">
      <p class="eyebrow">storage scan</p>
      <h2>Build a detailed summary first</h2>
      <p>Scan common user folders, application bundles, developer caches, downloads, simulator data, and package-manager caches. Nothing is deleted during scanning.</p>
      <button class="scan-button" data-scan>${isScanning ? "Scanning..." : "Scan Mac"}</button>
    </section>
  `;
}

function recommendationCard(recommendation: Recommendation) {
  return `
    <article class="recommendation">
      <div>
        <span class="priority">${recommendation.priority}</span>
        <strong>${recommendation.title}</strong>
        <p>${recommendation.detail}</p>
      </div>
      <div class="rec-side">
        <span>${formatBytes(recommendation.sizeBytes)}</span>
        ${
          recommendation.cleanupAction
            ? `<button class="ghost-button" data-action="${recommendation.cleanupAction}" data-view="cleanups">Review</button>`
            : `<small>Manual</small>`
        }
      </div>
    </article>
  `;
}

function categoryCard(category: CategorySummary) {
  return `
    <article class="category-card">
      <div>
        <strong>${category.title}</strong>
        <p>${category.detail}</p>
      </div>
      <span>${formatBytes(category.sizeBytes)}</span>
    </article>
  `;
}

function itemTable(items: StorageItem[], emptyMessage: string) {
  if (!items.length) return `<p class="muted">${emptyMessage}</p>`;
  return `
    <div class="item-table">
      ${items.map(itemRow).join("")}
    </div>
  `;
}

function itemRow(item: StorageItem) {
  return `
    <article class="item-row">
      <div>
        <strong>${escapeHtml(item.name)}</strong>
        <span>${escapeHtml(item.path)}</span>
      </div>
      <b>${formatBytes(item.sizeBytes)}</b>
    </article>
  `;
}

function actionCard(action: CleanupAction) {
  const active = action.id === selectedAction.id ? "active" : "";
  return `
    <button class="action-card ${active}" data-action="${action.id}">
      <span class="card-topline">
        <span class="risk ${action.risk}">${riskLabel(action.risk)}</span>
        <small>${action.impact}</small>
      </span>
      <strong>${action.title}</strong>
      <span class="card-detail">${action.detail}</span>
    </button>
  `;
}

function pathControl() {
  return `
    <label class="field">
      <span>Project folder</span>
      <input data-path type="text" value="${escapeAttribute(targetPath)}" placeholder="/Users/you/Projects" />
      <small>Use a project directory, not a system folder.</small>
    </label>
  `;
}

function sizeControl() {
  return `
    <label class="field">
      <span>Minimum file size: ${minSizeGb} GB</span>
      <input data-size type="range" min="1" max="20" value="${minSizeGb}" />
      <small>Detection only. No files are removed.</small>
    </label>
  `;
}

function confirmationControl() {
  return `
    <label class="confirm-row">
      <input data-confirm type="checkbox" ${confirmBigAction ? "checked" : ""} />
      <span>I understand this can remove large caches or downloaded assets.</span>
    </label>
  `;
}

function bindEvents() {
  document.querySelectorAll<HTMLButtonElement>("[data-view]").forEach((button) => {
    button.addEventListener("click", () => {
      const view = button.dataset.view as View | undefined;
      if (view && views.some((item) => item.id === view)) {
        activeView = view;
      }

      const action = button.dataset.action;
      if (action) {
        selectAction(action);
      }

      render();
    });
  });

  document.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((button) => {
    button.addEventListener("click", () => {
      selectAction(button.dataset.action);
      activeView = "cleanups";
      render();
    });
  });

  document.querySelectorAll<HTMLButtonElement>("[data-scan]").forEach((button) => {
    button.addEventListener("click", scanStorage);
  });

  document.querySelector<HTMLInputElement>("[data-confirm]")?.addEventListener("change", (event) => {
    confirmBigAction = (event.target as HTMLInputElement).checked;
    render();
  });

  document.querySelector<HTMLInputElement>("[data-path]")?.addEventListener("input", (event) => {
    targetPath = (event.target as HTMLInputElement).value;
  });

  document.querySelectorAll<HTMLInputElement>("[data-size]").forEach((input) => {
    input.addEventListener("input", (event) => {
      minSizeGb = Number((event.target as HTMLInputElement).value);
      render();
    });
  });

  document.querySelector<HTMLButtonElement>("[data-run]")?.addEventListener("click", runSelectedCleanup);
}

function selectAction(actionId?: string) {
  const next = actions.find((action) => action.id === actionId);
  if (!next || isRunning) return;
  selectedAction = next;
  errorMessage = "";
}

async function scanStorage() {
  if (isScanning) return;
  isScanning = true;
  errorMessage = "";
  render();

  try {
    report = await invoke<StorageReport>("scan_storage", {
      request: {
        minFileSizeGb: minSizeGb,
        maxItems: 80,
      },
    });
  } catch (error) {
    errorMessage = String(error);
  } finally {
    isScanning = false;
    render();
  }
}

async function runSelectedCleanup() {
  if (isRunning) return;
  isRunning = true;
  errorMessage = "";
  lastResult = null;
  render();

  try {
    lastResult = await invoke<CleanupResult>("run_cleanup", {
      request: {
        action: selectedAction.id,
        confirmBigAction,
        targetPath: targetPath.trim() || null,
        minSizeGb,
      },
    });
    await scanStorage();
  } catch (error) {
    errorMessage = String(error);
  } finally {
    isRunning = false;
    render();
  }
}

function terminalText() {
  if (isScanning) return "Scanning storage. This can take a moment for applications and developer caches.";
  if (isRunning) return "Cleanup is running in the background. The app remains responsive.";
  if (errorMessage) return errorMessage;
  if (!lastResult) {
    if (report?.warnings.length) {
      return `Scan completed with ${report.warnings.length} unreadable path(s).\n\n${report.warnings
        .slice(0, 12)
        .map((warning) => `- ${warning}`)
        .join("\n")}`;
    }
    return report ? "Scan completed. Review recommendations, large files, and apps above." : "No scan has run yet.";
  }

  const combined = [lastResult.stdout, lastResult.stderr].filter(Boolean).join("\n");
  return escapeHtml(combined.trim() || "The script finished without output.");
}

function riskLabel(risk: Risk) {
  return risk === "safe" ? "Safe" : risk === "utility" ? "Utility" : "Optional";
}

function formatBytes(bytes: number) {
  if (!bytes) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  return `${value >= 10 || unitIndex < 2 ? value.toFixed(0) : value.toFixed(1)} ${units[unitIndex]}`;
}

function escapeHtml(value: string) {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#039;");
}

function escapeAttribute(value: string) {
  return escapeHtml(value).replaceAll("`", "&#096;");
}

render();
