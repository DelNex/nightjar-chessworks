# Architecture Overview

## Boundary

Nightjar Chessworks is the competition, orchestration, and research framework. Best Bot and Counterself are independent engine projects managed by that framework; they are not a single shared engine.

## Engine isolation

Each engine keeps its own upstream source, patch series, build configuration, executable, network weights, checkpoints, training data, and experiment history. Shared infrastructure may launch engines, provide positions, collect UCI output, validate moves, record games, and calculate tournament outcomes. It must not silently share private engine state or allow one engine to edit the other's artifacts.

## Runtime shape

The Rust workspace communicates with native engine processes through UCI. The `chess_protocol` crate owns typed command formatting and response parsing; `engine_adapter` supervises each child process, reads stdout and stderr on separate threads, performs UCI and readiness handshakes with deadlines, detects unexpected exits, and supports graceful quit with forced termination after a deadline. The `match_controller` crate alternates turns between explicitly assigned White and Black processes, sends the complete move history, enforces a whole-search response deadline, validates every best move against the current legal position, and returns a terminal game record. The `game_storage` crate replays the recorded moves from the initial position, verifies the final FEN, derives a FEN snapshot for every ply, and exports engine provenance and settings. Its current PGN-style export explicitly tags coordinate movetext as UCI; standard SAN PGN and archive import are not yet supported. Clock management, paired color-swapped scheduling, restart policy, and live capture of reproducible match metadata remain later layers. Stockfish and Lc0 keep their native build systems.

## Fairness and reproducibility

A match record should capture engine source commit, patch revision, binary hash, network hash where applicable, compiler/build configuration, hardware, search settings, time control, random seed where applicable, and result. Paired games swap colors. Resource limits are explicit and equal for direct competitive comparisons.

## Planned evolution loop

Candidate versions run internal correctness and regression tests before competing against their own champion. Promotion requires sufficient evidence from paired matches and independent evaluation. Historical champions and failed candidates remain archived so results can be reproduced.
