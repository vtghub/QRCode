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
  } catch (err) {
    qrPreview.innerHTML = "";
    encodeMeta.hidden = true;
    currentSvg = null;
    downloadSvgBtn.disabled = true;
    downloadPngBtn.disabled = true;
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

function showDecodeResult(result) {
  hideError(decodeError);
  decodeResult.innerHTML =
    `<strong>Decoded:</strong> ${escapeHtml(result.text)}<br>` +
    `Version ${result.version} &middot; level ${result.level} &middot; mask ${result.mask}`;
  decodeResult.hidden = false;
}

function showDecodeError(message) {
  decodeResult.hidden = true;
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
