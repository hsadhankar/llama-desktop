<script lang="ts">
  import { serverStatus, settings } from "../lib/stores.svelte";

  interface ChatMessage {
    role: "user" | "assistant";
    content: string;
  }

  // ---- connection ----

  function defaultBase(): string {
    // managed server: parse its port from the command line
    const m = serverStatus.command_line?.match(/--port[= ](\d+)/);
    if (serverStatus.running && m) return `http://127.0.0.1:${m[1]}`;
    // otherwise fall back to the first saved profile's port
    if (settings.profiles.length > 0)
      return `http://127.0.0.1:${settings.profiles[0].port}`;
    return "http://127.0.0.1:8080";
  }

  let base = $state(defaultBase());
  let baseTouched = $state(false);

  // follow the running server until the user edits the field by hand
  $effect(() => {
    if (!baseTouched) base = defaultBase();
  });

  function checkServer() {
    baseTouched = true;
  }

  // ---- conversation ----

  let messages = $state<ChatMessage[]>([]);
  let input = $state("");
  let streaming = $state(false);
  let error = $state<string | null>(null);
  let controller: AbortController | null = null;

  let listEl = $state<HTMLElement | null>(null);

  function scrollToEnd() {
    // wait for the DOM to catch up with the state update
    requestAnimationFrame(() => {
      if (listEl) listEl.scrollTop = listEl.scrollHeight;
    });
  }

  function clearChat() {
    if (streaming) controller?.abort();
    messages = [];
    error = null;
  }

  async function send() {
    const text = input.trim();
    if (!text || streaming) return;
    input = "";
    error = null;

    messages.push({ role: "user", content: text });
    messages.push({ role: "assistant", content: "" });
    const reply = messages[messages.length - 1];
    streaming = true;
    scrollToEnd();

    controller = new AbortController();
    try {
      const res = await fetch(`${base.replace(/\/$/, "")}/v1/chat/completions`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          messages: messages
            .slice(0, -1) // exclude the empty assistant bubble
            .map((m) => ({ role: m.role, content: m.content })),
          stream: true,
        }),
        signal: controller.signal,
      });

      if (!res.ok) {
        const body = await res.text().catch(() => "");
        throw new Error(`HTTP ${res.status}${body ? `: ${body.slice(0, 200)}` : ""}`);
      }
      if (!res.body) throw new Error("empty response body");

      const reader = res.body.getReader();
      const decoder = new TextDecoder();
      let buf = "";
      let done = false;
      while (!done) {
        const { value, done: streamDone } = await reader.read();
        done = streamDone;
        if (value) {
          buf += decoder.decode(value, { stream: true });
          let idx: number;
          while ((idx = buf.indexOf("\n")) >= 0) {
            const line = buf.slice(0, idx).trim();
            buf = buf.slice(idx + 1);
            if (!line.startsWith("data:")) continue;
            const data = line.slice(5).trim();
            if (data === "[DONE]") {
              done = true;
              break;
            }
            try {
              const json = JSON.parse(data);
              const delta = json.choices?.[0]?.delta?.content;
              if (delta) {
                reply.content += delta;
                scrollToEnd();
              }
            } catch {
              // ignore malformed keep-alive lines
            }
          }
        }
      }
      if (reply.content === "") reply.content = "(empty response)";
    } catch (e) {
      if ((e as Error).name === "AbortError") {
        // user pressed stop; keep whatever was streamed so far
        if (reply.content === "") reply.content = "(stopped)";
      } else {
        error = typeof e === "string" ? e : String(e);
        if (reply.content === "") {
          messages.pop(); // drop the empty assistant bubble
          messages.pop(); // and the user message we couldn't deliver
          input = text; // put the prompt back in the box
        }
        // otherwise keep the partial response visible alongside the error
      }
    } finally {
      streaming = false;
      controller = null;
      scrollToEnd();
    }
  }

  function stop() {
    controller?.abort();
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      send();
    }
  }
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h2>Chat</h2>
      <p>Test the server's OpenAI-compatible API directly.</p>
    </div>
    <button class="btn secondary small" onclick={clearChat} disabled={messages.length === 0 && !error}>
      Clear
    </button>
  </header>

  <div class="conn card">
    <label class="field grow">
      <span>Server URL</span>
      <input bind:value={base} oninput={checkServer} placeholder="http://127.0.0.1:8080" />
    </label>
    {#if serverStatus.running}
      <span class="badge green">Managed server running</span>
    {:else}
      <span class="badge yellow">No managed server running</span>
    {/if}
  </div>

  <div class="chat card">
    <div class="messages" bind:this={listEl}>
      {#if messages.length === 0}
        <div class="empty">
          <div class="big">💬</div>
          <div>Start the server, then send a message to test it.</div>
        </div>
      {:else}
        {#each messages as m, i (i)}
          <div class={["msg", m.role]}>
            <div class="who">{m.role === "user" ? "You" : "Assistant"}</div>
            <div class="bubble">
              {m.content}
              {#if streaming && i === messages.length - 1 && m.role === "assistant" && m.content === ""}
                <span class="spinner"></span>
              {/if}
            </div>
          </div>
        {/each}
      {/if}
    </div>

    {#if error}
      <div class="error">{error}</div>
    {/if}

    <div class="composer">
      <textarea
        bind:value={input}
        onkeydown={onKeydown}
        rows="2"
        placeholder="Type a message… (Enter to send, Shift+Enter for a new line)"
        disabled={streaming}
      ></textarea>
      {#if streaming}
        <button class="btn danger" onclick={stop}>Stop</button>
      {:else}
        <button class="btn" onclick={send} disabled={!input.trim()}>Send</button>
      {/if}
    </div>
  </div>
</section>

<style>
  /* main has 1.75rem top+bottom padding; fill the rest so the chat scrolls internally */
  .page { display: grid; gap: 1.25rem; height: calc(100vh - 3.5rem); grid-template-rows: auto auto 1fr; }
  .page-head { display: flex; justify-content: space-between; align-items: flex-start; }

  .conn { display: flex; gap: 1rem; align-items: flex-end; }
  .grow { flex: 1; }

  .chat {
    display: grid;
    grid-template-rows: 1fr auto auto;
    min-height: 0;
    padding: 0;
    overflow: hidden;
  }

  .messages {
    overflow-y: auto;
    padding: 1.25rem;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }

  .msg { display: grid; gap: 0.25rem; max-width: 85%; }
  .msg.user { align-self: flex-end; justify-items: end; }
  .msg.assistant { align-self: flex-start; }

  .who {
    font-size: 0.72rem;
    font-weight: 650;
    color: var(--text-dim);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .bubble {
    padding: 0.65rem 0.9rem;
    border-radius: var(--radius);
    font-size: 0.92rem;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .msg.user .bubble {
    background: var(--accent);
    color: #fff;
    border-bottom-right-radius: 4px;
  }

  .msg.assistant .bubble {
    background: var(--bg-soft);
    border: 1px solid var(--border);
    border-bottom-left-radius: 4px;
  }

  .error {
    margin: 0 1.25rem 0.75rem;
    padding: 0.6rem 0.9rem;
    border-radius: var(--radius-sm);
    background: var(--red-soft);
    border: 1px solid var(--red);
    color: var(--red);
    font-size: 0.85rem;
  }

  .composer {
    display: flex;
    gap: 0.75rem;
    align-items: flex-end;
    padding: 0.9rem 1.25rem 1.25rem;
    border-top: 1px solid var(--border);
  }

  .composer textarea {
    flex: 1;
    resize: none;
  }
</style>