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
  paths: string[];
  name: string;
  dir: string;
  parts: number;
  size_bytes: number;
}

export interface ExternalModel {
  id: string;
  status: string | null;
}

export interface DetectedServer {
  port: number;
  build_info: string | null;
  model_path: string | null;
  model_alias: string | null;
  models: ExternalModel[];
}

export interface ConfigEntry {
  key: string;
  value: string;
}

export interface ServerDetails {
  port: number;
  pid: number | null;
  command_line: string | null;
  config: ConfigEntry[];
  log_tail: string | null;
  log_source: string | null;
}

// ---- commands ----

export const getStatus = () => invoke<ServerStatus>("get_status");
export const startServer = (profile: Profile) =>
  invoke<void>("start_server", { profile });
export const stopServer = () => invoke<void>("stop_server");
export const getLogTail = (lines = 200) =>
  invoke<string[]>("get_log_tail", { lines });
export const detectServers = () => invoke<DetectedServer[]>("detect_servers");
export const getServerDetails = (port: number) =>
  invoke<ServerDetails>("get_server_details", { port });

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
  installed_backend: string | null;
  is_custom: boolean;
}

export interface GpuInfo {
  backend: string;
  description: string | null;
}

export const getLatestRelease = () =>
  invoke<{ tag: string; assets: string[] }>("get_latest_release");
export const getCurrentRuntime = () =>
  invoke<CurrentRuntime>("get_current_runtime");
export const installRelease = (tag: string, backend?: string) =>
  invoke<void>("install_release", { tag, backend });
export const detectGpu = () => invoke<GpuInfo>("detect_gpu");

export interface Settings {
  models_dir: string;
  runtime_mode: "managed" | "custom";
  custom_binary: string;
  profiles: Profile[];
  /** Name of a profile whose server starts automatically on app launch. */
  autostart_profile: string;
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

export function onInstallProgress(cb: (p: { done: number; total: number }) => void) {
  return listen("runtime-install-progress", (e) =>
    cb(e.payload as { done: number; total: number })
  );
}

export function onServerLog(cb: (line: string) => void) {
  return listen<string>("server-log", (e) => cb(e.payload));
}
