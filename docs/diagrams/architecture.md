# Architecture Diagram

Component/dependency diagram of the crate's modules, grown incrementally as each phase lands (mirrors `CLAUDE.md`'s module map). Arrows point from a module to the modules it depends on.

## Final state: after Phase 8 (polish) — project complete

No source modules changed in Phase 8 (documentation/examples only) — this diagram is unchanged from Phase 7's state below.

```mermaid
graph TD
    error["error.rs\nQrError"]
    version["version.rs\nVersion, EcLevel"]
    gf256["gf256.rs\nGF(2^8) arithmetic"]
    reed_solomon["reed_solomon.rs\nRS encode/correct"]
    tables["tables.rs\nspec constants + BCH"]
    bitstream["bitstream.rs\nBitWriter/BitReader"]
    segment["segment.rs\nMode + segmentation DP"]
    encoder["encoder.rs\nversion select, pack,\npad, RS blocks, interleave"]
    matrix["matrix.rs\nfunction patterns +\nshared zigzag traversal"]
    mask["mask.rs\n8 masks + 4 penalty rules"]
    qrcode["qrcode.rs\npublic QrCode"]
    svg["render/svg.rs"]
    raster["render/raster.rs\n(image-io feature)"]
    decodeMod["decode/mod.rs\ndecode_matrix,\ndecode_image/file/bytes"]
    formatVersion["decode/format_version.rs\nread_format_info,\nread_version_info"]
    segments["decode/segments.rs\nbitstream -> bytes"]
    binarize["decode/binarize.rs\nOtsu threshold"]
    finder["decode/finder.rs\n1:1:3:1:1 scan"]
    perspective["decode/perspective.rs\nprojective transform"]
    alignment["decode/alignment.rs\nalignment refine"]

    reed_solomon --> gf256
    reed_solomon --> error
    tables --> version
    tables --> segment
    encoder --> segment
    encoder --> bitstream
    encoder --> tables
    encoder --> reed_solomon
    encoder --> version
    matrix --> tables
    matrix --> version
    mask --> matrix
    qrcode --> encoder
    qrcode --> matrix
    qrcode --> mask
    qrcode --> tables
    svg --> qrcode
    raster --> qrcode
    raster -.->|external crate| image[("image\n(PNG/JPEG I/O)")]
    decodeMod --> matrix
    decodeMod --> mask
    decodeMod --> reed_solomon
    decodeMod --> encoder
    decodeMod --> formatVersion
    decodeMod --> segments
    formatVersion --> tables
    segments --> segment
    segments --> bitstream
    decodeMod -->|image-io| binarize
    decodeMod -->|image-io| finder
    decodeMod -->|image-io| perspective
    decodeMod -->|image-io| alignment
    binarize -.->|external crate| image
    finder --> binarize
    alignment --> binarize
    alignment --> perspective

    style decodeMod stroke:#4a4,stroke-width:2px
    style binarize fill:#dfd,stroke:#4a4
    style finder fill:#dfd,stroke:#4a4
    style perspective fill:#dfd,stroke:#4a4
    style alignment fill:#dfd,stroke:#4a4
```

*Phase 8 (polish) added only documentation/examples, no new modules — unchanged from this diagram. The next addition was the web UI feature, below.*

## Feature: Interactive web UI (WASM)

A new Cargo workspace member wraps the crate for the browser; the diagram above (everything through Phase 8) is otherwise unchanged — `web/wasm-bindings` depends on the existing crate exactly as any other consumer would, via its public API.

```mermaid
graph TD
    qrcodeCrate["qrcode crate\n(everything in the diagram above)"]
    wasmBindings["web/wasm-bindings/src/lib.rs\nqrcode-wasm: encode(), decode_rgba()"]
    webUi["web/ (index.html, style.css, app.js)\nstatic, no framework/bundler"]

    wasmBindings -->|path dependency| qrcodeCrate
    wasmBindings -.->|external crate, direct dep\nfor RgbaImage::from_raw only| image2[("image\n(buffer construction, no codec calls)")]
    webUi -->|wasm-bindgen JS glue| wasmBindings

    style wasmBindings fill:#dfd,stroke:#4a4
    style webUi fill:#dfd,stroke:#4a4
```

## Feature: Step-by-step trace (algorithm step visualization)

No new modules — this feature is additive public API on `qrcode.rs`/`decode/mod.rs` (and their existing dependencies `mask.rs`/`segment.rs`/`reed_solomon.rs`/`decode/format_version.rs`/`decode/segments.rs`, all already in the diagram above), threaded through the same `wasmBindings`/`webUi` boundary the web UI feature established. Shown as the data these existing edges now also carry, not new edges.

```mermaid
graph TD
    qrcodeStruct["qrcode.rs::QrCode\n+ segments(), mask_scores(),\ncapacity_bits(), ec block getters"]
    decodeMod["decode/mod.rs\n+ EcBlockReport, DecodeTrace,\nImageDecodeTrace, *_verbose fns"]
    wasmBindings2["web/wasm-bindings/src/lib.rs\n+ SegmentInfoJs, EcBlockInfoJs,\nFinderPatternJs"]
    webUiTrace["web/app.js\n+ renderEncodeTrace(), renderDecodeTrace()"]

    wasmBindings2 -->|calls| qrcodeStruct
    wasmBindings2 -->|calls| decodeMod
    webUiTrace -->|reads EncodeResult/DecodeResult\ntrace fields| wasmBindings2

    style qrcodeStruct fill:#dfd,stroke:#4a4
    style decodeMod fill:#dfd,stroke:#4a4
    style wasmBindings2 fill:#dfd,stroke:#4a4
    style webUiTrace fill:#dfd,stroke:#4a4
```

## Feature: "Ask AI Assistant" chat (local Ollama)

No new crate/wasm modules — this is entirely new `web/` surface, plus one new *external* system: the user's own local Ollama instance, called directly from the browser (not proxied through anything in this repo).

```mermaid
graph TD
    webUiTrace2["web/app.js\ntrace rendering (existing)"]
    aiSettings["web/app.js\nAI settings + resetAiChat()/\nsendAiMessage()/askOllama()"]
    ollama[("Ollama\n(user's own local server,\nhttp://localhost:11434 by default)")]

    webUiTrace2 -->|buildEncodeContext()/\nbuildDecodeContext()| aiSettings
    aiSettings -.->|fetch(): /api/tags, /api/chat\nno API key, browser -> localhost| ollama

    style aiSettings fill:#dfd,stroke:#4a4
```

## Feature: Extract the AI Assistant into `vtghub/local-ai-chat-widget`

No new Rust/wasm surface. The hand-written AI settings/chat code shown in the
diagram above (`resetAiChat()`/`sendAiMessage()`/`askOllama()` living in
`web/app.js`) was extracted into a separate, standalone repo —
[`vtghub/local-ai-chat-widget`](https://github.com/vtghub/local-ai-chat-widget)
— as two dependency-free Web Components, then vendored back in as a plain
file copy. `web/app.js` no longer owns settings persistence, streaming, or
conversation history at all; its only remaining AI-related job is handing
the widget a fresh plain-text context string per tab.

```mermaid
graph TD
    webUiTrace3["web/app.js\nbuildEncodeContext()/buildDecodeContext()\n(unchanged from the trace feature)"]
    widget["web/vendor/local-ai-chat-widget/src/\n&lt;local-ai-settings&gt; / &lt;local-ai-chat&gt;\n(vendored copy of vtghub/local-ai-chat-widget)"]
    widgetRepo[("vtghub/local-ai-chat-widget\n(separate GitHub repo,\nnot an npm dependency)")]
    backend[("Ollama, or any OpenAI-chat-\ncompletions-compatible server\n(user's own local machine)")]

    webUiTrace3 -->|element.getContext = () => ...\ncalled fresh before every send| widget
    widget -.->|vendored copy, refreshed\nmanually -- see VENDORED_FROM.md| widgetRepo
    widget -.->|adapter.streamChat():\nNDJSON (Ollama) or SSE (OpenAI-compatible)| backend

    style widget fill:#dfd,stroke:#4a4
```

*(Updated after every phase/feature — see the git history of this file for the progression, or `docs/MEMORY.md` for the narrative.)*
