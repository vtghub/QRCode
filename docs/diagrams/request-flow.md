# Request Flow Diagrams

Sequence diagrams for the crate's main call flows, added once each flow exists end-to-end (encode: Phase 4; `decode_matrix`: Phase 6; `decode_image`: Phase 7). Complete as of Phase 8 — no further flows are planned.

## Encode flow (added Phase 4)

```mermaid
sequenceDiagram
    participant Caller
    participant QrCode as qrcode.rs::QrCode
    participant Encoder as encoder.rs
    participant Segment as segment.rs
    participant RS as reed_solomon.rs
    participant Matrix as matrix.rs
    participant Mask as mask.rs

    Caller->>QrCode: encode(data, level)
    QrCode->>Encoder: encode(data, level, min_version)
    Encoder->>Segment: optimal_segmentation(data, range)
    Segment-->>Encoder: segments + bit cost
    Encoder->>Encoder: pack bitstream, pad
    Encoder->>RS: encode(data_block, ec_len) [per block]
    RS-->>Encoder: EC codewords
    Encoder-->>QrCode: interleaved data bits
    QrCode->>Matrix: draw_function_patterns() + reserve_format_and_version_areas()
    QrCode->>Matrix: place_data_bits(bits)
    QrCode->>Mask: choose_and_apply_best_mask(matrix)
    Mask-->>QrCode: winning mask id
    QrCode->>Matrix: draw_format_info() + draw_version_info()
    QrCode-->>Caller: QrCode (version, mask, matrix)
```

## Rendering (added Phase 5)

Not diagrammed separately — `render::svg::to_svg`/`render::raster::to_image` are thin, one-shot readers of an already-built `QrCode`'s `is_dark(row, col)` grid (no additional call flow beyond "iterate modules, draw"). See the encode flow above for how that `QrCode` gets built.

## Decode-from-grid flow (added Phase 6)

```mermaid
sequenceDiagram
    participant Caller
    participant DecodeMod as decode/mod.rs::decode_matrix
    participant FormatVersion as decode/format_version.rs
    participant Matrix as matrix.rs
    participant Mask as mask.rs
    participant RS as reed_solomon.rs
    participant Segments as decode/segments.rs

    Caller->>DecodeMod: decode_matrix(grid)
    DecodeMod->>DecodeMod: version_from_grid_size(size)
    DecodeMod->>FormatVersion: read_format_info(grid, size)
    FormatVersion-->>DecodeMod: (level, mask_id)
    DecodeMod->>Matrix: draw_function_patterns() + reserve_format_and_version_areas()
    DecodeMod->>Matrix: overlay grid's data cells
    DecodeMod->>Mask: apply_mask(matrix, mask_id) [unmask]
    DecodeMod->>Matrix: read_data_bits()
    DecodeMod->>RS: correct(codeword, ec_len) [per block, after de-interleave]
    RS-->>DecodeMod: corrected data codewords
    DecodeMod->>Segments: parse_segments(corrected, range)
    Segments-->>DecodeMod: original bytes
    DecodeMod-->>Caller: DecodedQr { version, level, mask, data }
```

## Decode-from-image flow (added Phase 7)

```mermaid
sequenceDiagram
    participant Caller
    participant DecodeMod as decode/mod.rs::decode_image
    participant Binarize as decode/binarize.rs
    participant Finder as decode/finder.rs
    participant Alignment as decode/alignment.rs
    participant Perspective as decode/perspective.rs
    participant FormatVersion as decode/format_version.rs
    participant DecodeMatrix as decode_matrix (Phase 6 flow)

    Caller->>DecodeMod: decode_image(image)
    DecodeMod->>Binarize: binarize(image) [grayscale + Otsu threshold]
    Binarize-->>DecodeMod: BinaryImage (pixel-resolution bit grid)
    DecodeMod->>Finder: locate_finder_patterns(img)
    Finder-->>DecodeMod: FinderTriple (TL, TR, BL centers + module size)
    DecodeMod->>DecodeMod: estimate_version(triple) [from geometry]
    DecodeMod->>Alignment: locate_alignment_pattern(img, expected_pos, module_size)\n[versions >= 2 only]
    Alignment-->>DecodeMod: refined 4th correspondence point
    DecodeMod->>Perspective: from_unit_square_to_quad(...).inverse() [build grid<->image transform]
    Perspective-->>DecodeMod: PerspectiveTransform
    DecodeMod->>DecodeMod: sample_grid(img, transform, version)
    DecodeMod->>FormatVersion: read_version_info(grid, size) [versions >= 7: cross-check]
    DecodeMod->>DecodeMatrix: decode_matrix(sampled_grid)
    DecodeMatrix-->>DecodeMod: DecodedQr
    DecodeMod-->>Caller: DecodedQr { version, level, mask, data }
```

`decode_file`/`decode_bytes` are thin wrappers: load the image via the `image` crate, then call `decode_image`.

## Browser round trip (added: interactive web UI feature)

Not a new algorithm — this reuses the encode flow and the `decode_image` flow above verbatim, just called from the browser instead of Rust. The only new step is where file-format decoding happens: natively in the browser via `<canvas>`, not in Rust/WASM.

```mermaid
sequenceDiagram
    participant User
    participant JS as app.js
    participant Wasm as qrcode-wasm (WASM)
    participant Core as qrcode crate

    Note over User,JS: Encode tab
    User->>JS: types text, picks EC level
    JS->>Wasm: encode(text, level)
    Wasm->>Core: QrCode::encode() + render::svg::to_svg()
    Core-->>Wasm: SVG string + version/size/mask
    Wasm-->>JS: EncodeResult
    JS-->>User: live SVG preview + metadata

    Note over User,JS: Decode tab (file upload or webcam capture)
    User->>JS: drops/picks an image, or captures a webcam frame
    JS->>JS: draw to &lt;canvas&gt;, ctx.getImageData() [browser decodes the file format]
    JS->>Wasm: decode_rgba(width, height, pixels)
    Wasm->>Core: RgbaImage::from_raw() -> decode::decode_image_verbose()
    Core-->>Wasm: (DecodedQr, DecodeTrace)
    Wasm-->>JS: DecodeResult (text/metadata + trace fields)
    JS-->>User: decoded text + version/level/mask
```

## Step-by-step trace (added: algorithm step visualization feature)

Not a new call flow — `encode`/`decode_rgba` above already return everything needed; this just documents what's *inside* those results now. `QrCode::encode()` internally retains the DP's chosen segments (with bit costs) and all 8 masks' penalty scores instead of discarding everything but the winner; `decode_matrix_internal`/`decode_image_internal` (the shared body both `decode_matrix`/`decode_matrix_verbose` and `decode_image`/`decode_image_verbose` call into) build a `DecodeTrace` the same way — one code path per direction, so the plain and `_verbose` variants can't drift apart.

```mermaid
sequenceDiagram
    participant JS as app.js
    participant EncodeTrace as EncodeResult (wasm)
    participant DecodeTrace as DecodeResult (wasm)

    Note over JS,EncodeTrace: Encode tab, after encode()
    JS->>EncodeTrace: read segments()/maskScores()/capacityBits()/...
    EncodeTrace-->>JS: segment list, capacity %, block layout, 8 mask scores
    JS-->>JS: render "How this was encoded" &lt;details&gt;

    Note over JS,DecodeTrace: Decode tab, after decode_rgba()
    JS->>DecodeTrace: read segments()/ecBlocks()/finderTopLeft()/binaryDark()/...
    DecodeTrace-->>JS: segment list, EC block table, finder-pattern coords, binarized bitmap
    JS-->>JS: redraw binarized image + 3 labeled finder-pattern boxes on a &lt;canvas&gt;
    JS-->>JS: render "How this was decoded" &lt;details&gt;
```

## Ask AI Assistant chat (added: local-Ollama feature)

The only flow in this document where a request leaves the browser to something other than the WASM module — and even then, only to a server the user runs themselves. No part of this repo proxies or forwards it.

```mermaid
sequenceDiagram
    participant User
    participant JS as app.js
    participant Ollama as Ollama (user's local server)

    Note over User,JS: One-time settings
    User->>JS: sets endpoint/model, clicks "Check connection"
    JS->>Ollama: GET {endpoint}/api/tags
    Ollama-->>JS: installed model names (or connection/CORS error)
    JS-->>User: green status + model autocomplete, or a clear error

    Note over User,JS: Per result (after encode() or decode_rgba() above)
    JS->>JS: buildEncodeContext()/buildDecodeContext() from the trace result
    JS->>JS: primeAiContext(tab, context) -- updates context only, conversation history untouched

    Note over User,JS: Asking a question (streamed)
    User->>JS: types a question, clicks Ask
    JS->>Ollama: POST {endpoint}/api/chat<br/>{model, stream: true,<br/>messages: [system context, ...history, question]}
    loop each NDJSON line until done:true
        Ollama-->>JS: {message: {content: "token"}, done: false}
        JS-->>User: assistant bubble text updated incrementally
    end
    JS->>JS: append {question, fullReply} to this tab's history
    Note over User,JS: History persists across future re-encodes/re-decodes;<br/>"Clear chat" is the only way to drop it
```

## Ask AI Assistant chat (added: extracted into `local-ai-chat-widget`)

Same external-server relationship as above (still only ever the user's own
machine), but the settings/streaming/history steps that used to be
`app.js` code now happen inside the vendored `<local-ai-settings>`/
`<local-ai-chat>` Web Components — `app.js`'s only remaining job in this
flow is the `getContext` callback.

```mermaid
sequenceDiagram
    participant User
    participant App as app.js
    participant Widget as &lt;local-ai-settings&gt;/&lt;local-ai-chat&gt;<br/>(web/vendor/local-ai-chat-widget)
    participant Backend as Ollama or OpenAI-compatible<br/>server (user's local machine)

    Note over App,Widget: Once, at page load
    App->>Widget: encodeAiChat.getContext = () => buildEncodeContext(...)<br/>decodeAiChat.getContext = () => buildDecodeContext(...)

    Note over User,Widget: One-time settings (persisted + broadcast to both tabs)
    User->>Widget: sets backend/endpoint/model[/api key], clicks "Check connection"
    Widget->>Backend: GET /api/tags (Ollama) or /v1/models (OpenAI-compatible)
    Backend-->>Widget: installed model names (or connection/CORS error)
    Widget-->>User: green status + model autocomplete, or a clear error

    Note over User,Widget: Asking a question (streamed)
    User->>Widget: types a question, clicks Ask
    Widget->>App: context = this.getContext() -- called fresh, every send
    Widget->>Backend: POST /api/chat (NDJSON) or /v1/chat/completions (SSE)<br/>{model, messages: [system context, ...history, question]}
    loop streamed tokens until done
        Backend-->>Widget: next text delta
        Widget-->>User: assistant bubble text updated incrementally
    end
    Widget->>Widget: append {question, fullReply} to this tab's history
    Note over User,Widget: History persists across future re-encodes/re-decodes<br/>(getContext is re-read, not pushed); "Clear chat" is the only way to drop it
```

*(Updated after every phase/feature.)*
