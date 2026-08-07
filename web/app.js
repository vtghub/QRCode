import init, { encode, decode_rgba } from "./pkg/qrcode_wasm.js";

await init();

// ---------------------------------------------------------------------
// Tabs
// ---------------------------------------------------------------------
for (const btn of document.querySelectorAll(".tab-btn")) {
  btn.addEventListener("click", () => {
    for (const b of document.querySelectorAll(".tab-btn")) b.classList.remove("active");
    for (const p of document.querySelectorAll(".tab-panel")) p.classList.remove("active");
    btn.classList.add("active");
    document.getElementById(`tab-${btn.dataset.tab}`).classList.add("active");
  });
}

// ---------------------------------------------------------------------
// Encode
// ---------------------------------------------------------------------
const encodeText = document.getElementById("encode-text");
const encodeLevel = document.getElementById("encode-level");
const encodeError = document.getElementById("encode-error");
const encodeMeta = document.getElementById("encode-meta");
const qrPreview = document.getElementById("qr-preview");
const downloadSvgBtn = document.getElementById("download-svg");
const downloadPngBtn = document.getElementById("download-png");
const encodeTrace = document.getElementById("encode-trace");
const encodeTraceBody = document.getElementById("encode-trace-body");

// ---------------------------------------------------------------------
// Step-by-step trace rendering (shared by encode + decode)
// ---------------------------------------------------------------------
const MODE_CLASS = {
  Numeric: "mode-numeric",
  Alphanumeric: "mode-alphanumeric",
  Byte: "mode-byte",
  Kanji: "mode-kanji",
};

const MODE_EXPLANATION = {
  Numeric: "Numeric mode: packs 3 digits into 10 bits (~3.3 bits/digit) -- the most compact mode, but only usable for pure digit runs (0-9).",
  Alphanumeric: "Alphanumeric mode: packs 2 characters into 11 bits (~5.5 bits/char) from QR's 45-character set (0-9, A-Z, space, and $%*+-./:).",
  Byte: "Byte mode: 1 byte (8 bits) per character -- the fallback mode, used for lowercase letters, punctuation, or anything outside the other modes' charsets.",
  Kanji: "Kanji mode: packs 2 Shift-JIS bytes into 13 bits per character -- the most compact mode for Japanese text.",
};

/** `start`/`end` on a segment are UTF-8 *byte* offsets (matching the Rust
 * side's `&[u8]`), not JS UTF-16 string indices -- re-encode to bytes
 * before slicing so multi-byte characters don't shift the boundaries. */
function segmentText(fullText, start, end) {
  const bytes = new TextEncoder().encode(fullText);
  return new TextDecoder().decode(bytes.slice(start, end));
}

function renderSegmentList(fullText, segments) {
  if (segments.length === 0) return "<p>No segments.</p>";
  const items = segments
    .map((seg) => {
      const preview = segmentText(fullText, seg.start, seg.end);
      const cls = MODE_CLASS[seg.mode] || "mode-byte";
      const charCount = [...preview].length;
      const bitsPerChar = charCount > 0 ? (seg.bitCost / charCount).toFixed(1) : "0";
      const explain = escapeHtml(MODE_EXPLANATION[seg.mode] || "");
      return (
        `<li><span class="mode-badge ${cls}" title="${explain}">${escapeHtml(seg.mode)}</span> ` +
        `<span class="segment-text">${escapeHtml(preview)}</span> ` +
        `<span class="segment-bits">${seg.bitCost} bits (${charCount} chars, ~${bitsPerChar}/char)</span></li>`
      );
    })
    .join("");
  return (
    `<ul class="segment-list">${items}</ul>` +
    `<p class="trace-note">Hover a mode badge for how that mode packs characters. ` +
    `The encoder mixes modes within one symbol whenever it saves bits over using a single mode throughout.</p>`
  );
}

function renderMaskScores(scores, winningMask) {
  const max = Math.max(...scores, 1);
  const rows = scores
    .map((score, i) => {
      const pct = (score / max) * 100;
      const winner = i === winningMask ? " winner" : "";
      return (
        `<div class="mask-row${winner}">` +
        `<span class="mask-label">mask ${i}${i === winningMask ? " ★" : ""}</span>` +
        `<span class="mask-bar-track"><span class="mask-bar" style="width:${pct}%"></span></span>` +
        `<span class="mask-score">${score}</span>` +
        `</div>`
      );
    })
    .join("");
  return `<div class="mask-scores">${rows}</div>`;
}

// ---------------------------------------------------------------------
// AI Assistant (optional, local Ollama only -- no API key, nothing leaves
// the machine). Fully inert until a model name is configured below.
// ---------------------------------------------------------------------
const ollamaEndpointInput = document.getElementById("ollama-endpoint");
const ollamaModelInput = document.getElementById("ollama-model");
const ollamaModelsList = document.getElementById("ollama-models");
const ollamaCheckBtn = document.getElementById("ollama-check");
const ollamaStatus = document.getElementById("ollama-status");

const AI_ENDPOINT_KEY = "qrcode-ai-endpoint";
const AI_MODEL_KEY = "qrcode-ai-model";

ollamaEndpointInput.value = localStorage.getItem(AI_ENDPOINT_KEY) || ollamaEndpointInput.value;
ollamaModelInput.value = localStorage.getItem(AI_MODEL_KEY) || "";

function getAiSettings() {
  return {
    endpoint: ollamaEndpointInput.value.trim().replace(/\/$/, ""),
    model: ollamaModelInput.value.trim(),
  };
}

const aiInputEls = {
  encode: { input: document.getElementById("encode-ai-input"), send: document.getElementById("encode-ai-send") },
  decode: { input: document.getElementById("decode-ai-input"), send: document.getElementById("decode-ai-send") },
};

function updateAiEnabled() {
  const { model } = getAiSettings();
  const enabled = model.length > 0;
  for (const tab of ["encode", "decode"]) {
    aiInputEls[tab].input.disabled = !enabled;
    aiInputEls[tab].send.disabled = !enabled;
    aiInputEls[tab].input.placeholder = enabled
      ? "Ask a question about this result…"
      : "Set a model above to enable…";
  }
}
updateAiEnabled();

ollamaEndpointInput.addEventListener("change", () => {
  localStorage.setItem(AI_ENDPOINT_KEY, ollamaEndpointInput.value);
});
ollamaModelInput.addEventListener("change", () => {
  localStorage.setItem(AI_MODEL_KEY, ollamaModelInput.value);
  updateAiEnabled();
});
ollamaModelInput.addEventListener("input", updateAiEnabled);

ollamaCheckBtn.addEventListener("click", async () => {
  const { endpoint } = getAiSettings();
  ollamaStatus.className = "trace-note";
  ollamaStatus.textContent = "Checking…";
  try {
    const res = await fetch(`${endpoint}/api/tags`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    const models = (data.models || []).map((m) => m.name);
    ollamaModelsList.innerHTML = models.map((m) => `<option value="${escapeHtml(m)}">`).join("");
    ollamaStatus.className = "trace-note ok";
    ollamaStatus.textContent =
      models.length > 0
        ? `Connected -- ${models.length} model(s) available.`
        : "Connected, but no models are pulled yet (try `ollama pull llama3.2`).";
  } catch (err) {
    ollamaStatus.className = "trace-note err";
    ollamaStatus.textContent =
      `Couldn't reach Ollama at ${endpoint}: ${err.message}. ` +
      `Make sure \`ollama serve\` is running and allows requests from this page (see web/README.md).`;
  }
});

const aiChats = {
  encode: { context: "", history: [] },
  decode: { context: "", history: [] },
};
const aiLogEls = {
  encode: document.getElementById("encode-ai-log"),
  decode: document.getElementById("decode-ai-log"),
};
const aiErrorEls = {
  encode: document.getElementById("encode-ai-error"),
  decode: document.getElementById("decode-ai-error"),
};
const aiClearEls = {
  encode: document.getElementById("encode-ai-clear"),
  decode: document.getElementById("decode-ai-clear"),
};

/** Called whenever a fresh encode/decode result lands. Updates the system
 * context for the *next* question but deliberately leaves the existing
 * conversation history/log alone -- re-encoding/re-decoding (e.g. editing
 * the input text) shouldn't wipe an in-progress chat, it should just make
 * follow-up answers reflect the latest result. */
function primeAiContext(tab, context) {
  aiChats[tab].context = context;
  aiClearEls[tab].disabled = false;
}

/** Explicit reset, wired to each tab's "Clear chat" button -- the only way
 * a conversation is dropped now that a re-encode/re-decode no longer does
 * it implicitly. */
function clearAiChat(tab) {
  aiChats[tab].history = [];
  aiLogEls[tab].innerHTML = "";
  hideError(aiErrorEls[tab]);
}

function appendAiBubble(tab, role, text) {
  const div = document.createElement("div");
  div.className = `ai-msg ${role}`;
  div.textContent = text;
  aiLogEls[tab].appendChild(div);
  aiLogEls[tab].scrollTop = aiLogEls[tab].scrollHeight;
  return div;
}

/** Streams a reply from Ollama's `/api/chat` (newline-delimited JSON, one
 * partial-message object per line), calling `onChunk(textSoFar)` as tokens
 * arrive. Returns the final full reply. */
async function askOllama(endpoint, model, context, history, question, onChunk) {
  const messages = [{ role: "system", content: context }, ...history, { role: "user", content: question }];
  const res = await fetch(`${endpoint}/api/chat`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ model, messages, stream: true }),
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
  let full = "";

  function consumeLine(line) {
    if (!line.trim()) return;
    const chunk = JSON.parse(line);
    if (chunk.message && typeof chunk.message.content === "string" && chunk.message.content.length > 0) {
      full += chunk.message.content;
      onChunk(full);
    }
  }

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split("\n");
    buffer = lines.pop(); // keep the last (possibly incomplete) line for next read
    for (const line of lines) consumeLine(line);
  }
  if (buffer.trim()) consumeLine(buffer);

  if (full.length === 0) {
    throw new Error("Ollama returned an empty reply -- is the endpoint really an Ollama server?");
  }
  return full;
}

async function sendAiMessage(tab) {
  const { input, send } = aiInputEls[tab];
  const question = input.value.trim();
  if (!question) return;
  const { endpoint, model } = getAiSettings();

  hideError(aiErrorEls[tab]);
  input.value = "";
  input.disabled = true;
  send.disabled = true;
  appendAiBubble(tab, "user", question);
  const replyBubble = appendAiBubble(tab, "assistant pending", "Thinking…");

  try {
    const chat = aiChats[tab];
    const reply = await askOllama(endpoint, model, chat.context, chat.history, question, (partial) => {
      replyBubble.classList.remove("pending");
      replyBubble.textContent = partial;
      aiLogEls[tab].scrollTop = aiLogEls[tab].scrollHeight;
    });
    replyBubble.classList.remove("pending");
    replyBubble.textContent = reply;
    chat.history.push({ role: "user", content: question }, { role: "assistant", content: reply });
  } catch (err) {
    replyBubble.remove();
    showError(
      aiErrorEls[tab],
      `${err.message || err} -- check Ollama is running at ${endpoint} and the model "${model}" is pulled.`,
    );
  } finally {
    input.disabled = false;
    send.disabled = false;
    input.focus();
  }
}

for (const tab of ["encode", "decode"]) {
  const { input, send } = aiInputEls[tab];
  send.addEventListener("click", () => sendAiMessage(tab));
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") sendAiMessage(tab);
  });
  aiClearEls[tab].addEventListener("click", () => clearAiChat(tab));
}

/** Plain-text summary of an encode result for the AI Assistant's system
 * prompt -- mirrors what the trace panel itself shows. */
function buildEncodeContext(text, result) {
  const segs = result.segments
    .map((s) => `- ${s.mode}: "${segmentText(text, s.start, s.end)}" (${s.bitCost} bits)`)
    .join("\n");
  const scores = Array.from(result.maskScores)
    .map((s, i) => `mask ${i}: ${s}${i === result.mask ? " (chosen)" : ""}`)
    .join(", ");
  return (
    `You are helping explain a QR code encode result from a from-scratch Rust implementation of ISO/IEC 18004. ` +
    `Answer questions about this specific result using the data below; be concise.\n\n` +
    `Input text: "${text}"\n` +
    `Error correction level: ${encodeLevel.value}\n` +
    `Version: ${result.version} (${result.size}x${result.size} modules)\n` +
    `Chosen mask: ${result.mask}\n` +
    `Segments:\n${segs}\n` +
    `Data bits used: ${result.usedDataBits} of ${result.capacityBits} capacity\n` +
    `EC blocks: ${result.numEcBlocks}, each with ${result.ecCodewordsPerBlock} EC codewords\n` +
    `Mask penalty scores (lower is better): ${scores}`
  );
}

function renderEncodeTrace(text, result) {
  const usedPct = Math.min(100, (result.usedDataBits / result.capacityBits) * 100);
  const blockLens = Array.from(result.dataCodewordsPerBlock);
  const blocksSummary = blockLens
    .map((len, i) => `#${i + 1}: ${len}+${result.ecCodewordsPerBlock}`)
    .join(", ");
  const scores = Array.from(result.maskScores);
  const bestScore = scores[result.mask];
  const worstScore = Math.max(...scores);
  const savedPct = worstScore > 0 ? (((worstScore - bestScore) / worstScore) * 100).toFixed(0) : "0";

  encodeTraceBody.innerHTML =
    `<h3>1. Segmentation</h3>` +
    `<p class="trace-note explain">Your text is split into runs, and the cheapest available mode is chosen for each run ` +
    `(Numeric &lt; Alphanumeric &lt; Byte in bits-per-character, but each only covers certain characters -- see below). ` +
    `Mixing modes mid-symbol is normal and often saves real space.</p>` +
    renderSegmentList(text, result.segments) +
    `<h3>2. Capacity</h3>` +
    `<p class="trace-note explain">Each QR version (1-40) has a fixed data-bit capacity at a given error-correction level. ` +
    `The encoder auto-selects the <strong>smallest</strong> version whose capacity fits your segmented bit cost plus a small terminator/padding overhead -- ` +
    `that's why longer text or a higher EC level can jump you to a larger, higher-module-count symbol.</p>` +
    `<div class="capacity-bar-track"><div class="capacity-bar" style="width:${usedPct}%"></div></div>` +
    `<p class="trace-note">${result.usedDataBits} of ${result.capacityBits} data bits used (${usedPct.toFixed(1)}%) at Version ${result.version}.</p>` +
    `<h3>3. Error-correction block layout</h3>` +
    `<p class="trace-note explain">Data codewords are split into one or more Reed-Solomon blocks, each with its own error-correction codewords appended. ` +
    `More/smaller blocks (larger versions) let damage in one region of the symbol be repaired independently of the rest.</p>` +
    `<p class="trace-note">${result.numEcBlocks} block(s), each with ${result.ecCodewordsPerBlock} EC codewords &mdash; data codewords per block: ${escapeHtml(blocksSummary)}</p>` +
    `<h3>4. Mask selection (all 8 candidates)</h3>` +
    `<p class="trace-note explain">XOR-ing the data with a mask pattern before drawing it breaks up long runs, repeating stripes, and finder-pattern look-alikes that could ` +
    `confuse a scanner. All 8 spec-defined masks are tried and penalty-scored (spec &sect;7.8.3: long runs, 2&times;2 blocks, finder-like patterns, dark/light imbalance -- lower is better); ` +
    `the winner here scores ${savedPct}% lower than the worst candidate.</p>` +
    renderMaskScores(scores, result.mask);
  encodeTrace.hidden = false;
  primeAiContext("encode", buildEncodeContext(text, result));
}

function hideEncodeTrace() {
  encodeTrace.hidden = true;
  encodeTraceBody.innerHTML = "";
}

let currentSvg = null;

function showError(el, message) {
  el.textContent = message;
  el.hidden = false;
}

function hideError(el) {
  el.hidden = true;
  el.textContent = "";
}

function runEncode() {
  const text = encodeText.value;
  hideError(encodeError);

  if (text.length === 0) {
    qrPreview.innerHTML = "";
    encodeMeta.hidden = true;
    currentSvg = null;
    downloadSvgBtn.disabled = true;
    downloadPngBtn.disabled = true;
    hideEncodeTrace();
    return;
  }

  try {
    const result = encode(text, encodeLevel.value);
    currentSvg = result.svg;
    qrPreview.innerHTML = result.svg;
    encodeMeta.innerHTML = `<strong>Version ${result.version}</strong> &middot; ${result.size}&times;${result.size} modules &middot; mask ${result.mask}`;
    encodeMeta.hidden = false;
    downloadSvgBtn.disabled = false;
    downloadPngBtn.disabled = false;
    renderEncodeTrace(text, result);
  } catch (err) {
    qrPreview.innerHTML = "";
    encodeMeta.hidden = true;
    currentSvg = null;
    downloadSvgBtn.disabled = true;
    downloadPngBtn.disabled = true;
    hideEncodeTrace();
    showError(encodeError, String(err));
  }
}

let debounceHandle = null;
function scheduleEncode() {
  clearTimeout(debounceHandle);
  debounceHandle = setTimeout(runEncode, 150);
}
encodeText.addEventListener("input", scheduleEncode);
encodeLevel.addEventListener("change", runEncode);

function downloadBlob(blob, filename) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

downloadSvgBtn.addEventListener("click", () => {
  if (!currentSvg) return;
  downloadBlob(new Blob([currentSvg], { type: "image/svg+xml" }), "qrcode.svg");
});

downloadPngBtn.addEventListener("click", async () => {
  if (!currentSvg) return;
  // Rasterize the already-rendered SVG via the browser's own image
  // decoder/canvas -- no Rust-side PNG encoding needed.
  const svgBlob = new Blob([currentSvg], { type: "image/svg+xml" });
  const svgUrl = URL.createObjectURL(svgBlob);
  try {
    const img = await new Promise((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = reject;
      el.src = svgUrl;
    });
    const canvas = document.createElement("canvas");
    canvas.width = img.naturalWidth;
    canvas.height = img.naturalHeight;
    const ctx = canvas.getContext("2d");
    ctx.drawImage(img, 0, 0);
    canvas.toBlob((blob) => downloadBlob(blob, "qrcode.png"), "image/png");
  } finally {
    URL.revokeObjectURL(svgUrl);
  }
});

runEncode();

// ---------------------------------------------------------------------
// Decode
// ---------------------------------------------------------------------
const decodeError = document.getElementById("decode-error");
const decodeResult = document.getElementById("decode-result");
const dropZone = document.getElementById("drop-zone");
const fileInput = document.getElementById("file-input");
const decodeTrace = document.getElementById("decode-trace");
const decodeTraceBody = document.getElementById("decode-trace-body");

const FINDER_COLORS = { finderTopLeft: "#22c55e", finderTopRight: "#3b82f6", finderBottomLeft: "#f59e0b" };
const FINDER_LABELS = { finderTopLeft: "TL", finderTopRight: "TR", finderBottomLeft: "BL" };

/** Redraw the binarized image `decode_image` searched, with colored boxes
 * over the 3 located finder patterns -- makes both the thresholding and the
 * pattern search's result visible at once. */
function renderFinderCanvas(result) {
  const canvas = document.createElement("canvas");
  canvas.width = result.binaryWidth;
  canvas.height = result.binaryHeight;
  const ctx = canvas.getContext("2d");

  const gray = result.binaryDark; // 0 (light) or 255 (dark), row-major
  const imageData = ctx.createImageData(result.binaryWidth, result.binaryHeight);
  for (let i = 0; i < gray.length; i++) {
    const v = 255 - gray[i]; // dark module -> dark pixel
    imageData.data[i * 4] = v;
    imageData.data[i * 4 + 1] = v;
    imageData.data[i * 4 + 2] = v;
    imageData.data[i * 4 + 3] = 255;
  }
  ctx.putImageData(imageData, 0, 0);

  for (const key of ["finderTopLeft", "finderTopRight", "finderBottomLeft"]) {
    const finder = result[key];
    const half = (finder.moduleSize * 3.5) || 8;
    ctx.strokeStyle = FINDER_COLORS[key];
    ctx.lineWidth = Math.max(2, finder.moduleSize * 0.3);
    ctx.strokeRect(finder.x - half, finder.y - half, half * 2, half * 2);
    ctx.fillStyle = FINDER_COLORS[key];
    ctx.font = "bold 14px sans-serif";
    ctx.fillText(FINDER_LABELS[key], finder.x - half, Math.max(12, finder.y - half - 4));
  }

  canvas.className = "finder-canvas";
  return canvas;
}

/** `FinderPatternJs` exposes x/y/moduleSize via prototype getters, not own
 * enumerable properties, so `JSON.stringify` on it produces "{}" -- format
 * manually instead. */
function finderStr(f) {
  return `${f.x.toFixed(1)}, ${f.y.toFixed(1)}, ${f.moduleSize.toFixed(1)}`;
}

/** Plain-text summary of a decode result for the AI Assistant's system
 * prompt -- mirrors what the trace panel itself shows. */
function buildDecodeContext(result) {
  const segs = result.segments
    .map((s) => `- ${s.mode}: "${segmentText(result.text, s.start, s.end)}" (${s.bitCost} bits)`)
    .join("\n");
  const blocks = Array.from(result.ecBlocks)
    .map((b, i) => `block #${i + 1}: ${b.dataLen} data + ${b.ecLen} EC codewords, ${b.errorsCorrected} error(s) corrected`)
    .join("\n");
  return (
    `You are helping explain a QR code decode result from a from-scratch Rust implementation of ISO/IEC 18004 ` +
    `that decoded a real (or rendered) image, not just an idealized grid. Answer questions about this specific ` +
    `result using the data below; be concise.\n\n` +
    `Decoded text: "${result.text}"\n` +
    `Version: ${result.version}, level ${result.level}, mask ${result.mask}\n` +
    `Format info read from redundant copy ${result.formatInfoCopy} of 2\n` +
    `Estimated version from finder-pattern spacing: ${result.estimatedVersion}\n` +
    `Finder patterns (image pixel coords x, y, moduleSize): ` +
    `top-left (${finderStr(result.finderTopLeft)}), top-right (${finderStr(result.finderTopRight)}), ` +
    `bottom-left (${finderStr(result.finderBottomLeft)})\n` +
    `Error-correction blocks:\n${blocks}\n` +
    `Segments:\n${segs}`
  );
}

function renderDecodeTrace(result) {
  decodeTraceBody.innerHTML = "";

  const intro1 = document.createElement("div");
  intro1.innerHTML =
    `<h3>1. Finder patterns located</h3>` +
    `<p class="trace-note explain">The three large squares (top-left, top-right, bottom-left) each have a distinctive 1:1:3:1:1 dark/light ` +
    `run-length ratio in any direction through their center, so a scan can find and orient the symbol even rotated or skewed -- ` +
    `there's deliberately no 4th square at the bottom-right, which is how a decoder tells "right-side up" from any other rotation.</p>`;
  decodeTraceBody.appendChild(intro1);
  decodeTraceBody.appendChild(renderFinderCanvas(result));
  const note = document.createElement("p");
  note.className = "trace-note";
  note.textContent =
    `Estimated Version ${result.estimatedVersion} from the spacing between finder-pattern centers, ` +
    `then cross-checked against the symbol's own encoded version number.`;
  decodeTraceBody.appendChild(note);

  const rest = document.createElement("div");
  rest.innerHTML =
    `<h3>2. Format info</h3>` +
    `<p class="trace-note explain">A 15-bit field (error-correction level + mask number, with its own BCH error correction) is stored ` +
    `redundantly in two fixed locations next to the finder patterns. The decoder needs this before it can even attempt to read data: ` +
    `the mask tells it how to un-XOR the modules, and the EC level tells it how the codewords are split into blocks.</p>` +
    `<p class="trace-note">Read from redundant copy ${result.formatInfoCopy} of 2` +
    (result.formatInfoCopy === 2 ? " (copy 1 was unrecoverable, or this photo simply favored copy 2's location)." : ".") +
    `</p>` +
    `<h3>3. Error correction</h3>` +
    `<p class="trace-note explain">Each Reed-Solomon block can repair up to half its EC-codeword count in corrupted bytes on its own, ` +
    `independently of the other blocks. "clean" means that block's bytes matched exactly as transmitted; a nonzero count means the decoder ` +
    `actively reconstructed damaged/misread data using the redundancy -- not a failure, that's the error correction working as designed.</p>` +
    renderEcBlockTable(result.ecBlocks) +
    `<h3>4. Segments parsed</h3>` +
    `<p class="trace-note explain">The corrected data bits are read back as a sequence of mode + character-count headers followed by packed ` +
    `characters -- the exact inverse of how <code>encode()</code> wrote them. A successful round trip means this list matches the Encode tab's ` +
    `segmentation for the same text.</p>` +
    renderSegmentList(result.text, result.segments);
  decodeTraceBody.appendChild(rest);

  decodeTrace.hidden = false;
  primeAiContext("decode", buildDecodeContext(result));
}

function renderEcBlockTable(blocks) {
  const rows = Array.from(blocks)
    .map((b, i) => {
      const cls = b.errorsCorrected > 0 ? " has-errors" : "";
      return (
        `<tr class="${cls}"><td>#${i + 1}</td><td>${b.dataLen}</td><td>${b.ecLen}</td>` +
        `<td>${b.errorsCorrected > 0 ? `${b.errorsCorrected} byte(s) recovered` : "clean"}</td></tr>`
      );
    })
    .join("");
  return (
    `<table class="ec-block-table"><thead><tr><th>Block</th><th>Data</th><th>EC</th><th>Errors</th></tr></thead>` +
    `<tbody>${rows}</tbody></table>`
  );
}

function hideDecodeTrace() {
  decodeTrace.hidden = true;
  decodeTraceBody.innerHTML = "";
}

function showDecodeResult(result) {
  hideError(decodeError);
  decodeResult.innerHTML =
    `<strong>Decoded:</strong> ${escapeHtml(result.text)}<br>` +
    `Version ${result.version} &middot; level ${result.level} &middot; mask ${result.mask}`;
  decodeResult.hidden = false;
  renderDecodeTrace(result);
}

function showDecodeError(message) {
  decodeResult.hidden = true;
  hideDecodeTrace();
  showError(decodeError, message);
}

function escapeHtml(s) {
  const div = document.createElement("div");
  div.textContent = s;
  return div.innerHTML;
}

/** Draw any CanvasImageSource (an ImageBitmap or a <video> frame) to an
 * offscreen canvas at its natural size and decode it. */
function decodeFromSource(source, width, height) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  ctx.drawImage(source, 0, 0, width, height);
  const imageData = ctx.getImageData(0, 0, width, height);
  try {
    const result = decode_rgba(width, height, imageData.data);
    showDecodeResult(result);
  } catch (err) {
    showDecodeError(String(err));
  }
}

async function decodeFile(file) {
  if (!file) return;
  try {
    const bitmap = await createImageBitmap(file);
    decodeFromSource(bitmap, bitmap.width, bitmap.height);
    bitmap.close();
  } catch (err) {
    showDecodeError(`Couldn't read that image: ${err}`);
  }
}

fileInput.addEventListener("change", () => decodeFile(fileInput.files[0]));

dropZone.addEventListener("dragover", (e) => {
  e.preventDefault();
  dropZone.classList.add("dragover");
});
dropZone.addEventListener("dragleave", () => dropZone.classList.remove("dragover"));
dropZone.addEventListener("drop", (e) => {
  e.preventDefault();
  dropZone.classList.remove("dragover");
  const file = e.dataTransfer.files[0];
  if (file) decodeFile(file);
});
dropZone.addEventListener("click", () => fileInput.click());
dropZone.addEventListener("keydown", (e) => {
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    fileInput.click();
  }
});

// ---------------------------------------------------------------------
// Webcam capture
// ---------------------------------------------------------------------
const webcamToggle = document.getElementById("webcam-toggle");
const webcamCapture = document.getElementById("webcam-capture");
const webcamStop = document.getElementById("webcam-stop");
const webcamVideo = document.getElementById("webcam-video");
let webcamStream = null;

async function startWebcam() {
  try {
    webcamStream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } });
  } catch {
    showDecodeError("Couldn't access the webcam (permission denied or no camera available).");
    return;
  }
  webcamVideo.srcObject = webcamStream;
  webcamVideo.hidden = false;
  webcamToggle.hidden = true;
  webcamCapture.hidden = false;
  webcamStop.hidden = false;
}

function stopWebcam() {
  if (webcamStream) {
    for (const track of webcamStream.getTracks()) track.stop();
    webcamStream = null;
  }
  webcamVideo.hidden = true;
  webcamToggle.hidden = false;
  webcamCapture.hidden = true;
  webcamStop.hidden = true;
}

webcamToggle.addEventListener("click", startWebcam);
webcamStop.addEventListener("click", stopWebcam);
webcamCapture.addEventListener("click", () => {
  if (!webcamStream) return;
  decodeFromSource(webcamVideo, webcamVideo.videoWidth, webcamVideo.videoHeight);
});
