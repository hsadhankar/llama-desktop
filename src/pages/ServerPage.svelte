<script lang="ts">
  import { startServer, stopServer, getLogTail, openUrl } from "../lib/api";
  import type { Profile } from "../lib/api";
  import {
    serverStatus,
    serverLogs,
    clearLogs,
    settings,
    upsertProfile,
    removeProfile,
    refreshStatus,
    toast,
    toastError,
  } from "../lib/stores.svelte";

  function blankProfile(): Profile {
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

  let profile = $state<Profile>(blankProfile());
  let busy = $state(false);
  let showAdvanced = $state(false);
  let autoscroll = $state(true);

  const savedNames = () => settings.profiles.map((p) => p.name);

  function loadProfile(name: string) {
    const p = settings.profiles.find((x) => x.name === name);
    profile = p ? { ...p } : blankProfile();
  }

  async function save() {
    if (!profile.name.trim()) {
      toast("Give the configuration a name first", "error");
      return;
    }
    upsertProfile({ ...profile, name: profile.name.trim() });
    toast(`Saved "${profile.name.trim()}"`, "success");
  }

  async function start() {
    busy = true;
    try {
      if (!profile.model) {
        toast("Pick a model file first", "error");
        return;
      }
      await startServer(profile);
      toast("Server starting...", "success");
      setTimeout(refreshStatus, 1000);
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    busy = true;
    try {
      await stopServer();
      toast("Server stopped", "success");
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  async function openWebUI() {
    const port = serverStatus.running ? portFromCmd() : profile.port;
    try {
      await openUrl(`http://localhost:${port}`);
    } catch (e) {
      toastError(e);
    }
  }

  function portFromCmd(): number {
    const m = serverStatus.command_line?.match(/--port\s+(\d+)/);
    return m ? parseInt(m[1]) : profile.port;
  }

  function formatSize(bytes: number) {
    if (bytes > 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
    if (bytes > 1e6) return `${(bytes / 1e6).toFixed(0)} MB`;
    return `${(bytes / 1e3).toFixed(0)} KB`;
  }

  getLogTail(500).then((lines) => {
    if (lines.length) {
      serverLogs.splice(0, serverLogs.length, ...lines);
    }
  });

  $effect(() => {
    // keep logbox pinned to the bottom when new lines arrive
    const n = serverLogs.length;
    if (autoscroll) {
      const el = document.getElementById("logbox");
      if (el) el.scrollTop = el.scrollHeight;
    }
    void n;
  });
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h2>llama-server</h2>
      <p>Start a local model server and chat with it in the browser.</p>
    </div>
    {#if serverStatus.running}
      <span class="badge green">Running &middot; PID {serverStatus.pid}</span>
    {:else}
      <span class="badge red">Stopped</span>
    {/if}
  </header>

  <div class="grid">
    <div class="card">
      <div class="card-title">Configuration</div>

      <div class="row">
        <label class="field grow">
          <span>Configuration</span>
          <select onchange={(e) => loadProfile((e.currentTarget as HTMLSelectElement).value)}>
            <option value="">+ New configuration</option>
            {#each savedNames() as n (n)}
              <option value={n}>{n}</option>
            {/each}
          </select>
        </label>
        {#if settings.profiles.length > 0}
          <button class="btn secondary small" onclick={save}>Save</button>
          <button
            class="btn danger small"
            onclick={() => {
              removeProfile(profile.name);
              profile = blankProfile();
            }}
          >
            Delete
          </button>
        {/if}
      </div>

      <label class="field">
        <span>Name</span>
        <input bind:value={profile.name} placeholder="e.g. Qwen on GPU" />
      </label>

      <label class="field">
        <span>Model file</span>
        <input bind:value={profile.model} placeholder="/path/to/model.gguf" />
        <small>Download models on the Models tab, or paste a path to an existing GGUF file.</small>
      </label>

      <div class="row3">
        <label class="field grow">
          <span>Port</span>
          <input type="number" bind:value={profile.port} min={1} max={65535} />
        </label>
        <label class="field grow">
          <span>Context size</span>
          <input type="number" bind:value={profile.ctx_size} min={128} step={1024} />
        </label>
        <label class="field grow">
          <span>GPU layers</span>
          <input type="number" bind:value={profile.gpu_layers} min={-1} />
        </label>
      </div>
      <p class="tiny">GPU layers: -1 puts everything on the GPU; lower this if you run out of VRAM.</p>

      <button class="btn secondary small" onclick={() => (showAdvanced = !showAdvanced)}>
        {showAdvanced ? "Hide advanced options" : "Advanced options"}
      </button>

      {#if showAdvanced}
        <div class="advanced">
          <label class="field">
            <span>Threads (0 = auto)</span>
            <input type="number" bind:value={profile.threads} min={0} />
          </label>
          <label class="field">
            <span>Extra arguments</span>
            <input bind:value={profile.extra_args} placeholder="--flash-attn ..." />
          </label>
        </div>
      {/if}

      <div class="actions">
        {#if serverStatus.running}
          <button class="btn danger" onclick={stop} disabled={busy}>Stop server</button>
          <button class="btn green" onclick={openWebUI}>Open Web UI</button>
        {:else}
          <button class="btn" onclick={start} disabled={busy}>
            {#if busy}<span class="spinner"></span>{/if}
            Start server
          </button>
        {/if}
      </div>
    </div>

    <div class="card log-card">
      <div class="card-title row-between">
        <span>Server log</span>
        <div class="row">
          <label class="check">
            <input type="checkbox" bind:checked={autoscroll} /> follow
          </label>
          <button class="btn secondary small" onclick={clearLogs}>Clear</button>
        </div>
      </div>
      <pre class="logs" id="logbox">{serverLogs.join("\n") || "No logs yet. Start the server to see output here."}</pre>
    </div>
  </div>
</section>

<style>
  .page { display: grid; gap: 1.25rem; max-width: 1100px; }
  .page-head { display: flex; justify-content: space-between; align-items: flex-start; }
  .grid { display: grid; grid-template-columns: minmax(340px, 1fr) minmax(380px, 1.2fr); gap: 1.25rem; align-items: start; }
  @media (max-width: 900px) { .grid { grid-template-columns: 1fr; } }

  .card-title {
    font-weight: 650;
    margin-bottom: 1rem;
    font-size: 1rem;
  }

  .row { display: flex; gap: 0.5rem; align-items: end; }
  .row3 { display: flex; gap: 0.75rem; }
  .grow { flex: 1; }

  .card label.field { margin-bottom: 0.75rem; }

  .tiny { font-size: 0.78rem; margin: -0.4rem 0 0.75rem; }

  .check {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.82rem;
    color: var(--text-dim);
    cursor: pointer;
  }

  .check input { width: auto; }

  .advanced {
    margin: 0.5rem 0;
    padding: 0.75rem;
    border: 1px dashed var(--border);
    border-radius: var(--radius-sm);
  }

  .actions { display: flex; gap: 0.6rem; margin-top: 0.75rem; }

  .row-between { display: flex; justify-content: space-between; align-items: center; }

  .logs {
    height: 26rem;
    overflow: auto;
    background: #0a0c10;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0.75rem;
    font-size: 0.78rem;
    line-height: 1.45;
    color: #b8c0d0;
    white-space: pre-wrap;
    word-break: break-all;
    margin: 0;
    font-family: "JetBrains Mono", "Fira Code", monospace;
  }
</style>