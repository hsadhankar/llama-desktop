<script lang="ts">
  import { pickFile } from "../lib/api";
  import { settings, persistSettings, toast, toastError } from "../lib/stores.svelte";

  let modelsDir = $state(settings.models_dir);
  let mode = $state<"managed" | "custom">(settings.runtime_mode);
  let customBinary = $state(settings.custom_binary);
  let autostart = $state(settings.autostart_profile);
  let saving = $state(false);

  $effect(() => {
    // keep inputs in sync when settings load asynchronously
    modelsDir = settings.models_dir;
    mode = settings.runtime_mode;
    customBinary = settings.custom_binary;
    autostart = settings.autostart_profile;
  });

  async function browse() {
    try {
      const path = await pickFile();
      if (path) customBinary = path;
    } catch (e) {
      toastError(e);
    }
  }

  async function save() {
    saving = true;
    try {
      await persistSettings({
        ...settings,
        models_dir: modelsDir.trim(),
        runtime_mode: mode,
        custom_binary: customBinary.trim(),
        autostart_profile: autostart,
      });
      toast("Settings saved", "success");
    } catch (e) {
      toastError(e);
    } finally {
      saving = false;
    }
  }
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h2>Settings</h2>
      <p>Where models are stored and which llama-server binary to use.</p>
    </div>
  </header>

  <div class="card">
    <div class="card-title">Model storage</div>
    <label class="field">
      <span>Models folder</span>
      <input bind:value={modelsDir} placeholder="~/.config/llama-desktop/models" />
      <small>Leave empty to use the default folder. GGUF files in subfolders are found automatically.</small>
    </label>
  </div>

  <div class="card">
    <div class="card-title">llama-server binary</div>

    <div class="modes">
      <button class={["mode", mode === "managed" ? "on" : ""]} onclick={() => (mode = "managed")}>
        <span class="mode-title">Managed by this app</span>
        <span class="mode-sub">Download official releases on the llama.cpp tab. Recommended.</span>
      </button>
      <button class={["mode", mode === "custom" ? "on" : ""]} onclick={() => (mode = "custom")}>
        <span class="mode-title">My own binary</span>
        <span class="mode-sub">Use a llama-server you built or installed yourself.</span>
      </button>
    </div>

    {#if mode === "custom"}
      <label class="field">
        <span>Path to llama-server</span>
        <div class="browse-row">
          <input class="grow" bind:value={customBinary} placeholder="/path/to/llama-server" />
          <button class="btn secondary small" onclick={browse}>Browse...</button>
        </div>
        <small>Must exist and be executable.</small>
      </label>
    {/if}
  </div>

  <div class="card">
    <div class="card-title">On launch</div>
    <label class="field">
      <span>Start server automatically</span>
      <select bind:value={autostart}>
        <option value="">Don't start a server</option>
        {#each settings.profiles as p (p.name)}
          <option value={p.name}>{p.name}</option>
        {/each}
      </select>
      <small>Pick a server profile to start automatically when the app opens. Takes effect next launch.</small>
    </label>
  </div>

  <button class="btn save" onclick={save} disabled={saving}>
    {#if saving}<span class="spinner"></span>{:else}Save settings{/if}
  </button>
</section>

<style>
  .page { display: grid; gap: 1.25rem; max-width: 760px; }
  .page-head { display: flex; justify-content: space-between; align-items: flex-start; }

  .card-title { font-weight: 650; font-size: 1rem; margin-bottom: 0.9rem; }

  .modes { display: grid; grid-template-columns: 1fr 1fr; gap: 0.75rem; margin-bottom: 0.9rem; }
  @media (max-width: 700px) { .modes { grid-template-columns: 1fr; } }

  .mode {
    display: grid;
    gap: 0.3rem;
    text-align: left;
    padding: 0.9rem 1rem;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text);
    cursor: pointer;
    font-family: inherit;
    transition: border-color 0.15s, background 0.15s;
  }

  .mode:hover { background: var(--card-hover); }

  .mode.on {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .mode-title { font-weight: 650; font-size: 0.92rem; }

  .mode-sub { font-size: 0.8rem; color: var(--text-dim); }

  .browse-row { display: flex; gap: 0.6rem; }
  .grow { flex: 1; }

  .save { justify-self: start; }
</style>