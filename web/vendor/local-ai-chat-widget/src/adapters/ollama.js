/** Ollama's `/api/chat` speaks newline-delimited JSON: one partial-message
 * object per line (`{message: {role, content}, done}`), until a final
 * `done: true` line. No API key. */
export class OllamaAdapter {
  constructor({ endpoint, model }) {
    this.endpoint = endpoint.replace(/\/$/, "");
    this.model = model;
  }

  async listModels() {
    const res = await fetch(`${this.endpoint}/api/tags`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    return (data.models || []).map((m) => m.name);
  }

  /** Yields text deltas as they stream in; the caller accumulates. */
  async *streamChat(messages) {
    const res = await fetch(`${this.endpoint}/api/chat`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ model: this.model, messages, stream: true }),
    });
    if (!res.ok) {
      const body = await res.text().catch(() => "");
      throw new Error(`Ollama returned HTTP ${res.status}${body ? `: ${body}` : ""}`);
    }
    if (!res.body) {
      throw new Error("This browser doesn't support streaming fetch responses.");
    }

    const reader = res.body.getReader();
    const decoder = new TextDecoder();
    let buffer = "";

    function* parseLine(line) {
      if (!line.trim()) return;
      const chunk = JSON.parse(line);
      if (chunk.message && typeof chunk.message.content === "string" && chunk.message.content.length > 0) {
        yield chunk.message.content;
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
