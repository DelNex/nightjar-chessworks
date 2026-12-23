//! Persistent, replayable records for Nightjar Chessworks games.

use cozy_chess::{Board, Move};
use match_controller::{GameOutcome, GameRecord};
use std::{fmt, fmt::Write as _, fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineIdentity {
    pub name: String,
    pub source_revision: String,
    pub binary_sha256: String,
    pub network_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchMetadata {
    pub event: String,
    pub date: String,
    pub white: EngineIdentity,
    pub black: EngineIdentity,
    pub depth: u32,
    pub compute_budget_ms: Option<u64>,
    pub hardware: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredGame {
    pub metadata: MatchMetadata,
    pub record: GameRecord,
    pub positions: Vec<String>,
}

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    InvalidMove { ply: usize, notation: String },
    FinalPositionMismatch { expected: String, actual: String },
    InvalidRecord(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "storage I/O error: {error}"),
            Self::InvalidMove { ply, notation } => {
                write!(f, "invalid move at ply {ply}: {notation}")
            }
            Self::FinalPositionMismatch { expected, actual } => {
                write!(f, "final FEN mismatch: expected {expected}, got {actual}")
            }
            Self::InvalidRecord(reason) => write!(f, "invalid game record: {reason}"),
        }
    }
}

impl std::error::Error for StorageError {}
impl From<io::Error> for StorageError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl StoredGame {
    /// Build a stored game and derive every intermediate position by legal replay.
    ///
    /// # Errors
    /// Returns an error if any recorded move is illegal or the final FEN does not match.
    pub fn new(metadata: MatchMetadata, record: GameRecord) -> Result<Self, StorageError> {
        let positions = replay_positions(&record.moves, &record.final_fen)?;
        Ok(Self {
            metadata,
            record,
            positions,
        })
    }

    /// Export a PGN-style archive using explicit UCI coordinate notation.
    /// The custom `MoveNotation` tag prevents SAN consumers from mistaking the movetext.
    #[must_use]
    pub fn to_pgn(&self) -> String {
        let result = match self.record.outcome {
            GameOutcome::WhiteWin => "1-0",
            GameOutcome::BlackWin => "0-1",
            GameOutcome::Draw => "1/2-1/2",
        };
        let mut output = String::new();
        let tags = [
            ("Event", self.metadata.event.as_str()),
            ("Date", self.metadata.date.as_str()),
            ("White", self.metadata.white.name.as_str()),
            ("Black", self.metadata.black.name.as_str()),
            ("Result", result),
            ("MoveNotation", "UCI"),
            (
                "WhiteRevision",
                self.metadata.white.source_revision.as_str(),
            ),
            (
                "BlackRevision",
                self.metadata.black.source_revision.as_str(),
            ),
            (
                "WhiteBinarySHA256",
                self.metadata.white.binary_sha256.as_str(),
            ),
            (
                "BlackBinarySHA256",
                self.metadata.black.binary_sha256.as_str(),
            ),
            ("Hardware", self.metadata.hardware.as_str()),
        ];
        for (key, value) in tags {
            let _ = writeln!(output, "[{key} \"{}\"]", escape_tag(value));
        }
        let _ = writeln!(output, "[Depth \"{}\"]", self.metadata.depth);
        if let Some(hash) = &self.metadata.white.network_sha256 {
            let _ = writeln!(output, "[WhiteNetworkSHA256 \"{}\"]", escape_tag(hash));
        }
        if let Some(hash) = &self.metadata.black.network_sha256 {
            let _ = writeln!(output, "[BlackNetworkSHA256 \"{}\"]", escape_tag(hash));
        }
        if let Some(budget) = self.metadata.compute_budget_ms {
            let _ = writeln!(output, "[ComputeBudgetMs \"{budget}\"]");
        }
        for (index, mv) in self.record.moves.iter().enumerate() {
            if index % 2 == 0 {
                if index > 0 {
                    output.push(' ');
                }
                let _ = write!(output, "{}.", index / 2 + 1);
            }
            let _ = write!(output, " {mv}");
        }
        let _ = writeln!(output, " {result}");
        output
    }

    /// Atomically replace the destination with the complete PGN archive.
    ///
    /// # Errors
    /// Returns an error if the temporary file cannot be written or renamed.
    pub fn save_pgn(&self, path: &Path) -> Result<(), StorageError> {
        let temp = path.with_extension("pgn.tmp");
        fs::write(&temp, self.to_pgn())?;
        fs::rename(temp, path)?;
        Ok(())
    }

    /// Save the initial position and every subsequent FEN snapshot as newline-delimited text.
    ///
    /// # Errors
    /// Returns an error if the snapshot file cannot be written or renamed.
    pub fn save_fens(&self, path: &Path) -> Result<(), StorageError> {
        let temp = path.with_extension("fen.tmp");
        let content = self.positions.join("\n") + "\n";
        fs::write(&temp, content)?;
        fs::rename(temp, path)?;
        Ok(())
    }
}

/// Replay moves from the initial position and return FEN snapshots, including the start.
///
/// # Errors
/// Returns an error on an illegal move or a mismatch with the claimed final FEN.
pub fn replay_positions(moves: &[Move], final_fen: &str) -> Result<Vec<String>, StorageError> {
    let mut board = Board::startpos();
    let mut positions = vec![board.to_string()];
    for (index, mv) in moves.iter().enumerate() {
        board.try_play(*mv).map_err(|_| StorageError::InvalidMove {
            ply: index + 1,
            notation: mv.to_string(),
        })?;
        positions.push(board.to_string());
    }
    if board.to_string() != final_fen {
        return Err(StorageError::FinalPositionMismatch {
            expected: final_fen.to_owned(),
            actual: board.to_string(),
        });
    }
    Ok(positions)
}

fn escape_tag(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn fixture() -> StoredGame {
        let moves = ["f2f3", "e7e5", "g2g4", "d8h4"]
            .iter()
            .map(|value| Move::from_str(value).expect("fixture move parses"))
            .collect::<Vec<_>>();
        let final_fen = "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3";
        let record = GameRecord {
            outcome: GameOutcome::BlackWin,
            moves,
            final_fen: final_fen.to_owned(),
        };
        let engine = |name: &str| EngineIdentity {
            name: name.to_owned(),
            source_revision: "abc123".to_owned(),
            binary_sha256: "deadbeef".to_owned(),
            network_sha256: None,
        };
        StoredGame::new(
            MatchMetadata {
                event: "Fixture".to_owned(),
                date: "2026.12.23".to_owned(),
                white: engine("Best Bot"),
                black: engine("Counterself"),
                depth: 4,
                compute_budget_ms: Some(1000),
                hardware: "test".to_owned(),
            },
            record,
        )
        .expect("fixture replays")
    }

    #[test]
    fn replay_records_start_and_every_resulting_position() {
        let game = fixture();
        assert_eq!(game.positions.len(), 5);
        assert_eq!(
            game.positions.last().expect("final position"),
            &game.record.final_fen
        );
    }

    #[test]
    fn exports_engine_provenance_and_explicit_uci_notation() {
        let pgn = fixture().to_pgn();
        assert!(pgn.contains("[MoveNotation \"UCI\"]"));
        assert!(pgn.contains("[WhiteRevision \"abc123\"]"));
        assert!(pgn.contains("1. f2f3 e7e5 2. g2g4 d8h4 0-1"));
    }

    #[test]
    fn rejects_illegal_replay_move() {
        let mv = Move::from_str("e2e5").expect("coordinate syntax parses");
        assert!(matches!(
            replay_positions(&[mv], &Board::startpos().to_string()),
            Err(StorageError::InvalidMove { ply: 1, .. })
        ));
    }

    #[test]
    fn rejects_wrong_final_fen() {
        let mv = Move::from_str("e2e4").expect("coordinate syntax parses");
        assert!(matches!(
            replay_positions(&[mv], &Board::startpos().to_string()),
            Err(StorageError::FinalPositionMismatch { .. })
        ));
    }
}
