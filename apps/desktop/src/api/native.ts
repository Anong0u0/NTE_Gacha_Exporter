import { invoke, openFile } from "./transport";
import { recordsApi } from "./records";
import type {
  AppApi,
  BackupReport,
  CaptureStatus,
  DoctorReport,
  DiagnosticStatus,
  PendingAdminDiagnostic,
  MapLocaleList,
  PendingAdminCapture,
  Profile,
  RestoreReport,
  Settings,
  UpdateCheckReport,
  UpdateStageReport,
  UpdateStatus,
} from "./types";

export const nativeApi: AppApi = {
  ...recordsApi(invoke),
  async pickImportSource(title, extensions) {
    const path = await openFile({ title, filters: [{ name: extensions.join(", ").toUpperCase(), extensions }] });
    return path ? { text: "", path } : null;
  },
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (patch) => invoke<Settings>("update_settings", { patch }),
  listProfiles: () => invoke<Profile[]>("list_profiles"),
  createProfile: (name) => invoke<Profile>("create_profile", { name }),
  setActiveProfile: (profileName) => invoke<Settings>("set_active_profile", { profileName }),
  renameProfile: (oldName, newName) => invoke<Profile>("rename_profile", { oldName, newName }),
  deleteProfile: (profileName) => invoke<Settings>("delete_profile", { profileName }),
  exportPublicJson: (profileName, path, locale) =>
    invoke<void>("export_public_json", { profileName, path, locale }),
  exportCsv: (profileName, path, locale) => invoke<void>("export_csv", { profileName, path, locale }),
  createBackup: (path) => invoke<BackupReport>("create_backup", { path }),
  restoreBackup: (path) => invoke<RestoreReport>("restore_backup", { path }),
  mapsList: () => invoke<MapLocaleList>("maps_list"),
  uiLocaleList: () => invoke<MapLocaleList>("ui_locale_list"),
  systemLocale: () => invoke<string | null>("system_locale"),
  openAboutLink: (target) => invoke<void>("open_about_link", { target }),
  doctorRun: () => invoke<DoctorReport>("doctor_run"),
  updaterStatus: () => invoke<UpdateStatus>("updater_status"),
  updaterCheck: (channel) => invoke<UpdateCheckReport>("updater_check", { channel }),
  updaterDownloadAndStage: (packageInfo) =>
    invoke<UpdateStageReport>("updater_download_and_stage", { package: packageInfo }),
  updaterInstallStaged: (version, relaunch) =>
    invoke<void>("updater_install_staged", { version, relaunch }),
  async loadAssetResolver() {
    const assets = await invoke<[string, string, string][]>("asset_urls");
    const exact = new Map<string, string>();
    const fallback = new Map<string, string>();
    for (const [ref, kind, url] of assets) {
      exact.set(kind + "\0" + ref, url);
      if (!fallback.has(ref)) fallback.set(ref, url);
    }
    // Keep recent resources alive across v-if unmounts without retaining Vue's DOM trees.
    const recent = new Map<string, HTMLImageElement>();
    return (ref, kind, decode) => {
      const url = exact.get(kind + "\0" + ref) ?? fallback.get(ref);
      if (url && !recent.has(url)) {
        const image = new Image();
        image.src = url;
        recent.set(url, image);
        if (decode) {
          void image.decode().catch(() => {
            if (recent.get(url) === image) recent.delete(url);
          });
        }
        if (recent.size > 64) recent.delete(recent.keys().next().value!);
      }
      return url;
    };
  },
  windivertStatus: (checkLoad) => invoke("windivert_status", { checkLoad }),
  windivertInstall: () => invoke("windivert_install"),
  requestAdminCaptureStart: (profileName, locale, mode, options) =>
    invoke<boolean>("request_admin_capture_start", { profileName, locale, mode, options }),
  takePendingAdminCapture: () => invoke<PendingAdminCapture | null>("take_pending_admin_capture"),
  requestAdminDiagnosticStart: (durationSeconds, mode) =>
    invoke<boolean>("request_admin_diagnostic_start", { durationSeconds, mode }),
  takePendingAdminDiagnostic: () => invoke<PendingAdminDiagnostic | null>("take_pending_admin_diagnostic"),
  captureStart: (profileName, locale, mode, options) => invoke<CaptureStatus>("capture_start", { profileName, locale, mode, options }),
  captureStatus: (sessionId) => invoke<CaptureStatus>("capture_status", { sessionId }),
  captureStop: (sessionId) => invoke<CaptureStatus>("capture_stop", { sessionId }),
  diagnosticStart: (durationSeconds, mode) => invoke<DiagnosticStatus>("diagnostic_start", { durationSeconds, mode }),
  diagnosticStatus: (sessionId) => invoke<DiagnosticStatus>("diagnostic_status", { sessionId }),
  diagnosticCancel: (sessionId) => invoke<DiagnosticStatus>("diagnostic_cancel", { sessionId }),
};
