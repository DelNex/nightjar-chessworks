# Decisions

## D001 — Two independent engine lineages
Best Bot and Counterself evolve independently. Shared infrastructure is limited to orchestration, validation, storage, and evaluation.

## D002 — Native engine build systems
The Rust workspace supervises Stockfish and Leela Chess Zero through UCI subprocesses. It does not replace their native C++ build systems.

## D003 — Color-balanced competition
Both engines play both colors. Direct comparisons use paired games and equal, recorded compute budgets.

## D004 — Evidence-based promotion
No candidate becomes champion based on a small or unreproducible sample. Promotion requires correctness checks and statistically meaningful tournament evidence.

## D005 — Licensing is provenance-aware
Pin upstream revisions and record each component's license and network/data provenance before redistribution. No project-wide license is declared until reviewed.
