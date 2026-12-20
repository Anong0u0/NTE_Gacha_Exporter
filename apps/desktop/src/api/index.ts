import { nativeApi } from "./native";
import type { AppApi } from "./types";

export const api: AppApi = import.meta.env.DEV && !window.ipc
  ? (await import("./mock")).mockApi
  : nativeApi;
