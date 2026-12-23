# Nightjar Chessworks

An experimental chess-engine competition where two independently evolving engines challenge, analyze, and improve against each other.

## Project goal

Build a reproducible environment for two distinct chess engines to compete, learn from verified results, and improve over time. The project preserves each engine's code, weights, checkpoints, datasets, and experiment history independently.

## Engine pair

- **Best Bot** — Stockfish-based engine using alpha-beta search and NNUE evaluation.
- **Counterself** — Leela Chess Zero-based engine using neural policy/value evaluation and Monte Carlo Tree Search (MCTS/PUCT).

These are starting points, not claims that either engine has already been modified or trained by this project.

## Architecture

A Rust workspace provides shared orchestration and experiment infrastructure while the upstream engines retain their native build systems. Engines communicate through the UCI protocol as supervised subprocesses.

- `crates/chess_domain` — chess positions, FEN parsing, legal moves, and perft validation.
- `crates/chess_protocol` — typed UCI command formatting and engine-response parsing.
- `crates/engine_adapter` — UCI subprocess launch, separate stdout/stderr readers, handshake deadlines, exit detection, graceful shutdown, and fake-engine tests.
- `crates/match_controller` — alternating UCI turns, whole-search deadlines, legal-move enforcement, terminal result detection, and game records.
- `crates/game_storage` — replay-validated FEN snapshots, engine provenance metadata, and PGN-style export explicitly tagged with UCI coordinate notation.
- `crates/game_storage` — planned PGN, FEN, and match metadata.
- `crates/evaluation` — planned position and game analysis.
- `crates/tournament` — planned paired, color-balanced competitions.
- `crates/resource_manager` — planned controlled compute budgets.
- `crates/experiment_registry` — planned reproducibility and experiment records.
- `engines/bestbot` and `engines/counterself` — isolated engine sources, patches, and networks.

See [`docs/architecture/overview.md`](docs/architecture/overview.md) for the initial design boundaries.

## Fair competition rules

1. Both engines play both colors in paired, color-balanced matches.
2. Competitive comparisons use equal, recorded compute budgets and equivalent match conditions.
3. Each engine's internals and learned artifacts remain isolated from the other.
4. Promotion decisions require reproducible evidence and statistically meaningful results.
5. Champions, challengers, archived versions, and losing experiments are retained.
6. Neither engine may declare itself the winner; tournament results are determined by the shared evaluation process.

## Development status

**M1 foundation — in progress.** The Rust workspace, chess-domain crate, typed UCI protocol, subprocess supervisor, and first match controller are implemented and tested. The controller runs complete games between UCI processes, enforces legal moves, and detects checkmate/draw outcomes. Clock management, paired tournament scheduling, a general-purpose archive reader, standard SAN PGN export, complete special-rule validation, actual Stockfish/Lc0 integration, and training/evolution workflows are not yet implemented. The current exporter labels its coordinate movetext as UCI; it is not standard SAN PGN. Milestones are only complete after required validation evidence is recorded.

## Upstream projects

- [Stockfish](https://github.com/official-stockfish/Stockfish)
- [Leela Chess Zero](https://github.com/LeelaChessZero/lc0)

Before integrating either engine, pin exact upstream commits, record build and network provenance, and review applicable licenses. Do not assume this repository's future code or bundled artifacts share one license without checking their origins.

## Licensing

The `chess_domain` crate uses `cozy-chess` 0.3.4, licensed MIT. No project-wide license has been selected. Upstream engines and third-party components retain their own license obligations until a documented licensing decision is made.
