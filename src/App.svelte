<script lang="ts">
  import "./app.css";
  import ServerPage from "./pages/ServerPage.svelte";
  import ModelsPage from "./pages/ModelsPage.svelte";
  import RuntimePage from "./pages/RuntimePage.svelte";
  import SettingsPage from "./pages/SettingsPage.svelte";
  import { loadSettings, startStatusPolling, startLogCapture, serverStatus, toasts } from "./lib/stores.svelte";

  type Tab = "server" | "models" | "runtime" | "settings";
  let active = $state<Tab>("server");

  loadSettings();
  startStatusPolling();
  startLogCapture();

  const tabs: { id: Tab; label: string; icon: string }[] = [
    { id: "server", label: "Server", icon: "play" },
    { id: "models", label: "Models", icon: "cube" },
    { id: "runtime", label: "llama.cpp", icon: "gear" },
    { id: "settings", label: "Settings", icon: "sliders" },
  ];
</script>

<div class="shell">
  <nav class="sidebar">
    <div class="brand">
      <div class="logo">L</div>
      <div>
        <div class="brand-name">llama-desktop</div>
        <div class="brand-sub">llama.cpp manager</div>
      </div>
    </div>

    <div class="nav">
      {#each tabs as t (t.id)}
        <button class={["nav-btn", active === t.id ? "active" : ""]} onclick={() => (active = t.id)}>
          <span class={["dot", serverStatus.running && t.id === "server" ? "on" : ""]}></span>
          {t.label}
        </button>
      {/each}
    </div>

    <div class="footer-status">
      {#if serverStatus.running}
        <span class="pill green">Server running</span>
      {:else}
        <span class="pill dim">Server stopped</span>
      {/if}
    </div>
  </nav>

  <main>
    {#if active === "server"}<ServerPage />{:else if active === "models"}<ModelsPage />{:else if active === "runtime"}<RuntimePage />{:else}<SettingsPage />{/if}
  </main>
</div>

<div class="toasts">
  {#each toasts as t (t.id)}
    <div class="toast {t.kind}">{t.text}</div>
  {/each}
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 220px 1fr;
    height: 100vh;
  }

  .sidebar {
    display: flex;
    flex-direction: column;
    background: var(--bg-soft);
    border-right: 1px solid var(--border);
    padding: 1.25rem 0.9rem;
    gap: 1.5rem;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0 0.4rem;
  }

  .logo {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: linear-gradient(135deg, var(--accent), #b06cff);
    color: #fff;
    font-weight: 800;
    font-size: 1.2rem;
    display: grid;
    place-items: center;
  }

  .brand-name {
    font-weight: 700;
    font-size: 0.95rem;
  }

  .brand-sub {
    font-size: 0.72rem;
    color: var(--text-dim);
  }

  .nav {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    flex: 1;
  }

  .nav-btn {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 0.8rem;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    font-size: 0.92rem;
    font-weight: 550;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition: background 0.15s, color 0.15s;
  }

  .nav-btn:hover {
    background: var(--card);
    color: var(--text);
  }

  .nav-btn.active {
    background: var(--accent-soft);
    color: var(--accent-hover);
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: transparent;
  }

  .dot.on {
    background: var(--green);
    box-shadow: 0 0 6px var(--green);
  }

  .footer-status {
    padding: 0 0.4rem;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.35rem 0.75rem;
    border-radius: 999px;
    font-size: 0.78rem;
    font-weight: 600;
  }

  .pill.green {
    background: var(--green-soft);
    color: var(--green);
  }

  .pill.dim {
    background: var(--card);
    color: var(--text-dim);
  }

  main {
    overflow: auto;
    padding: 1.75rem 2rem;
  }

  .toasts {
    position: fixed;
    bottom: 1.25rem;
    right: 1.25rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    z-index: 100;
  }

  .toast {
    padding: 0.7rem 1.1rem;
    border-radius: var(--radius-sm);
    background: var(--card);
    border: 1px solid var(--border);
    box-shadow: var(--shadow);
    font-size: 0.88rem;
    max-width: 26rem;
    animation: slide-in 0.2s ease;
  }

  .toast.error {
    border-color: var(--red);
  }

  .toast.success {
    border-color: var(--green);
  }

  @keyframes slide-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
</style>