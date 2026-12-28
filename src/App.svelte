<script lang="ts">
  import "./app.css";
  import ServerPage from "./pages/ServerPage.svelte";
  import ModelsPage from "./pages/ModelsPage.svelte";
  import RuntimePage from "./pages/RuntimePage.svelte";
  import SettingsPage from "./pages/SettingsPage.svelte";
  import ChatPage from "./pages/ChatPage.svelte";
  import { loadSettings, startStatusPolling, startLogCapture, serverStatus, toasts } from "./lib/stores.svelte";

  type Tab = "server" | "models" | "runtime" | "chat" | "settings";
  let active = $state<Tab>("server");

  // collapsed by default, persisted across restarts
  let collapsed = $state(localStorage.getItem("sidebar-collapsed") !== "0");

  function toggleCollapsed() {
    collapsed = !collapsed;
    localStorage.setItem("sidebar-collapsed", collapsed ? "1" : "0");
  }

  loadSettings();
  startStatusPolling();
  startLogCapture();

  const tabs: { id: Tab; label: string; icon: string }[] = [
    { id: "server", label: "Server", icon: "play" },
    { id: "models", label: "Models", icon: "cube" },
    { id: "runtime", label: "llama.cpp", icon: "gear" },
    { id: "chat", label: "Chat", icon: "chat" },
    { id: "settings", label: "Settings", icon: "sliders" },
  ];
</script>

<svelte:head>
  <title>llama-desktop</title>
</svelte:head>

<div class={["shell", collapsed ? "collapsed" : ""]}>
  <nav class="sidebar">
    <button class="brand" onclick={toggleCollapsed} title={collapsed ? "Expand sidebar" : "Collapse sidebar"}>
      <div class="logo">L</div>
      {#if !collapsed}
        <div class="brand-text">
          <div class="brand-name">llama-desktop</div>
          <div class="brand-sub">llama.cpp manager</div>
        </div>
      {/if}
    </button>

    <div class="nav">
      {#each tabs as t (t.id)}
        <button
          class={["nav-btn", active === t.id ? "active" : "", collapsed ? "icon-only" : ""]}
          onclick={() => (active = t.id)}
          title={t.label}
        >
          <span class="icon-wrap">
            {#if t.icon === "play"}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3" /></svg>
            {:else if t.icon === "cube"}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z" /><polyline points="3.27 6.96 12 12.01 20.73 6.96" /><line x1="12" y1="22.08" x2="12" y2="12" /></svg>
            {:else if t.icon === "gear"}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" /><circle cx="12" cy="12" r="3" /></svg>
            {:else if t.icon === "chat"}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" /></svg>
            {:else}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="21" x2="14" y1="4" y2="4" /><line x1="10" x2="3" y1="4" y2="4" /><line x1="21" x2="12" y1="12" y2="12" /><line x1="8" x2="3" y1="12" y2="12" /><line x1="21" x2="16" y1="20" y2="20" /><line x1="12" x2="3" y1="20" y2="20" /><line x1="14" x2="14" y1="2" y2="6" /><line x1="8" x2="8" y1="10" y2="14" /><line x1="16" x2="16" y1="18" y2="22" /></svg>
            {/if}
            {#if t.id === "server" && serverStatus.running}
              <span class="dot on"></span>
            {/if}
          </span>
          {#if !collapsed}
            <span class="nav-label">{t.label}</span>
          {/if}
        </button>
      {/each}
    </div>

    <div class={["footer-status", collapsed ? "icon-only" : ""]}>
      {#if collapsed}
        <span class={["status-dot", serverStatus.running ? "on" : "off"]} title={serverStatus.running ? "Server running" : "Server stopped"}></span>
      {:else if serverStatus.running}
        <span class="pill green">Server running</span>
      {:else}
        <span class="pill dim">Server stopped</span>
      {/if}
    </div>

    <button class="collapse-btn" onclick={toggleCollapsed} title={collapsed ? "Expand" : "Collapse"}>
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class={collapsed ? "" : "flip"}><polyline points="15 18 9 12 15 6" /></svg>
    </button>
  </nav>

  <main>
    {#if active === "server"}<ServerPage />{:else if active === "models"}<ModelsPage />{:else if active === "runtime"}<RuntimePage />{:else if active === "chat"}<ChatPage />{:else}<SettingsPage />{/if}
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
    transition: grid-template-columns 0.18s ease;
  }

  .shell.collapsed {
    grid-template-columns: 64px 1fr;
  }

  .sidebar {
    display: flex;
    flex-direction: column;
    background: var(--bg-soft);
    border-right: 1px solid var(--border);
    padding: 1rem 0.75rem;
    gap: 1.25rem;
    overflow: hidden;
  }

  .shell.collapsed .sidebar {
    padding: 1rem 0.5rem;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.2rem;
    border: none;
    background: transparent;
    color: inherit;
    font-family: inherit;
    cursor: pointer;
    border-radius: var(--radius-sm);
    text-align: left;
    width: 100%;
  }

  .brand:hover {
    background: var(--card);
  }

  .shell.collapsed .brand {
    justify-content: center;
  }

  .logo {
    width: 38px;
    height: 38px;
    min-width: 38px;
    border-radius: 10px;
    background: linear-gradient(135deg, var(--accent), #b06cff);
    color: #fff;
    font-weight: 800;
    font-size: 1.2rem;
    display: grid;
    place-items: center;
  }

  .brand-text {
    white-space: nowrap;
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
    width: 100%;
  }

  .nav-btn.icon-only {
    justify-content: center;
    padding: 0.6rem 0;
  }

  .nav-btn:hover {
    background: var(--card);
    color: var(--text);
  }

  .nav-btn.active {
    background: var(--accent-soft);
    color: var(--accent-hover);
  }

  .icon-wrap {
    position: relative;
    display: inline-flex;
  }

  .icon-wrap svg {
    width: 20px;
    height: 20px;
  }

  .dot {
    position: absolute;
    top: -3px;
    right: -5px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--green);
    box-shadow: 0 0 6px var(--green);
  }

  .nav-label {
    white-space: nowrap;
  }

  .footer-status {
    padding: 0 0.2rem;
  }

  .footer-status.icon-only {
    display: flex;
    justify-content: center;
  }

  .status-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    display: inline-block;
  }

  .status-dot.on {
    background: var(--green);
    box-shadow: 0 0 6px var(--green);
  }

  .status-dot.off {
    background: var(--text-dim);
    opacity: 0.5;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.35rem 0.75rem;
    border-radius: 999px;
    font-size: 0.78rem;
    font-weight: 600;
    white-space: nowrap;
  }

  .pill.green {
    background: var(--green-soft);
    color: var(--green);
  }

  .pill.dim {
    background: var(--card);
    color: var(--text-dim);
  }

  .collapse-btn {
    border: none;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    padding: 0.4rem;
    border-radius: var(--radius-sm);
    display: flex;
    justify-content: center;
  }

  .collapse-btn:hover {
    background: var(--card);
    color: var(--text);
  }

  .collapse-btn svg {
    width: 16px;
    height: 16px;
    transition: transform 0.18s ease;
  }

  .collapse-btn svg.flip {
    transform: rotate(180deg);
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