<script lang="ts">
  import { searchHf, listHfFiles, downloadModel, listLocalModels, deleteModel, onDownloadProgress, openUrl } from "../lib/api";
  import type { HfModel, HfFile, LocalModel } from "../lib/api";
  import { settings, toast, toastError } from "../lib/stores.svelte";

  // ---- search ----
  let query = $state("");
  let results = $state<HfModel[]>([]);
  let searching = $state(false);
  let searched = $state(false);

  // ---- file picker ----
  let openRepo = $state<string | null>(null);
  let files = $state<Record<string, HfFile[]>>({});
  let loadingFiles = $state<string | null>(null);

  // ---- downloads ----
  let progress = $state<Record<string, { done: number; total: number }>>({});
  let downloading = $state<Set<string>>(new Set());

  // ---- local ----
  let local = $state<LocalModel[]>([]);
  let confirmDelete = $state<string | null>(null);

  onDownloadProgress((p) => {
    progress = { ...progress, [p.file]: { done: p.done, total: p.total } };
    if (p.total > 0 && p.done >= p.total) {
      const { [p.file]: _, ...rest } = progress;
      progress = rest;
      downloading.delete(p.file);
      downloading = new Set(downloading);
      toast(`Finished ${p.file}`, "success");
      refreshLocal();
    }
  });

  function refreshLocal() {
    listLocalModels().then((l) => {
      local = l;
      updateDownloadedKeys(l);
    }).catch(() => {});
  }

  refreshLocal();

  async function search() {
    const q = query.trim();
    if (!q) {
      clearSearch();
      return;
    }
    searching = true;
    searched = true;
    try {
      results = await searchHf(q);
      if (results.length === 0) toast("No GGUF models found for that search", "info");
    } catch (e) {
      toastError(e);
    } finally {
      searching = false;
    }
  }

  function clearSearch() {
    query = "";
    results = [];
    searched = false;
    openRepo = null;
  }

  // file keys already present in the local models dir
  let downloadedKeys = $state<Set<string>>(new Set());
  function updateDownloadedKeys(list: LocalModel[]) {
    const keys = new Set<string>();
    for (const m of list) {
      for (const p of m.paths) keys.add(p.split("/").pop() || p);
    }
    downloadedKeys = keys;
  }

  async function toggleFiles(repoId: string) {
    if (openRepo === repoId) {
      openRepo = null;
      return;
    }
    openRepo = repoId;
    if (files[repoId]) return;
    loadingFiles = repoId;
    try {
      const all = await listHfFiles(repoId);
      files = {
        ...files,
        [repoId]: all.map((f) => ({ ...f, key: f.path.split("/").pop() || f.path })),
      };
    } catch (e) {
      toastError(e);
    } finally {
      loadingFiles = null;
    }
  }

  async function download(repoId: string, file: string) {
    const key = file.split("/").pop() || file;
    downloading.add(key);
    downloading = new Set(downloading);
    try {
      // returns immediately? no - download_model awaits; run in background
      downloadModel(repoId, file).catch((e) => {
        toastError(e);
        downloading.delete(key);
        downloading = new Set(downloading);
      });
    } catch (e) {
      toastError(e);
      downloading.delete(key);
      downloading = new Set(downloading);
    }
  }

  async function doDelete(m: LocalModel) {
    try {
      // split models: delete every part
      for (const p of m.paths) {
        await deleteModel(p);
      }
      toast(m.parts > 1 ? `Model deleted (${m.parts} parts)` : "Model deleted", "success");
      confirmDelete = null;
      refreshLocal();
    } catch (e) {
      toastError(e);
    }
  }

  function formatSize(bytes: number) {
    if (bytes > 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
    if (bytes > 1e6) return `${(bytes / 1e6).toFixed(0)} MB`;
    return `${(bytes / 1e3).toFixed(0)} KB`;
  }

  function formatNum(n: number) {
    if (n > 1e6) return `${(n / 1e6).toFixed(1)}M`;
    if (n > 1e3) return `${(n / 1e3).toFixed(1)}k`;
    return String(n);
  }
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h2>Models</h2>
      <p>Search Hugging Face for GGUF models, or manage files you already have.</p>
    </div>
  </header>

  <div class="card">
    <div class="search-row">
      <div class="input-wrap grow">
        <input
          placeholder="Search Hugging Face, e.g. Qwen GGUF..."
          bind:value={query}
          onkeydown={(e) => {
            if (e.key === "Enter") search();
            if (query === "" && e.key === "Backspace") clearSearch();
          }}
        />
        {#if query !== ""}
          <button class="clear-btn" onclick={clearSearch} title="Clear search">&#10005;</button>
        {/if}
      </div>
      <button class="btn" onclick={search} disabled={searching}>
        {#if searching}<span class="spinner"></span>{:else}Search{/if}
      </button>
    </div>

    {#if searched && !searching && results.length === 0}
      <p class="tiny">No results. Try a different search term.</p>
    {/if}

    <div class="results">
      {#each results as r (r.id)}
        <div class="result">
          <div class="result-main">
            <button class="repo-link" onclick={() => toggleFiles(r.id)}>{r.id}</button>
            <div class="stats">
              <span class="badge accent">{formatNum(r.downloads)} downloads</span>
              <span class="badge yellow">{formatNum(r.likes)} likes</span>
            </div>
          </div>
          <button class="btn secondary small" onclick={() => toggleFiles(r.id)}>
            {openRepo === r.id ? "Hide files" : "Files"}
          </button>

          {#if openRepo === r.id}
            <div class="files">
              {#if loadingFiles === r.id}
                <div class="empty"><span class="spinner"></span> Loading files...</div>
              {:else if files[r.id]?.length === 0}
                <p class="tiny">No GGUF files found in this repository.</p>
              {:else}
                {#each files[r.id] ?? [] as f}
                  <div class="file-row">
                    <div class="file-info">
                      <span class="file-name">{f.key}</span>
                      <span class="file-size">{formatSize(f.size)}</span>
                    </div>
                    {#if progress[f.key]}
                      <div class="progress-track">
                        <div class="progress-fill" style="width: {Math.round((progress[f.key].done / progress[f.key].total) * 100)}%"></div>
                      </div>
                      <span class="file-size">{formatSize(progress[f.key].done)} / {formatSize(progress[f.key].total)}</span>
                    {:else if downloading.has(f.key)}
                      <span class="badge accent"><span class="spinner"></span> starting...</span>
                    {:else if downloadedKeys.has(f.key)}
                      <span class="badge green">&#10003; downloaded</span>
                      <button class="btn secondary small" onclick={() => download(r.id, f.path)}>Download again</button>
                    {:else}
                      <button class="btn small" onclick={() => download(r.id, f.path)}>Download</button>
                    {/if}
                  </div>
                {/each}
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </div>

  <div class="card">
    <div class="card-title row-between">
      <span>Local models</span>
      <code class="code">{settings.models_dir || "~/.config/llama-desktop/models"}</code>
    </div>

    {#if local.length === 0}
      <div class="empty">
        <div class="big">&#128230;</div>
        No models downloaded yet. Search above, or drop GGUF files into the models folder.
      </div>
    {:else}
      <div class="local-list">
        {#each local as m (m.path)}
          <div class="file-row">
            <div class="file-info">
              <span class="file-name">{m.name}</span>
              {#if m.parts > 1}<span class="badge accent">{m.parts} parts</span>{/if}
              {#if m.dir}<span class="file-size">{m.dir}</span>{/if}
              <span class="file-size">{formatSize(m.size_bytes)}</span>
            </div>
            <div class="row">
              {#if confirmDelete === m.path}
                <span class="tiny">{m.parts > 1 ? `Delete all ${m.parts} parts?` : "Delete this file?"}</span>
                <button class="btn danger small" onclick={() => doDelete(m)}>Yes, delete</button>
                <button class="btn secondary small" onclick={() => (confirmDelete = null)}>Cancel</button>
              {:else}
                <button class="btn danger small" onclick={() => (confirmDelete = m.path)}>Delete</button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</section>

<style>
  .page { display: grid; gap: 1.25rem; max-width: 1100px; }
  .page-head { display: flex; justify-content: space-between; align-items: flex-start; }

  .search-row { display: flex; gap: 0.6rem; }
  .grow { flex: 1; min-width: 0; }

  .input-wrap { position: relative; display: flex; }
  .input-wrap input { width: 100%; padding-right: 2.2rem; }
  .clear-btn {
    position: absolute;
    right: 0.4rem;
    top: 50%;
    transform: translateY(-50%);
    background: none;
    border: none;
    color: var(--text-dim);
    cursor: pointer;
    font-size: 0.9rem;
    padding: 0.2rem 0.4rem;
    border-radius: 4px;
  }
  .clear-btn:hover { color: var(--text); background: var(--border); }

  .card-title { font-weight: 650; font-size: 1rem; }
  .row-between { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1rem; }

  .tiny { font-size: 0.8rem; }

  .results { margin-top: 1rem; display: grid; gap: 0.6rem; }

  .result {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0.75rem 0.9rem;
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.5rem;
    align-items: center;
  }

  .result-main { display: grid; gap: 0.35rem; }

  .repo-link {
    background: none;
    border: none;
    color: var(--text);
    font-size: 0.95rem;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    padding: 0;
  }

  .repo-link:hover { color: var(--accent-hover); }

  .stats { display: flex; gap: 0.4rem; }

  .files {
    grid-column: 1 / -1;
    border-top: 1px solid var(--border);
    margin-top: 0.5rem;
    padding-top: 0.5rem;
    display: grid;
    gap: 0.4rem;
  }

  .file-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    padding: 0.35rem 0.25rem;
    flex-wrap: wrap;
  }

  .file-info { display: flex; gap: 0.75rem; align-items: baseline; flex-wrap: wrap; min-width: 0; }

  .file-name { font-size: 0.88rem; font-weight: 550; word-break: break-all; }

  .file-size { font-size: 0.78rem; color: var(--text-dim); white-space: nowrap; }

  .local-list { display: grid; gap: 0.25rem; }

  .progress-track { flex: 1; min-width: 120px; }
</style>