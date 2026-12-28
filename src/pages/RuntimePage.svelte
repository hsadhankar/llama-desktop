<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { getLatestRelease, getCurrentRuntime, installRelease, detectGpu, onInstallProgress } from "../lib/api";
  import type { CurrentRuntime, GpuInfo } from "../lib/api";
  import { toast, toastError } from "../lib/stores.svelte";

  let current = $state<CurrentRuntime | null>(null);
  let latest = $state<{ tag: string; assets: string[] } | null>(null);
  let gpu = $state<GpuInfo | null>(null);
  let backendChoice = $state("auto");
  let installing = $state(false);
  let progress = $state<{ done: number; total: number } | null>(null);
  let loading = $state(true);
  let latestError = $state<string | null>(null);
  let unlisten: (() => void) | null = null;

  onMount(() => {
    onInstallProgress((p) => {
      if (p.done >= p.total && p.total > 0) {
        progress = null;
      } else {
        progress = { done: p.done, total: p.total };
      }
    }).then((fn) => (unlisten = fn));
    return () => unlisten?.();
  });

  onDestroy(() => unlisten?.());

  const BACKEND_LABELS: Record<string, string> = {
    auto: "Auto (detected)",
    cpu: "CPU only",
    cuda: "NVIDIA CUDA",
    vulkan: "Vulkan (AMD / universal)",
    sycl: "Intel SYCL (Arc)",
    rocm: "AMD ROCm",
    openvino: "Intel OpenVINO",
  };

  function formatSize(bytes: number) {
    if (!bytes) return "";
    const units = ["B", "KB", "MB", "GB"];
    let v = bytes;
    let i = 0;
    while (v >= 1024 && i < units.length - 1) {
      v /= 1024;
      i++;
    }
    return `${v.toFixed(i ? 1 : 0)} ${units[i]}`;
  }

  const effectiveBackend = () =>
    backendChoice === "auto" ? (gpu?.backend ?? "cpu") : backendChoice;

  async function refresh() {
    loading = true;
    try {
      current = await getCurrentRuntime();
    } catch (e) {
      toastError(e);
    }
    try {
      gpu = await detectGpu();
    } catch {
      // non-fatal, fall back to manual choice
    }
    try {
      latest = await getLatestRelease();
      latestError = null;
    } catch (e) {
      latestError = typeof e === "string" ? e : String(e);
    } finally {
      loading = false;
    }
  }

  refresh();

  const needsUpdate = () => latest && current && !current.is_custom && current.installed_tag !== latest.tag;
  const upToDate = () => latest && current && !current.is_custom && current.installed_tag === latest.tag;

  const actionLabel = () => {
    if (!latest) return "";
    if (!current?.installed_tag) return `Install latest (${latest.tag})`;
    if (needsUpdate()) return `Update to ${latest.tag}`;
    return `Reinstall ${latest.tag}`;
  };

  async function install() {
    if (!latest) return;
    installing = true;
    progress = null;
    try {
      await installRelease(latest.tag, effectiveBackend());
      toast(`Installed ${latest.tag} (${effectiveBackend()} build)`, "success");
      await refresh();
    } catch (e) {
      toastError(e);
    } finally {
      installing = false;
      progress = null;
    }
  }
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h2>llama.cpp runtime</h2>
      <p>Install and update the llama-server binary used by this app.</p>
    </div>
    <button class="btn secondary small" onclick={refresh} disabled={loading}>
      {#if loading}<span class="spinner"></span>{:else}Refresh{/if}
    </button>
  </header>

  <div class="grid">
    <div class="card">
      <div class="card-title">Installed</div>

      {#if current?.is_custom}
        <span class="badge yellow">Using your custom binary</span>
        <p class="tiny">You set a custom binary in Settings. Updates are handled by your own build; this app will not replace it.</p>
      {:else if current?.path}
        <div class="row">
          <span class="badge green">Installed</span>
          {#if current.installed_tag}
            <span class="badge accent">{current.installed_tag}</span>
          {/if}
          {#if current.installed_backend}
            <span class="badge">{current.installed_backend} build</span>
          {/if}
        </div>
        <p class="path">{current.path}</p>
      {:else}
        <span class="badge red">Not installed</span>
        <p class="tiny">No llama-server found yet. Install the latest release, or set a custom binary in Settings.</p>
      {/if}

      {#if current?.version}
        <p class="tiny mono">{current.version}</p>
      {/if}
    </div>

    <div class="card">
      <div class="card-title">GPU</div>

      {#if gpu && gpu.description}
        <div class="row">
          <span class="badge accent">{gpu.backend}</span>
        </div>
        <p class="tiny">{gpu.description}</p>
      {:else}
        <p class="tiny">No supported GPU detected. The CPU build will be used.</p>
      {/if}
    </div>

    <div class="card">
      <div class="card-title">Latest release</div>

      {#if latestError}
        <span class="badge red">Could not check</span>
        <p class="tiny">{latestError}</p>
      {:else if latest}
        <div class="row">
          <span class="badge accent">{latest.tag}</span>
          {#if upToDate()}
            <span class="badge green">Up to date</span>
          {:else if needsUpdate()}
            <span class="badge yellow">Update available</span>
          {/if}
        </div>
        {#if current?.is_custom}
          <p class="tiny">You use a custom binary, so this app will not install its own runtime.</p>
        {:else}
          <label class="tiny" for="backend-select">Build type</label>
          <select id="backend-select" bind:value={backendChoice} disabled={installing}>
            {#each Object.keys(BACKEND_LABELS) as key (key)}
              <option value={key}>{BACKEND_LABELS[key]}</option>
            {/each}
          </select>
          <button class="btn" onclick={install} disabled={installing}>
            {#if installing}<span class="spinner"></span> {progress ? `Downloading ${formatSize(progress.done)} of ${formatSize(progress.total)}...` : "Installing..."}{:else}{actionLabel()}{/if}
          </button>
          {#if installing && progress && progress.total > 0}
            <div class="progress-track">
              <div class="progress-fill" style="width: {Math.round((progress.done / progress.total) * 100)}%"></div>
            </div>
          {/if}
          <p class="tiny">Downloads the official prebuilt release and installs it into this app's runtime folder.</p>
        {/if}
      {:else if loading}
        <div class="row"><span class="spinner"></span> Checking latest release...</div>
      {/if}
    </div>
  </div>
</section>

<style>
  .page { display: grid; gap: 1.25rem; max-width: 900px; }
  .page-head { display: flex; justify-content: space-between; align-items: flex-start; }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 1.25rem; align-items: start; }
  @media (max-width: 800px) { .grid { grid-template-columns: 1fr; } }

  .card-title { font-weight: 650; font-size: 1rem; margin-bottom: 0.75rem; }
  .row { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin-bottom: 0.5rem; }
  .tiny { font-size: 0.8rem; }
  .path { font-size: 0.8rem; color: var(--text-dim); word-break: break-all; }
  .mono { font-family: "JetBrains Mono", monospace; font-size: 0.72rem; }
  .btn { margin-top: 0.25rem; }
  .progress-track { margin: 0.35rem 0; }
  label.tiny { display: block; margin: 0.25rem 0 0.25rem; color: var(--text-dim); }
  select {
    width: 100%;
    margin-bottom: 0.5rem;
    background: var(--bg-soft);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.45rem 0.6rem;
    font: inherit;
    font-size: 0.85rem;
  }
</style>