# Request Flow Diagrams

Sequence diagrams for the crate's main call flows, added once each flow exists end-to-end (encode: Phase 4; `decode_matrix`: Phase 6; `decode_image`: Phase 7).

## Current state: after Phase 2 (bitstream + segmentation)

No call flows exist yet — Phases 1-2 built internal primitives (`gf256`, `reed_solomon`, `tables`, `bitstream`, `segment`) with no public entry point. The first flow (encode) lands in Phase 4.

```mermaid
sequenceDiagram
    participant Caller
    participant qrcode as "qrcode crate"
    Note over Caller, qrcode: No public API yet — scaffolding only.
```

*(Updated after every phase.)*
