# Request Flow Diagrams

Sequence diagrams for the crate's main call flows, added once each flow exists end-to-end (encode: Phase 4; `decode_matrix`: Phase 6; `decode_image`: Phase 7).

## Current state: after Phase 0 (scaffolding)

No call flows exist yet.

```mermaid
sequenceDiagram
    participant Caller
    participant qrcode as "qrcode crate"
    Note over Caller, qrcode: No public API yet — scaffolding only.
```

*(Updated after every phase.)*
