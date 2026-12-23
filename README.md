# Nightjar Chessworks

An experimental chess-engine competition where two independently evolving engines challenge, analyze, and improve against each other.

## Project goal

Build a reproducible environment for two distinct chess engines to compete, learn from verified results, and improve over time. The project will preserve each engine's code, weights, checkpoints, datasets, and experiment history independently.

## Engine pair

- **Best Bot** — Stockfish-based engine using alpha-beta search and NNUE evaluation.
- **Counterself** — Leela Chess Zero-based engine using neural policy/value evaluation and Monte Carlo Tree Search (MCTS/PUCT).

These are starting points, not claims that either engine has already been modified or trained by this project.

## Architecture

A Rust workspace will provide shared orchestration and experiment infrastructure while the upstream engines retain their native build systems. Engines will communicate through the UCI protocol as supervised subprocesses.

Planned workspace areas:

- `crates/chess_domain` — positions, rules, and legal-move validation.
- `crates/chess_protocol` — UCI protocol handling.
- `crates/engine_adapter` — engine process adapters and supervision.
- `crates/match_controller` — clocks, turns, and game lifecycle.
- `crates/game_storage` — PGN, FEN, and match metadata.
- `crates/evaluation` — position and game analysis.
- `crates/tournament` — paired, color-balanced competitions.
- `crates/resource_manager` — controlled compute budgets.
- `crates/experiment_registry` — reproducibility and experiment records.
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

**Planning / foundation stage.** The repository and initial architecture notes exist. Engine integration, match orchestration, tests, and training/evolution workflows are not yet implemented. Milestones will only be marked complete after their validation evidence is recorded.

## Upstream projects

- [Stockfish](https://github.com/official-stockfish/Stockfish)
- [Leela Chess Zero](https://github.com/LeelaChessZero/lc0)

Before integrating either engine, pin exact upstream commits, record build and network provenance, and review the applicable licenses. Do not assume that this repository's future code or bundled artifacts share one license without checking their origins.

## License

No project-wide license has been selected yet. Upstream engines and third-party components retain their own license obligations until a documented licensing decision is made.
