//! Chess-domain primitives backed by the MIT-licensed `cozy-chess` rules library.

pub use cozy_chess::{Board, GameStatus, Move};
use std::str::FromStr;

/// Parse a standard FEN position.
///
/// # Errors
/// Returns the underlying FEN parse error when the input is invalid.
pub fn parse_fen(fen: &str) -> Result<Board, cozy_chess::FenParseError> {
    Board::from_str(fen)
}

/// Return all legal moves in the current position.
#[must_use]
pub fn legal_moves(board: &Board) -> Vec<Move> {
    let mut moves = Vec::new();
    board.generate_moves(|piece_moves| {
        moves.extend(piece_moves);
        false
    });
    moves
}

/// Count leaf nodes using legal move generation.
#[must_use]
pub fn perft(board: &Board, depth: u8) -> u64 {
    if depth == 0 {
        return 1;
    }

    legal_moves(board)
        .into_iter()
        .map(|mv| {
            let mut child = board.clone();
            child.play(mv);
            perft(&child, depth - 1)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_position_has_twenty_legal_moves() {
        assert_eq!(legal_moves(&Board::startpos()).len(), 20);
    }

    #[test]
    fn initial_position_perft_matches_reference_counts() {
        let board = Board::startpos();
        let expected = [20, 400, 8_902, 197_281];
        for (index, nodes) in expected.into_iter().enumerate() {
            assert_eq!(
                perft(
                    &board,
                    u8::try_from(index + 1).expect("test depth fits in u8")
                ),
                nodes
            );
        }
    }

    #[test]
    fn endgame_perft_matches_reference_counts() {
        let board =
            parse_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1").expect("valid endgame FEN");
        assert_eq!(perft(&board, 1), 14);
        assert_eq!(perft(&board, 2), 191);
        assert_eq!(perft(&board, 3), 2_812);
    }

    #[test]
    fn fen_round_trip_preserves_position() {
        let original = Board::startpos();
        let parsed = parse_fen(&original.to_string()).expect("valid start FEN");
        assert_eq!(parsed, original);
    }

    #[test]
    fn illegal_move_is_rejected_without_panicking() {
        let mut board = Board::startpos();
        let illegal = "e2e5".parse::<Move>().expect("valid move notation");
        assert!(board.try_play(illegal).is_err());
        assert_eq!(board, Board::startpos());
    }

    #[test]
    fn checkmate_position_is_reported_as_won() {
        let board = parse_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1").expect("valid checkmate FEN");
        assert_eq!(board.status(), GameStatus::Won);
    }
}
