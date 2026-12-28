<script lang="ts">
  import { getLatestRelease, getCurrentRuntime, installRelease } from "../lib/api";
  import type { CurrentRuntime } from "../lib/api";
  import { toast, toastError } from "../lib/stores.svelte";

  let current = $state<CurrentRuntime | null>(null);
  let latest = $state<{ tag: string; assets: string[] } | null>(null);
  let installing = $state(false);
  let loading = $state(true);
  let latestError = $state<string | null>(null);

  async function refresh() {
    loading = true;
    try {
      current = await getCurrentRuntime();
    } catch (e) {
      toastError(e);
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

  async function install() {
    if (!latest) return;
    installing = true;
    try {
      await installRelease(latest.tag);
      toast(`Installed ${latest.tag}`, "success");
      await refresh();
    } catch (e) {
      toastError(e);
    } finally {
      installing = false;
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
        {#if needsUpdate()}
          <button class="btn" onclick={install} disabled={installing}>
            {#if installing}<span class="spinner"></span> Installing...{:else}Install {latest.tag}{/if}
          </button>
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
</style>