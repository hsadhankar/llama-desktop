import { getStatus, getSettings, saveSettings, onServerLog } from "./api";
import type { Profile, Settings, ServerStatus } from "./api";

// ---- toasts ----

export interface Toast {
  id: number;
  kind: "info" | "error" | "success";
  text: string;
}

let nextId = 1;

export const toasts = $state<Toast[]>([]);

export function toast(text: string, kind: Toast["kind"] = "info") {
  const id = nextId++;
  toasts.push({ id, kind, text });
  setTimeout(() => {
    const i = toasts.findIndex((t) => t.id === id);
    if (i >= 0) toasts.splice(i, 1);
  }, 5000);
}

export async function toastError(e: unknown) {
  toast(typeof e === "string" ? e : String(e), "error");
}

// ---- settings (shared, persisted) ----

export const settings = $state<Settings>({
  models_dir: "",
  runtime_mode: "managed",
  custom_binary: "",
  profiles: [],
  autostart_profile: "",
});

function applySettings(next: Settings) {
  settings.models_dir = next.models_dir;
  settings.runtime_mode = next.runtime_mode;
  settings.custom_binary = next.custom_binary;
  settings.profiles = next.profiles;
  settings.autostart_profile = next.autostart_profile;
}

export async function loadSettings() {
  applySettings(await getSettings());
}

export async function persistSettings(next: Settings) {
  applySettings(next);
  try {
    await saveSettings(next);
  } catch (e) {
    toastError(e);
  }
}

// ---- profiles ----

export function upsertProfile(p: Profile) {
  const list = settings.profiles.filter((x) => x.name !== p.name);
  list.push(p);
  list.sort((a, b) => a.name.localeCompare(b.name));
  persistSettings({ ...settings, profiles: list });
}

export function removeProfile(name: string) {
  persistSettings({
    ...settings,
    profiles: settings.profiles.filter((p) => p.name !== name),
    autostart_profile:
      settings.autostart_profile === name ? "" : settings.autostart_profile,
  });
}

// ---- server config draft (shared, survives page navigation) ----

export function blankProfile(): Profile {
  return {
    name: "",
    model: "",
    port: 8080,
    ctx_size: 4096,
    gpu_layers: -1,
    threads: 0,
    extra_args: "",
  };
}

export const draftProfile = $state<Profile>(blankProfile());

export function resetProfileDraft() {
  Object.assign(draftProfile, blankProfile());
}

export function loadProfileDraft(name: string) {
  const p = settings.profiles.find((x) => x.name === name);
  Object.assign(draftProfile, p ? { ...p } : blankProfile());
}

// ---- server status (polled) ----

export const serverStatus = $state<ServerStatus>({
  running: false,
  command_line: null,
  pid: null,
});

export async function refreshStatus() {
  try {
    const s = await getStatus();
    serverStatus.running = s.running;
    serverStatus.command_line = s.command_line;
    serverStatus.pid = s.pid;
  } catch {
    // app just started, backend may not be ready
  }
}

let polling = false;
export function startStatusPolling() {
  if (polling) return;
  polling = true;
  refreshStatus();
  setInterval(refreshStatus, 3000);
}

// ---- server logs (shared, capped) ----

export const serverLogs = $state<string[]>([]);
let logsWired = false;

export function startLogCapture() {
  if (logsWired) return;
  logsWired = true;
  onServerLog((line) => {
    serverLogs.push(line);
    if (serverLogs.length > 500) serverLogs.splice(0, serverLogs.length - 500);
  });
}

export function clearLogs() {
  serverLogs.splice(0, serverLogs.length);
}