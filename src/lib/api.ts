import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl as tauriOpenUrl } from "@tauri-apps/plugin-opener";

export const openUrl = (url: string) => tauriOpenUrl(url);

// ---- types shared with the Rust backend ----

export interface ServerStatus {
  running: boolean;
  command_line: string | null;
  pid: number | null;
}

export interface Profile {
  name: string;
  model: string;
  port: number;
  ctx_size: number;
  gpu_layers: number;
  threads: number;
  extra_args: string;
}

export interface HfModel {
  id: string;
  downloads: number;
  likes: number;
}

export interface HfFile {
  path: string;
  size: number;
}

export interface LocalModel {
  path: string;
  name: string;
  dir: string;
  size_bytes: number;
}

// ---- commands ----

export const getStatus = () => invoke<ServerStatus>("get_status");
export const startServer = (profile: Profile) =>
  invoke<void>("start_server", { profile });
export const stopServer = () => invoke<void>("stop_server");
export const getLogTail = (lines = 200) =>
  invoke<string[]>("get_log_tail", { lines });

export const searchHf = (query: string) =>
  invoke<HfModel[]>("search_hf", { query });
export const listHfFiles = (repoId: string) =>
  invoke<HfFile[]>("list_hf_files", { repoId });
export const downloadModel = (repoId: string, file: string) =>
  invoke<void>("download_model", { repoId, file });
export const listLocalModels = () => invoke<LocalModel[]>("list_local_models");
export const deleteModel = (path: string) =>
  invoke<void>("delete_model", { path });

export interface CurrentRuntime {
  version: string | null;
  path: string | null;
  installed_tag: string | null;
  is_custom: boolean;
}

export const getLatestRelease = () =>
  invoke<{ tag: string; assets: string[] }>("get_latest_release");
export const getCurrentRuntime = () =>
  invoke<CurrentRuntime>("get_current_runtime");
export const installRelease = (tag: string) =>
  invoke<void>("install_release", { tag });

export interface Settings {
  models_dir: string;
  runtime_mode: "managed" | "custom";
  custom_binary: string;
  profiles: Profile[];
}

export const getSettings = () => invoke<Settings>("get_settings");
export const saveSettings = (settings: Settings) =>
  invoke<void>("save_settings", { settings });
export const pickFile = () => invoke<string | null>("pick_file");

// ---- events from backend ----

export function onDownloadProgress(cb: (p: { file: string; done: number; total: number }) => void) {
  return listen("download-progress", (e) =>
    cb(e.payload as { file: string; done: number; total: number })
  );
}

export function onServerLog(cb: (line: string) => void) {
  return listen<string>("server-log", (e) => cb(e.payload));
}
