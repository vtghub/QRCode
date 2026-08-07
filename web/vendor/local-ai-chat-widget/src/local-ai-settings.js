import { createAdapter } from "./adapters/index.js";
import { loadSettings, saveSettings } from "./settings-store.js";

const DEFAULT_ENDPOINTS = {
  ollama: "http://localhost:11434",
  "openai-compatible": "",
};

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
    --lac-error: var(--local-ai-error, #b91c1c);
    display: block;
    font-family: inherit;
    color: var(--lac-fg);
  }
  details {
    border: 1px solid var(--lac-border);
    border-radius: 8px;
    padding: 0.25rem 1rem 1rem;
    background: var(--lac-bg);
  }
  summary { cursor: pointer; font-weight: 600; padding: 0.75rem 0; }
  label { display: block; font-weight: 600; font-size: 0.9rem; margin-top: 0.5rem; }
  input, select {
    width: 100%;
    box-sizing: border-box;
    padding: 0.5rem;
    border: 1px solid var(--lac-border);
    border-radius: 6px;
    background: var(--lac-bg);
    color: var(--lac-fg);
    font-family: inherit;
    font-size: 1rem;
    margin-top: 0.25rem;
  }
  button {
    margin-top: 0.5rem;
    padding: 0.5rem 1rem;
    border: 1px solid var(--lac-accent);
    border-radius: 6px;
    background: var(--lac-accent);
    color: var(--lac-accent-fg);
    font-size: 0.95rem;
    cursor: pointer;
  }
  .status { font-size: 0.85rem; margin-top: 0.5rem; color: var(--lac-muted); }
  .status.ok { color: #059669; }
  .status.err { color: var(--lac-error); }
  .hidden { display: none; }
</style>
<details>
  <summary>AI Assistant settings</summary>
  <div>
    <label>Backend
      <select id="backend">
        <option value="ollama">Ollama</option>
        <option value="openai-compatible">OpenAI-compatible</option>
      </select>
    </label>
    <label>Endpoint
      <input id="endpoint" type="text" placeholder="http://localhost:11434">
    </label>
    <label>Model
      <input id="model" type="text" list="models" placeholder="e.g. llama3.2">
      <datalist id="models"></datalist>
    </label>
    <label id="api-key-label" class="hidden">API key (optional)
      <input id="api-key" type="password">
    </label>
    <button id="check" type="button">Check connection</button>
    <div id="status" class="status"></div>
  </div>
</details>
`;

/**
 * `<local-ai-settings group="default" backend="ollama" endpoint="...">`
 *
 * A self-contained settings panel (backend/endpoint/model/API key + a
 * "Check connection" button) for one or more `<local-ai-chat>` elements
 * sharing the same `group`. Persists to localStorage and broadcasts live
 * updates via `settings-store.js` -- see that module's doc comment.
 */
export class LocalAiSettings extends HTMLElement {
  constructor() {
    super();
    this._shadow = this.attachShadow({ mode: "open" });
    this._shadow.appendChild(TEMPLATE.content.cloneNode(true));
  }

  connectedCallback() {
    const group = this.getAttribute("group") || "default";
    const stored = loadSettings(group);
    const backend = stored?.backend || this.getAttribute("backend") || "ollama";
    const endpoint = stored?.endpoint || this.getAttribute("endpoint") || DEFAULT_ENDPOINTS[backend] || "";
    const model = stored?.model || this.getAttribute("model") || "";
    const apiKey = stored?.apiKey || "";

    this._el("backend").value = backend;
    this._el("endpoint").value = endpoint;
    this._el("model").value = model;
    this._el("api-key").value = apiKey;
    this._updateApiKeyVisibility();

    const persist = () => saveSettings(group, this._currentSettings());

    this._el("backend").addEventListener("change", () => {
      this._updateApiKeyVisibility();
      // Swap in that backend's default endpoint only if the field is empty
      // or still holding a *default* value -- never clobber something the
      // user deliberately typed.
      const endpointInput = this._el("endpoint");
      if (!endpointInput.value || Object.values(DEFAULT_ENDPOINTS).includes(endpointInput.value)) {
        endpointInput.value = DEFAULT_ENDPOINTS[this._el("backend").value] || "";
      }
      persist();
    });
    this._el("endpoint").addEventListener("change", persist);
    this._el("model").addEventListener("change", persist);
    this._el("api-key").addEventListener("change", persist);
    this._el("check").addEventListener("click", () => this._checkConnection());

    // Broadcast once on connect so any <local-ai-chat> already on the page
    // picks up the (possibly stored) settings immediately.
    persist();
  }

  _el(id) {
    return this._shadow.getElementById(id);
  }

  _updateApiKeyVisibility() {
    const isOpenAiCompatible = this._el("backend").value === "openai-compatible";
    this._el("api-key-label").classList.toggle("hidden", !isOpenAiCompatible);
  }

  _currentSettings() {
    return {
      backend: this._el("backend").value,
      endpoint: this._el("endpoint").value.trim().replace(/\/$/, ""),
      model: this._el("model").value.trim(),
      apiKey: this._el("api-key").value.trim(),
    };
  }

  async _checkConnection() {
    const statusEl = this._el("status");
    const settings = this._currentSettings();
    statusEl.className = "status";
    statusEl.textContent = "Checking…";
    try {
      const adapter = createAdapter(settings.backend, settings);
      const models = await adapter.listModels();
      const datalist = this._el("models");
      datalist.textContent = "";
      for (const m of models) {
        const opt = document.createElement("option");
        opt.value = m;
        datalist.appendChild(opt);
      }
      statusEl.className = "status ok";
      statusEl.textContent =
        models.length > 0 ? `Connected -- ${models.length} model(s) available.` : "Connected, but no models found.";
    } catch (err) {
      statusEl.className = "status err";
      statusEl.textContent = `Couldn't reach ${settings.endpoint || "(no endpoint set)"}: ${err.message}.`;
    }
  }
}

customElements.define("local-ai-settings", LocalAiSettings);
