import { tauriApi } from "./tauri";
import type { AppApi } from "./types";

export const api: AppApi = import.meta.env.DEV && !window.__TAURI_INTERNALS__
  ? (await import("./mock")).mockApi
  : tauriApi;
