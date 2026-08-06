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
      return (
        `<li><span class="mode-badge ${cls}">${escapeHtml(seg.mode)}</span> ` +
        `<span class="segment-text">${escapeHtml(preview)}</span> ` +
        `<span class="segment-bits">${seg.bitCost} bits</span></li>`
      );
    })
    .join("");
  return `<ul class="segment-list">${items}</ul>`;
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

function renderEncodeTrace(text, result) {
  const usedPct = Math.min(100, (result.usedDataBits / result.capacityBits) * 100);
  const blockLens = Array.from(result.dataCodewordsPerBlock);
  const blocksSummary = blockLens
    .map((len, i) => `#${i + 1}: ${len}+${result.ecCodewordsPerBlock}`)
    .join(", ");

  encodeTraceBody.innerHTML =
    `<h3>1. Segmentation</h3>` +
    renderSegmentList(text, result.segments) +
    `<h3>2. Capacity</h3>` +
    `<div class="capacity-bar-track"><div class="capacity-bar" style="width:${usedPct}%"></div></div>` +
    `<p class="trace-note">${result.usedDataBits} of ${result.capacityBits} data bits used (${usedPct.toFixed(1)}%)</p>` +
    `<h3>3. Error-correction block layout</h3>` +
    `<p class="trace-note">${result.numEcBlocks} block(s), each with ${result.ecCodewordsPerBlock} EC codewords &mdash; data codewords per block: ${escapeHtml(blocksSummary)}</p>` +
    `<h3>4. Mask selection (all 8 candidates)</h3>` +
    renderMaskScores(Array.from(result.maskScores), result.mask);
  encodeTrace.hidden = false;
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

function renderDecodeTrace(result) {
  decodeTraceBody.innerHTML = "";

  const h1 = document.createElement("h3");
  h1.textContent = "1. Finder patterns located";
  decodeTraceBody.appendChild(h1);
  decodeTraceBody.appendChild(renderFinderCanvas(result));
  const note = document.createElement("p");
  note.className = "trace-note";
  note.textContent = `Estimated version ${result.estimatedVersion} from finder-pattern spacing.`;
  decodeTraceBody.appendChild(note);

  const rest = document.createElement("div");
  rest.innerHTML =
    `<h3>2. Format info</h3>` +
    `<p class="trace-note">Read from redundant copy ${result.formatInfoCopy} of 2.</p>` +
    `<h3>3. Error correction</h3>` +
    renderEcBlockTable(result.ecBlocks) +
    `<h3>4. Segments parsed</h3>` +
    renderSegmentList(result.text, result.segments);
  decodeTraceBody.appendChild(rest);

  decodeTrace.hidden = false;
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
