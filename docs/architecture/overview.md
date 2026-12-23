# Architecture Overview

## Boundary

Nightjar Chessworks is the competition, orchestration, and research framework. Best Bot and Counterself are independent engine projects managed by that framework; they are not a single shared engine.

## Engine isolation

Each engine keeps its own upstream source, patch series, build configuration, executable, network weights, checkpoints, training data, and experiment history. Shared infrastructure may launch engines, provide positions, collect UCI output, validate moves, record games, and calculate tournament outcomes. It must not silently share private engine state or allow one engine to edit the other's artifacts.

## Runtime shape

The Rust workspace communicates with native engine processes through UCI. The `chess_protocol` crate owns typed command formatting and response parsing; process lifecycle, protocol deadlines, legal-move checks, clocks, game termination, persistence, and reproducible match metadata are implemented in later layers. Stockfish and Lc0 keep their native build systems.

## Fairness and reproducibility

A match record should capture engine source commit, patch revision, binary hash, network hash where applicable, compiler/build configuration, hardware, search settings, time control, random seed where applicable, and result. Paired games swap colors. Resource limits are explicit and equal for direct competitive comparisons.

## Planned evolution loop

Candidate versions run internal correctness and regression tests before competing against their own champion. Promotion requires sufficient evidence from paired matches and independent evaluation. Historical champions and failed candidates remain archived so results can be reproduced.
