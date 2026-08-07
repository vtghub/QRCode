import { OllamaAdapter } from "./ollama.js";
import { OpenAiCompatibleAdapter } from "./openai-compatible.js";

/** @param {"ollama"|"openai-compatible"} backend */
export function createAdapter(backend, opts) {
  switch (backend) {
    case "ollama":
      return new OllamaAdapter(opts);
    case "openai-compatible":
      return new OpenAiCompatibleAdapter(opts);
    default:
      throw new Error(`Unknown backend "${backend}" (expected "ollama" or "openai-compatible")`);
  }
}

export { OllamaAdapter, OpenAiCompatibleAdapter };
