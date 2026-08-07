/** Any OpenAI-chat-completions-compatible endpoint: Ollama's own OpenAI
 * shim, LM Studio, vLLM, llama.cpp's server, text-generation-webui, or a
 * hosted API with an API key. Streams via Server-Sent Events: `data:
 * {...}\n\n` lines, ending with `data: [DONE]`. */
export class OpenAiCompatibleAdapter {
  constructor({ endpoint, model, apiKey }) {
    this.endpoint = endpoint.replace(/\/$/, "");
    this.model = model;
    this.apiKey = apiKey;
  }

  #authHeaders() {
    return this.apiKey ? { Authorization: `Bearer ${this.apiKey}` } : {};
  }

  async listModels() {
    const res = await fetch(`${this.endpoint}/v1/models`, { headers: this.#authHeaders() });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    return (data.data || []).map((m) => m.id);
  }

  /** Yields text deltas as they stream in; the caller accumulates. */
  async *streamChat(messages) {
    const res = await fetch(`${this.endpoint}/v1/chat/completions`, {
      method: "POST",
      headers: { "Content-Type": "application/json", ...this.#authHeaders() },
      body: JSON.stringify({ model: this.model, messages, stream: true }),
    });
    if (!res.ok) {
      const body = await res.text().catch(() => "");
      throw new Error(`Server returned HTTP ${res.status}${body ? `: ${body}` : ""}`);
    }
    if (!res.body) {
      throw new Error("This browser doesn't support streaming fetch responses.");
    }

    const reader = res.body.getReader();
    const decoder = new TextDecoder();
    let buffer = "";

    function* parseLine(line) {
      const trimmed = line.trim();
      if (!trimmed.startsWith("data:")) return;
      const payload = trimmed.slice(5).trim();
      if (payload === "[DONE]" || payload === "") return;
      let parsed;
      try {
        parsed = JSON.parse(payload);
      } catch {
        return; // ignore malformed/partial SSE frames
      }
      const delta = parsed.choices && parsed.choices[0] && parsed.choices[0].delta;
      if (delta && typeof delta.content === "string" && delta.content.length > 0) {
        yield delta.content;
      }
    }

    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      buffer += decoder.decode(value, { stream: true });
      const lines = buffer.split("\n");
      buffer = lines.pop(); // keep the last (possibly incomplete) line for next read
      for (const line of lines) yield* parseLine(line);
    }
    if (buffer.trim()) yield* parseLine(buffer);
  }
}
