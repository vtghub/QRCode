import { createAdapter } from "./adapters/index.js";
import { loadSettings, subscribeSettings } from "./settings-store.js";

const TEMPLATE = document.createElement("template");
TEMPLATE.innerHTML = `
<style>
  :host {
    --lac-bg: var(--local-ai-bg, #f9fafb);
    --lac-fg: var(--local-ai-fg, #1a1a1a);
    --lac-muted: var(--local-ai-muted, #6b7280);
    --lac-accent: var(--local-ai-accent, #2563eb);
    --lac-accent-fg: var(--local-ai-accent-fg, #ffffff);
    --lac-border: var(--local-ai-border, #d1d5db);
    --lac-error-bg: var(--local-ai-error-bg, #fef2f2);
    --lac-error: var(--local-ai-error, #b91c1c);
    display: block;
    font-family: inherit;
    color: var(--lac-fg);
  }
  h3 { font-size: 0.95rem; margin: 0 0 0.35rem; }
  .hint { color: var(--lac-muted); font-size: 0.85rem; margin: 0 0 0.5rem; }
  .log {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    max-height: 20rem;
    overflow-y: auto;
    margin: 0.5rem 0;
  }
  .log:empty { display: none; }
  .msg {
    padding: 0.5rem 0.75rem;
    border-radius: 8px;
    font-size: 0.88rem;
    line-height: 1.45;
    max-width: 90%;
    white-space: pre-wrap;
  }
  .msg.user { align-self: flex-end; background: var(--lac-accent); color: var(--lac-accent-fg); }
  .msg.assistant { align-self: flex-start; background: var(--lac-bg); border: 1px solid var(--lac-border); }
  .msg.pending { color: var(--lac-muted); font-style: italic; }
  .row { display: flex; gap: 0.5rem; }
  .row input {
    flex: 1;
    box-sizing: border-box;
    padding: 0.5rem;
    border: 1px solid var(--lac-border);
    border-radius: 6px;
    background: var(--lac-bg);
    color: var(--lac-fg);
    font-family: inherit;
    font-size: 1rem;
  }
  .row input:disabled { opacity: 0.6; cursor: not-allowed; }
  button {
    padding: 0.5rem 1rem;
    border: 1px solid var(--lac-accent);
    border-radius: 6px;
    background: var(--lac-accent);
    color: var(--lac-accent-fg);
    font-size: 0.95rem;
    cursor: pointer;
  }
  button:disabled { opacity: 0.5; cursor: not-allowed; }
  button.secondary { background: none; color: var(--lac-accent); }
  .error {
    background: var(--lac-error-bg);
    color: var(--lac-error);
    padding: 0.5rem 0.75rem;
    border-radius: 6px;
    font-size: 0.9rem;
    margin-top: 0.5rem;
  }
  .hidden { display: none; }
</style>
<h3 id="label">Ask AI Assistant</h3>
<p id="hint" class="hint hidden"></p>
<div id="log" class="log" aria-live="polite"></div>
<div class="row">
  <input id="input" type="text" disabled placeholder="Configure a model to enable…">
  <button id="send" type="button" disabled>Ask</button>
  <button id="clear" type="button" class="secondary" disabled>Clear chat</button>
</div>
<div id="error" class="error hidden"></div>
`;

/**
 * `<local-ai-chat group="default" label="Ask AI Assistant" hint="...">`
 *
 * A self-contained streaming chat widget. Reads its `group`'s settings from
 * `settings-store.js` (written by a matching `<local-ai-settings>`).
 *
 * Host integration point: set `.getContext = () => string` on the element
 * instance -- it's called fresh before *every* question is sent, so the
 * host doesn't need to explicitly reset anything when its own state
 * changes; the widget's conversation history simply persists and each new
 * question is answered against whatever context the host currently
 * returns. Call `.clearHistory()` to drop the conversation explicitly (the
 * built-in "Clear chat" button does the same).
 *
 * Dispatches bubbling, composed `local-ai-chat:reply` /
 * `local-ai-chat:error` events after each attempt.
 */
export class LocalAiChat extends HTMLElement {
  static get observedAttributes() {
    return ["label", "hint"];
  }

  constructor() {
    super();
    this._shadow = this.attachShadow({ mode: "open" });
    this._shadow.appendChild(TEMPLATE.content.cloneNode(true));
    this._settings = null;
    this._history = [];
    this._unsubscribe = null;
    this.getContext = null;
  }

  connectedCallback() {
    const label = this.getAttribute("label");
    if (label) this._el("label").textContent = label;
    const hint = this.getAttribute("hint");
    if (hint) this._setHint(hint);

    const group = this.getAttribute("group") || "default";
    this._applySettings(loadSettings(group));
    this._unsubscribe = subscribeSettings(group, (settings) => this._applySettings(settings));

    this._el("send").addEventListener("click", () => this._send());
    this._el("input").addEventListener("keydown", (e) => {
      if (e.key === "Enter") this._send();
    });
    this._el("clear").addEventListener("click", () => this.clearHistory());
  }

  disconnectedCallback() {
    if (this._unsubscribe) this._unsubscribe();
  }

  attributeChangedCallback(name, _old, value) {
    if (!this._shadow || value == null) return;
    if (name === "label") this._el("label").textContent = value;
    if (name === "hint") this._setHint(value);
  }

  _el(id) {
    return this._shadow.getElementById(id);
  }

  _setHint(text) {
    const hintEl = this._el("hint");
    hintEl.textContent = text;
    hintEl.classList.remove("hidden");
  }

  /** Public API: drop the current conversation (settings are untouched). */
  clearHistory() {
    this._history = [];
    this._el("log").innerHTML = "";
    this._hideError();
  }

  _hideError() {
    const el = this._el("error");
    el.hidden = true;
    el.textContent = "";
  }

  _showError(message) {
    const el = this._el("error");
    el.hidden = false;
    el.textContent = message;
  }

  _appendBubble(role, text) {
    const div = document.createElement("div");
    div.className = `msg ${role}`;
    div.textContent = text;
    const log = this._el("log");
    log.appendChild(div);
    log.scrollTop = log.scrollHeight;
    return div;
  }

  _applySettings(settings) {
    this._settings = settings;
    const enabled = !!(settings && settings.backend && settings.endpoint && settings.model);
    this._el("input").disabled = !enabled;
    this._el("send").disabled = !enabled;
    this._el("clear").disabled = !enabled;
    this._el("input").placeholder = enabled ? "Ask a question…" : "Configure a model above to enable…";
  }

  async _send() {
    const input = this._el("input");
    const send = this._el("send");
    const question = input.value.trim();
    if (!question || !this._settings) return;

    this._hideError();
    input.value = "";
    input.disabled = true;
    send.disabled = true;
    this._appendBubble("user", question);
    const replyBubble = this._appendBubble("assistant pending", "Thinking…");

    const context = typeof this.getContext === "function" ? this.getContext() || "" : "";
    const messages = [{ role: "system", content: context }, ...this._history, { role: "user", content: question }];

    try {
      const adapter = createAdapter(this._settings.backend, this._settings);
      let full = "";
      for await (const delta of adapter.streamChat(messages)) {
        full += delta;
        replyBubble.classList.remove("pending");
        replyBubble.textContent = full;
        this._el("log").scrollTop = this._el("log").scrollHeight;
      }
      if (full.length === 0) throw new Error("Empty reply from the model.");
      replyBubble.classList.remove("pending");
      replyBubble.textContent = full;
      this._history.push({ role: "user", content: question }, { role: "assistant", content: full });
      this.dispatchEvent(
        new CustomEvent("local-ai-chat:reply", { bubbles: true, composed: true, detail: { question, reply: full } }),
      );
    } catch (err) {
      replyBubble.remove();
      this._showError(`${err.message || err} -- check your endpoint/model settings and that the server is running.`);
      this.dispatchEvent(
        new CustomEvent("local-ai-chat:error", { bubbles: true, composed: true, detail: { error: err } }),
      );
    } finally {
      const enabled = !!(this._settings && this._settings.backend && this._settings.endpoint && this._settings.model);
      input.disabled = !enabled;
      send.disabled = !enabled;
      if (enabled) input.focus();
    }
  }
}

customElements.define("local-ai-chat", LocalAiChat);
