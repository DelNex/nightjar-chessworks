//! Deterministic orchestration of two supervised UCI engines in a legal chess game.

use chess_domain::{Board, GameStatus, Move};
use chess_protocol::{Command, GoOptions, Message, Position};
use engine_adapter::{EngineError, EngineProcess};
use std::{
    fmt,
    str::FromStr,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineColor {
    White,
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameOutcome {
    WhiteWin,
    BlackWin,
    Draw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameRecord {
    pub outcome: GameOutcome,
    pub moves: Vec<Move>,
    pub final_fen: String,
}

#[derive(Debug)]
pub enum MatchError {
    Engine(EngineError),
    IllegalMove { color: EngineColor, mv: Move },
    NoMove { color: EngineColor },
    MoveLimit { limit: usize },
}

impl fmt::Display for MatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(error) => write!(f, "engine failure: {error}"),
            Self::IllegalMove { color, mv } => {
                write!(f, "{color:?} engine returned illegal move {mv}")
            }
            Self::NoMove { color } => {
                write!(f, "{color:?} engine returned no move in an ongoing game")
            }
            Self::MoveLimit { limit } => write!(f, "game exceeded the {limit}-move safety limit"),
        }
    }
}

impl std::error::Error for MatchError {}

impl From<EngineError> for MatchError {
    fn from(value: EngineError) -> Self {
        Self::Engine(value)
    }
}

/// Run one game. `white` and `black` are assigned by color, independent of engine identity.
/// The safety limit counts plies, not full move pairs.
///
/// # Errors
/// Returns an error for engine failures, illegal/no moves, or a safety-limit breach.
pub fn play_game(
    white: &mut EngineProcess,
    black: &mut EngineProcess,
    depth: u32,
    response_timeout: Duration,
    max_plies: usize,
) -> Result<GameRecord, MatchError> {
    let mut board = Board::startpos();
    let mut history = Vec::new();
    while board.status() == GameStatus::Ongoing {
        if history.len() >= max_plies {
            return Err(MatchError::MoveLimit { limit: max_plies });
        }
        let color = if board.side_to_move() == cozy_chess::Color::White {
            EngineColor::White
        } else {
            EngineColor::Black
        };
        let engine = match color {
            EngineColor::White => &mut *white,
            EngineColor::Black => &mut *black,
        };
        engine.send(&Command::Position(Position::Startpos {
            moves: history.clone(),
        }))?;
        engine.send(&Command::Go(GoOptions {
            depth: Some(depth),
            ..GoOptions::default()
        }))?;
        let deadline = Instant::now() + response_timeout;
        let best = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(MatchError::Engine(EngineError::Timeout("engine search")));
            }
            match engine.read_message(remaining)? {
                Message::BestMove { best, .. } => break best,
                Message::Info(_) | Message::Unknown(_) => {}
                other => {
                    return Err(MatchError::Engine(EngineError::UnexpectedMessage(
                        Box::new(other),
                    )));
                }
            }
        };
        let mv = best.ok_or(MatchError::NoMove { color })?;
        let mut next = board.clone();
        next.try_play(mv)
            .map_err(|_| MatchError::IllegalMove { color, mv })?;
        board = next;
        history.push(mv);
    }
    let outcome = match board.status() {
        GameStatus::Won if board.side_to_move() == cozy_chess::Color::White => {
            GameOutcome::BlackWin
        }
        GameStatus::Won => GameOutcome::WhiteWin,
        GameStatus::Drawn => GameOutcome::Draw,
        GameStatus::Ongoing => unreachable!("loop exits only after a terminal board"),
    };
    Ok(GameRecord {
        outcome,
        moves: history,
        final_fen: board.to_string(),
    })
}

/// Parse a UCI coordinate move for fixtures and external record ingestion.
///
/// # Errors
/// Returns the chess library parse error when the coordinate notation is invalid.
pub fn parse_uci_move(value: &str) -> Result<Move, cozy_chess::MoveParseError> {
    Move::from_str(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uci_move_notation() {
        assert_eq!(
            parse_uci_move("e2e4").expect("valid UCI move").to_string(),
            "e2e4"
        );
    }

    #[test]
    fn terminal_starting_position_is_not_misreported() {
        let board = chess_domain::parse_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1").expect("valid FEN");
        assert_eq!(board.status(), GameStatus::Won);
    }

    fn fake_engine(moves: &str) -> EngineProcess {
        let script = format!(
            "count=0; while IFS= read -r line; do case \"$line\" in uci) echo 'id name Fixture'; echo uciok;; isready) echo readyok;; go*) count=$((count+1)); set -- {moves}; eval \"mv=\\${{${{count}}}}\"; echo bestmove $mv;; quit) exit 0;; esac; done"
        );
        EngineProcess::launch("sh", ["-c", script.as_str()], Duration::from_secs(2))
            .expect("fake UCI engine launches")
    }

    #[test]
    fn rejects_illegal_move_before_updating_position() {
        let mut white = fake_engine("e2e5");
        let mut black = fake_engine("e7e5");
        let result = play_game(&mut white, &mut black, 1, Duration::from_secs(1), 10);
        assert!(matches!(
            result,
            Err(MatchError::IllegalMove {
                color: EngineColor::White,
                ..
            })
        ));
    }

    #[test]
    fn coordinates_both_engines_through_fools_mate() {
        let mut white = fake_engine("f2f3 g2g4");
        let mut black = fake_engine("e7e5 d8h4");
        let record = play_game(&mut white, &mut black, 1, Duration::from_secs(1), 10)
            .expect("both fixture engines play a complete game");
        assert_eq!(record.outcome, GameOutcome::BlackWin);
        assert_eq!(record.moves.len(), 4);
        assert!(record.final_fen.contains(" w "));
    }
}
