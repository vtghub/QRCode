# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Final state: after Phase 8 (polish) — project complete

Unchanged from Phase 7 (Phase 8 added only `CLAUDE.md`/`README.md`/examples, no new features).

```mermaid
graph LR
    subgraph "Internal primitives"
        gf256["gf256.rs"]
        rs["reed_solomon.rs"]
        tables["tables.rs"]
        bitstream["bitstream.rs"]
        segment["segment.rs"]
        encoderMod["encoder.rs"]
        matrixMod["matrix.rs"]
        maskMod["mask.rs"]
        formatVersion["decode/format_version.rs"]
        segments["decode/segments.rs"]
        binarize["decode/binarize.rs"]
        finder["decode/finder.rs"]
        perspective["decode/perspective.rs"]
        alignment["decode/alignment.rs"]
    end

    subgraph "Live features"
        encode["QrCode::encode()\n-> matrix"]
        svgFeat["render::svg::to_svg()"]
        pngFeat["render::raster::save_png()\n(image-io feature)"]
        decodeMatrix["decode_matrix()\nfrom a known-good grid"]
        decodeImage["decode_image()/decode_file()/decode_bytes()\nfrom a real photo (image-io feature)"]
    end

    encode --> encoderMod
    encode --> matrixMod
    encode --> maskMod
    encoderMod --> tables
    encoderMod --> rs
    encoderMod --> segment
    encoderMod --> bitstream
    matrixMod --> tables
    maskMod --> matrixMod
    svgFeat --> encode
    pngFeat --> encode
    decodeMatrix --> matrixMod
    decodeMatrix --> maskMod
    decodeMatrix --> rs
    decodeMatrix --> formatVersion
    decodeMatrix --> segments
    decodeImage --> binarize
    decodeImage --> finder
    decodeImage --> perspective
    decodeImage --> alignment
    decodeImage --> decodeMatrix

    style decodeImage fill:#dfd,stroke:#4a4
```

*All 5 planned library features are implemented as of Phase 8 (documentation/examples only, no new features).*

## Feature: Interactive web UI (WASM)

A new *user-facing* feature — not a library API — that exercises `encode`/`decode_image` through a browser page instead of Rust code:

```mermaid
graph LR
    encode["QrCode::encode()"]
    decodeImage["decode_image()"]

    subgraph "New: browser UI"
        wasmEncode["qrcode-wasm::encode()"]
        wasmDecode["qrcode-wasm::decode_rgba()"]
        webPage["web/ Encode tab"]
        webPageDecode["web/ Decode tab\n(file upload or webcam)"]
    end

    wasmEncode --> encode
    wasmDecode --> decodeImage
    webPage --> wasmEncode
    webPageDecode --> wasmDecode

    style wasmEncode fill:#dfd,stroke:#4a4
    style wasmDecode fill:#dfd,stroke:#4a4
    style webPage fill:#dfd,stroke:#4a4
    style webPageDecode fill:#dfd,stroke:#4a4
```

## Feature: Step-by-step trace (algorithm step visualization)

Not a new decode/encode entrypoint — `decode_rgba` switched from calling `decode_image()` to `decode_image_verbose()` (same pipeline, now also returning a `DecodeTrace`); `encode()` reads new getters off the same `QrCode` it already built.

```mermaid
graph LR
    encode["QrCode::encode()"]
    decodeImageVerbose["decode_image_verbose()"]

    subgraph "New: web UI step-by-step panels"
        encodeTracePanel["web/ Encode tab:\n'How this was encoded'"]
        decodeTracePanel["web/ Decode tab:\n'How this was decoded'"]
    end

    encodeTracePanel --> encode
    decodeTracePanel --> decodeImageVerbose

    style encodeTracePanel fill:#dfd,stroke:#4a4
    style decodeTracePanel fill:#dfd,stroke:#4a4
```

## Feature: "Ask AI Assistant" chat (local Ollama)

A user-facing feature layered *on top of* the trace panels above — it doesn't call into the `qrcode` crate at all, only reads the same `EncodeResult`/`DecodeResult` data those panels already display, reformatted as chat context.

```mermaid
graph LR
    encodeTracePanel2["web/ Encode tab trace panel"]
    decodeTracePanel2["web/ Decode tab trace panel"]

    subgraph "New: Ask AI Assistant"
        encodeAi["Encode tab chat\n(buildEncodeContext)"]
        decodeAi["Decode tab chat\n(buildDecodeContext)"]
    end

    encodeAi --> encodeTracePanel2
    decodeAi --> decodeTracePanel2

    style encodeAi fill:#dfd,stroke:#4a4
    style decodeAi fill:#dfd,stroke:#4a4
```

## Feature: Extract the AI Assistant into `vtghub/local-ai-chat-widget`

Same user-facing feature as above, same relationship to the trace panels
(`buildEncodeContext`/`buildDecodeContext` unchanged) — what moved is *who
owns the chat UI itself*. It's no longer QRCode-specific code; both tabs'
chat now point at the same vendored, reusable widget.

```mermaid
graph LR
    encodeAi2["Encode tab: getContext =\nbuildEncodeContext"]
    decodeAi2["Decode tab: getContext =\nbuildDecodeContext"]

    subgraph "New: vendored local-ai-chat-widget"
        settingsEl["&lt;local-ai-settings group=qr&gt;\n(shared by both tabs)"]
        chatEl["&lt;local-ai-chat&gt;\n(one instance per tab)"]
    end

    encodeAi2 --> chatEl
    decodeAi2 --> chatEl
    settingsEl -.->|localStorage +\nCustomEvent broadcast| chatEl

    style settingsEl fill:#dfd,stroke:#4a4
    style chatEl fill:#dfd,stroke:#4a4
```

*(Updated after every phase/feature to link each feature to its implementing module(s).)*
