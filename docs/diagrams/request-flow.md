# Request Flow Diagrams

Sequence diagrams for the crate's main call flows, added once each flow exists end-to-end (encode: Phase 4; `decode_matrix`: Phase 6; `decode_image`: Phase 7).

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

## Decode-from-image flow (not yet implemented — lands in Phase 7)

```mermaid
sequenceDiagram
    participant Caller
    Note over Caller: decode_image/decode_file/decode_bytes land in Phase 7\n(binarize -> locate finder patterns -> perspective correct -> sample grid -> decode_matrix).
```

*(Updated after every phase.)*
