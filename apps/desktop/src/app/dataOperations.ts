import { openFile, saveFile } from "../api/transport";
import type { Ref } from "vue";

import { api, type BackupReport, type ImportReport, type RestoreReport, type Settings } from "../api";
import type { I18nKey } from "./i18n";
import { manualSummary, saveWarning } from "./viewHelpers";
import type { ExportMode } from "./options";

export type DataOperationKind = "import" | "export" | "backup" | "restore";

type DataOperationDeps = {
  activeProfileName: Ref<string>;
  locale: Ref<string>;
  exportPath: Ref<string>;
  exportMode: Ref<ExportMode>;
  backupPath: Ref<string>;
  restorePath: Ref<string>;
  lastReport: Ref<ImportReport | null>;
  lastBackup: Ref<BackupReport | null>;
  lastRestore: Ref<RestoreReport | null>;
  lastDataOperation: Ref<DataOperationKind | null>;
  applySettings(settings: Settings): void;
  runTask(done: string | (() => string), task: () => Promise<unknown>): Promise<void>;
  t(key: I18nKey, params?: Record<string, string | number | boolean | null | undefined>): string;
  saveRecordViewPrefs(profileName?: string): void;
  loadProfiles(): Promise<void>;
  refreshAll(): Promise<void>;
};

export function createDataOperations(deps: DataOperationDeps) {
  function finishImport(report: ImportReport) {
    return deps.runTask(deps.t("status.importCompleted") + manualSummary(deps.t, report) + saveWarning(deps.t, report.warnings), async () => {
      deps.lastReport.value = report;
      deps.lastDataOperation.value = "import";
      await deps.refreshAll();
    });
  }

  // A profile name alone can reach the length limit of a file name.
  function defaultFileName(suffix: string) {
    return [...deps.activeProfileName.value].slice(0, 100).join("") + suffix;
  }

  async function pickExportFile(mode: ExportMode) {
    deps.exportMode.value = mode;
    const selected = await saveFile({
      title: mode === "json" ? deps.t("import.publicJson") : "CSV",
      defaultPath: defaultFileName(`-history.${mode}`),
      filters:
        mode === "json"
          ? [{ name: "Public JSON", extensions: ["json"] }]
          : [{ name: "CSV", extensions: ["csv"] }],
    });
    if (typeof selected === "string") {
      deps.exportPath.value = selected;
      await runExport();
    }
  }

  async function runExport() {
    const path = deps.exportPath.value.trim();
    if (!path) return;
    await deps.runTask(deps.t("status.exportCompleted"), async () => {
      if (deps.exportMode.value === "json") {
        await api.exportPublicJson(deps.activeProfileName.value, path, deps.locale.value);
      } else {
        await api.exportCsv(deps.activeProfileName.value, path, deps.locale.value);
      }
      deps.lastDataOperation.value = "export";
    });
  }

  async function pickBackupFile() {
    const selected = await saveFile({
      title: deps.t("import.createBackup"),
      defaultPath: defaultFileName("-nte-data-backup.zip"),
      filters: [{ name: "Backup zip", extensions: ["zip"] }],
    });
    if (typeof selected === "string") {
      deps.backupPath.value = selected;
      await runBackup();
    }
  }

  async function runBackup() {
    const path = deps.backupPath.value.trim();
    const done = () => deps.t("status.backupCreated") + saveWarning(deps.t, deps.lastBackup.value?.warnings);
    await deps.runTask(done, async () => {
      deps.lastBackup.value = await api.createBackup(path || null);
      deps.lastDataOperation.value = "backup";
    });
  }

  async function pickRestoreFile() {
    const selected = await openFile({
      title: deps.t("import.restoreBackup"),
      filters: [{ name: "Backup zip", extensions: ["zip"] }],
    });
    if (typeof selected === "string") {
      deps.restorePath.value = selected;
      await runRestore();
    }
  }

  async function runRestore() {
    const path = deps.restorePath.value.trim();
    if (!path) return;
    const done = () => deps.t("status.backupRestored") + saveWarning(deps.t, deps.lastRestore.value?.warnings);
    await deps.runTask(done, async () => {
      deps.lastRestore.value = await api.restoreBackup(path);
      deps.lastDataOperation.value = "restore";
      const settings = await api.getSettings();
      deps.saveRecordViewPrefs();
      deps.applySettings(settings);
      await deps.loadProfiles();
      await deps.refreshAll();
    });
  }

  return {
    finishImport,
    pickExportFile,
    runExport,
    pickBackupFile,
    runBackup,
    pickRestoreFile,
    runRestore,
  };
}
