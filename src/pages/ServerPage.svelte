<script lang="ts">
  import {
    startServer,
    stopServer,
    getLogTail,
    detectServers,
    getServerDetails,
    openUrl,
    listLocalModels,
  } from "../lib/api";
  import type { DetectedServer, ServerDetails, LocalModel } from "../lib/api";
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
    draftProfile as profile,
    loadProfileDraft,
    resetProfileDraft,
  } from "../lib/stores.svelte";

  let busy = $state(false);
  let showAdvanced = $state(false);
  let autoscroll = $state(true);

  // ---- downloaded models for the model picker ----
  let localModels = $state<LocalModel[]>([]);
  listLocalModels()
    .then((m) => (localModels = m))
    .catch(() => {});

  // ---- external servers already running outside the app ----
  let detected = $state<DetectedServer[]>([]);
  let detecting = $state(false);
  let openDetails = $state<number | null>(null);
  let details = $state<ServerDetails | null>(null);
  let detailsLoading = $state(false);

  async function refreshDetect() {
    detecting = true;
    try {
      detected = await detectServers();
      if (openDetails !== null && !detected.some((s) => s.port === openDetails)) {
        openDetails = null;
        details = null;
      }
    } catch (e) {
      toastError(e);
    } finally {
      detecting = false;
    }
  }

  async function toggleDetails(port: number) {
    if (openDetails === port) {
      openDetails = null;
      details = null;
      return;
    }
    openDetails = port;
    details = null;
    detailsLoading = true;
    try {
      details = await getServerDetails(port);
    } catch (e) {
      toastError(e);
    } finally {
      detailsLoading = false;
    }
  }

  refreshDetect();

  const savedNames = () => settings.profiles.map((p) => p.name);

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

  async function openExternal(port: number) {
    try {
      await openUrl(`http://localhost:${port}`);
    } catch (e) {
      toastError(e);
    }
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

  {#if detected.length > 0}
    <div class="card">
      <div class="card-title row-between">
        <span>Other llama-server instances detected</span>
        <button class="btn secondary small" onclick={refreshDetect} disabled={detecting}>
          {#if detecting}<span class="spinner"></span>{:else}Rescan{/if}
        </button>
      </div>
      {#each detected as s (s.port)}
        <div class="detected-row">
          <div class="detected">
            <div class="detected-info">
              <span class="badge green">port {s.port}</span>
              {#if s.build_info}<span class="badge accent">build {s.build_info}</span>{/if}
              {#if s.model_alias && s.model_alias !== "none"}
                <span class="detected-model">{s.model_alias}</span>
              {:else if s.model_path && s.model_path !== "none"}
                <span class="detected-model">{s.model_path.split("/").pop()}</span>
              {/if}
              {#if s.models.length > 0}
                <span class="tiny">
                  models: {s.models.map((m) => `${m.id}${m.status ? ` (${m.status})` : ""}`).join(", ")}
                </span>
              {/if}
            </div>
            <div class="row">
              <button class="btn secondary small" onclick={() => toggleDetails(s.port)}>
                {openDetails === s.port ? "Hide details" : "Details"}
              </button>
              <button class="btn secondary small" onclick={() => openExternal(s.port)}>Open Web UI</button>
            </div>
          </div>
          {#if openDetails === s.port}
            <div class="details-panel">
              {#if detailsLoading}
                <p class="tiny"><span class="spinner"></span> Loading...</p>
              {:else if details}
                {#if details.pid}
                  <div class="detail-block">
                    <div class="detail-key">Process (PID {details.pid})</div>
                    <pre class="detail-value">{details.command_line || "unknown"}</pre>
                  </div>
                {/if}
                {#if details.config.length > 0}
                  <div class="detail-block">
                    <div class="detail-key">Configuration (/props)</div>
                    <table class="config-table">
                      <tbody>
                        {#each details.config as c (c.key)}
                          <tr>
                            <td class="cfg-key">{c.key}</td>
                            <td class="cfg-val">{c.value}</td>
                          </tr>
                        {/each}
                      </tbody>
                    </table>
                  </div>
                {/if}
                {#if details.log_tail}
                  <div class="detail-block">
                    <div class="detail-key">Log tail {details.log_source ? `(${details.log_source})` : ""}</div>
                    <pre class="detail-value logs-mini">{details.log_tail}</pre>
                  </div>
                {:else}
                  <p class="tiny dim">
                    No log available: the server writes its output to a terminal or pipe this app cannot read.
                  </p>
                {/if}
              {:else}
                <p class="tiny dim">Could not load details.</p>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  <div class="grid">
    <div class="card">
      <div class="card-title">Configuration</div>

      <div class="row">
        <label class="field grow">
          <span>Configuration</span>
          <select
            onchange={(e) => {
              const v = (e.currentTarget as HTMLSelectElement).value;
              if (v) loadProfileDraft(v);
              else resetProfileDraft();
            }}
          >
            <option value="" selected={profile.name === ""}>+ New configuration</option>
            {#each savedNames() as n (n)}
              <option value={n} selected={profile.name === n}>{n}</option>
            {/each}
          </select>
        </label>
        {#if settings.profiles.length > 0}
          <button class="btn secondary small" onclick={save}>Save</button>
          <button
            class="btn danger small"
            onclick={() => {
              removeProfile(profile.name);
              resetProfileDraft();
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
        <select bind:value={profile.model}>
          {#if profile.model && !localModels.some((m) => m.paths[0] === profile.model)}
            <option value={profile.model}>Custom: {profile.model.split("/").pop()}</option>
          {/if}
          <option value="">Choose a downloaded model...</option>
          {#each localModels as m (m.paths[0])}
            <option value={m.paths[0]}>
              {m.name}{m.parts > 1 ? ` (${m.parts} parts)` : ""} &mdash; {formatSize(m.size_bytes)}
            </option>
          {/each}
        </select>
        <small>Pick from models you downloaded on the Models tab.</small>
      </label>

      <label class="field">
        <span>Model path</span>
        <input bind:value={profile.model} placeholder="/path/to/model.gguf" />
        <small>Optional: paste a path to any GGUF file instead.</small>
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
  .grow { flex: 1; min-width: 0; }

  /* number inputs have a wide intrinsic size; let them shrink to the field width */
  .row3 .field input { width: 100%; min-width: 0; }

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

  .detected {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    padding: 0.5rem 0.25rem;
    flex-wrap: wrap;
  }

  .detected-row + .detected-row { border-top: 1px solid var(--border); }

  .detected-row { padding: 0.25rem 0; }

  .details-panel {
    margin: 0.25rem 0.25rem 0.75rem;
    padding: 0.75rem;
    background: var(--bg-soft);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    display: grid;
    gap: 0.75rem;
  }

  .detail-block { display: grid; gap: 0.35rem; min-width: 0; }

  .detail-key {
    font-size: 0.75rem;
    font-weight: 650;
    color: var(--text-dim);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .detail-value {
    margin: 0;
    font-size: 0.78rem;
    color: #b8c0d0;
    white-space: pre-wrap;
    word-break: break-all;
    font-family: "JetBrains Mono", "Fira Code", monospace;
  }

  .logs-mini {
    max-height: 12rem;
    overflow: auto;
    background: #0a0c10;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0.5rem;
  }

  .config-table {
    border-collapse: collapse;
    font-size: 0.8rem;
    width: 100%;
  }

  .config-table td {
    padding: 0.2rem 0.5rem 0.2rem 0;
    vertical-align: top;
    border-bottom: 1px solid var(--border);
  }

  .config-table tr:last-child td { border-bottom: none; }

  .cfg-key {
    color: var(--text-dim);
    white-space: nowrap;
    width: 1%;
    font-family: "JetBrains Mono", "Fira Code", monospace;
  }

  .cfg-val { word-break: break-all; font-family: "JetBrains Mono", "Fira Code", monospace; }

  .dim { opacity: 0.7; }

  .detected-info {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
    min-width: 0;
  }

  .detected-model { font-weight: 600; font-size: 0.9rem; word-break: break-all; }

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