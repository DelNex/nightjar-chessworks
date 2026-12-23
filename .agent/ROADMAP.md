# Roadmap

## M1 — Foundation
- [ ] Establish Rust workspace, formatting, linting, CI, and project governance.
- [ ] Pin Stockfish and Lc0 upstream commits; record provenance and license obligations.
- [ ] Implement chess-domain validation and perft coverage, including special-rule positions.
- [x] Implement typed UCI command formatting and engine-output parsing.
- [x] Implement supervised engine processes, UCI/readiness deadlines, exit detection, separate stderr capture, graceful shutdown, and fake-engine integration tests.
- [ ] Add restart policy, bounded diagnostic retention, and platform-specific process/resource limits.
- [x] Implement alternating match control, legal-move enforcement, game termination, and safety limits.
- [ ] Add clock management and paired, color-balanced scheduling.
- [x] Export tagged UCI-coordinate game archives with engine identities, revisions, binary/network hashes, settings, and hardware metadata.
- [x] Derive and save replay-validated FEN snapshots.
- [ ] Add standard SAN PGN export and archive import/round-trip validation.
- [ ] Validate replay and baseline matches using recorded evidence.

## M2 — Evaluation and tournament
- [ ] Build paired, color-balanced tournament scheduling.
- [ ] Add tactical, positional, and endgame test suites.
- [ ] Add statistical comparison and promotion gates.

## M3 — Independent evolution
- [ ] Add isolated champion/challenger/archive tracks for each engine.
- [ ] Record mistakes, alternatives, opponent responses, and reproducible positions.
- [ ] Add controlled self-play and candidate evaluation workflows.
- [ ] Preserve all checkpoints, datasets, and experiment outcomes.

Milestones remain incomplete until required tests and evidence are present.
