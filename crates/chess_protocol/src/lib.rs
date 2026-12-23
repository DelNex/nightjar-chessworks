//! Typed UCI command formatting and engine-output parsing.

use chess_domain::Move;
use std::{fmt, str::FromStr};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Position {
    Startpos { moves: Vec<Move> },
    Fen { fen: String, moves: Vec<Move> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoOptions {
    pub ponder: bool,
    pub white_time_ms: Option<u64>,
    pub black_time_ms: Option<u64>,
    pub white_increment_ms: Option<u64>,
    pub black_increment_ms: Option<u64>,
    pub moves_to_go: Option<u32>,
    pub depth: Option<u32>,
    pub nodes: Option<u64>,
    pub move_time_ms: Option<u64>,
    pub infinite: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Uci,
    IsReady,
    NewGame,
    SetOption { name: String, value: Option<String> },
    Position(Position),
    Go(GoOptions),
    Stop,
    PonderHit,
    Quit,
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Uci => f.write_str("uci"),
            Self::IsReady => f.write_str("isready"),
            Self::NewGame => f.write_str("ucinewgame"),
            Self::Stop => f.write_str("stop"),
            Self::PonderHit => f.write_str("ponderhit"),
            Self::Quit => f.write_str("quit"),
            Self::SetOption { name, value } => {
                write!(f, "setoption name {name}")?;
                if let Some(value) = value {
                    write!(f, " value {value}")?;
                }
                Ok(())
            }
            Self::Position(position) => write_position(f, position),
            Self::Go(options) => write_go(f, options),
        }
    }
}

fn write_position(f: &mut fmt::Formatter<'_>, position: &Position) -> fmt::Result {
    let moves = match position {
        Position::Startpos { moves } => {
            f.write_str("position startpos")?;
            moves
        }
        Position::Fen { fen, moves } => {
            write!(f, "position fen {fen}")?;
            moves
        }
    };
    if !moves.is_empty() {
        f.write_str(" moves")?;
        for mv in moves {
            write!(f, " {mv}")?;
        }
    }
    Ok(())
}

fn write_go(f: &mut fmt::Formatter<'_>, go: &GoOptions) -> fmt::Result {
    f.write_str("go")?;
    if go.ponder {
        f.write_str(" ponder")?;
    }
    write_option(f, "wtime", go.white_time_ms)?;
    write_option(f, "btime", go.black_time_ms)?;
    write_option(f, "winc", go.white_increment_ms)?;
    write_option(f, "binc", go.black_increment_ms)?;
    write_option(f, "movestogo", go.moves_to_go)?;
    write_option(f, "depth", go.depth)?;
    write_option(f, "nodes", go.nodes)?;
    write_option(f, "movetime", go.move_time_ms)?;
    if go.infinite {
        f.write_str(" infinite")?;
    }
    Ok(())
}

fn write_option<T: fmt::Display>(
    f: &mut fmt::Formatter<'_>,
    name: &str,
    value: Option<T>,
) -> fmt::Result {
    if let Some(value) = value {
        write!(f, " {name} {value}")?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Score {
    pub centipawns: Option<i32>,
    pub mate_in: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Info {
    pub depth: Option<u32>,
    pub selective_depth: Option<u32>,
    pub multi_pv: Option<u32>,
    pub score: Option<Score>,
    pub nodes: Option<u64>,
    pub nodes_per_second: Option<u64>,
    pub time_ms: Option<u64>,
    pub principal_variation: Vec<Move>,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    UciOk,
    ReadyOk,
    IdName(String),
    IdAuthor(String),
    BestMove {
        best: Option<Move>,
        ponder: Option<Move>,
    },
    Info(Info),
    Option(String),
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    EmptyLine,
    MissingValue(&'static str),
    InvalidNumber { field: &'static str, value: String },
    InvalidMove(String),
    InvalidBestMove(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLine => f.write_str("empty UCI response"),
            Self::MissingValue(field) => write!(f, "missing value for {field}"),
            Self::InvalidNumber { field, value } => write!(f, "invalid {field}: {value}"),
            Self::InvalidMove(value) => write!(f, "invalid move in principal variation: {value}"),
            Self::InvalidBestMove(value) => write!(f, "invalid bestmove: {value}"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse one line emitted by a UCI engine.
///
/// # Errors
/// Returns an error when a recognized response contains malformed values.
pub fn parse_message(line: &str) -> Result<Message, ParseError> {
    let line = line.trim();
    let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
    match kind {
        "" => Err(ParseError::EmptyLine),
        "uciok" => Ok(Message::UciOk),
        "readyok" => Ok(Message::ReadyOk),
        "id" => Ok(parse_id(rest)),
        "bestmove" => parse_bestmove(rest),
        "info" => parse_info(rest),
        "option" => Ok(Message::Option(rest.to_owned())),
        _ => Ok(Message::Unknown(line.to_owned())),
    }
}

fn parse_id(rest: &str) -> Message {
    let (kind, value) = rest.split_once(' ').unwrap_or((rest, ""));
    match kind {
        "name" => Message::IdName(value.to_owned()),
        "author" => Message::IdAuthor(value.to_owned()),
        _ => Message::Unknown(format!("id {rest}")),
    }
}

fn parse_bestmove(rest: &str) -> Result<Message, ParseError> {
    let mut parts = rest.split_whitespace();
    let token = parts.next().ok_or(ParseError::MissingValue("bestmove"))?;
    let best = if matches!(token, "0000" | "(none)") {
        None
    } else {
        Some(
            token
                .parse()
                .map_err(|_| ParseError::InvalidBestMove(token.to_owned()))?,
        )
    };
    let ponder = match parts.next() {
        Some("ponder") => Some(parse_move(
            parts
                .next()
                .ok_or(ParseError::MissingValue("ponder move"))?,
        )?),
        _ => None,
    };
    Ok(Message::BestMove { best, ponder })
}

fn parse_move(value: &str) -> Result<Move, ParseError> {
    Move::from_str(value).map_err(|_| ParseError::InvalidMove(value.to_owned()))
}

fn parse_info(rest: &str) -> Result<Message, ParseError> {
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut info = Info {
        raw: rest.to_owned(),
        ..Info::default()
    };
    let mut index = 0;
    while index < tokens.len() {
        let key = tokens[index];
        index += 1;
        match key {
            "depth" => info.depth = Some(number(next(&tokens, &mut index, "depth")?, "depth")?),
            "seldepth" => {
                info.selective_depth =
                    Some(number(next(&tokens, &mut index, "seldepth")?, "seldepth")?);
            }
            "multipv" => {
                info.multi_pv = Some(number(next(&tokens, &mut index, "multipv")?, "multipv")?);
            }
            "nodes" => info.nodes = Some(number(next(&tokens, &mut index, "nodes")?, "nodes")?),
            "nps" => {
                info.nodes_per_second = Some(number(next(&tokens, &mut index, "nps")?, "nps")?);
            }
            "time" => info.time_ms = Some(number(next(&tokens, &mut index, "time")?, "time")?),
            "score" => info.score = Some(parse_score(&tokens, &mut index)?),
            "pv" => {
                for token in &tokens[index..] {
                    info.principal_variation.push(parse_move(token)?);
                }
                break;
            }
            _ => {}
        }
    }
    Ok(Message::Info(info))
}

fn next<'a>(
    tokens: &'a [&str],
    index: &mut usize,
    field: &'static str,
) -> Result<&'a str, ParseError> {
    let value = tokens
        .get(*index)
        .copied()
        .ok_or(ParseError::MissingValue(field))?;
    *index += 1;
    Ok(value)
}

fn number<T: FromStr>(value: &str, field: &'static str) -> Result<T, ParseError> {
    value.parse().map_err(|_| ParseError::InvalidNumber {
        field,
        value: value.to_owned(),
    })
}

fn parse_score(tokens: &[&str], index: &mut usize) -> Result<Score, ParseError> {
    let kind = next(tokens, index, "score type")?;
    let value = next(tokens, index, "score value")?;
    match kind {
        "cp" => Ok(Score {
            centipawns: Some(number(value, "score cp")?),
            mate_in: None,
        }),
        "mate" => Ok(Score {
            centipawns: None,
            mate_in: Some(number(value, "score mate")?),
        }),
        _ => Err(ParseError::InvalidNumber {
            field: "score type",
            value: kind.to_owned(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_basic_commands() {
        assert_eq!(Command::Uci.to_string(), "uci");
        assert_eq!(Command::IsReady.to_string(), "isready");
        assert_eq!(Command::NewGame.to_string(), "ucinewgame");
        assert_eq!(Command::Quit.to_string(), "quit");
    }

    #[test]
    fn formats_position_and_moves() {
        let moves = vec!["e2e4".parse().unwrap(), "e7e5".parse().unwrap()];
        let command = Command::Position(Position::Startpos { moves });
        assert_eq!(command.to_string(), "position startpos moves e2e4 e7e5");
    }

    #[test]
    fn formats_go_options() {
        let go = GoOptions {
            white_time_ms: Some(60_000),
            black_time_ms: Some(60_000),
            depth: Some(12),
            ..GoOptions::default()
        };
        assert_eq!(
            Command::Go(go).to_string(),
            "go wtime 60000 btime 60000 depth 12"
        );
    }

    #[test]
    fn parses_engine_identity() {
        assert_eq!(
            parse_message("id name Example Engine").unwrap(),
            Message::IdName("Example Engine".into())
        );
    }

    #[test]
    fn parses_bestmove_and_ponder() {
        let message = parse_message("bestmove e2e4 ponder e7e5").unwrap();
        assert!(matches!(
            message,
            Message::BestMove {
                best: Some(_),
                ponder: Some(_)
            }
        ));
    }

    #[test]
    fn parses_no_legal_move() {
        assert_eq!(
            parse_message("bestmove (none)").unwrap(),
            Message::BestMove {
                best: None,
                ponder: None
            }
        );
    }

    #[test]
    fn parses_info_score_and_pv() {
        let message = parse_message(
            "info depth 14 seldepth 20 score cp 32 nodes 9000 nps 100000 time 90 pv e2e4 e7e5",
        )
        .unwrap();
        let Message::Info(info) = message else {
            panic!("expected info")
        };
        assert_eq!(info.depth, Some(14));
        assert_eq!(info.score.unwrap().centipawns, Some(32));
        assert_eq!(info.principal_variation.len(), 2);
    }

    #[test]
    fn parses_mate_score() {
        let Message::Info(info) = parse_message("info depth 8 score mate -3").unwrap() else {
            panic!("expected info")
        };
        assert_eq!(info.score.unwrap().mate_in, Some(-3));
    }

    #[test]
    fn rejects_malformed_bestmove_and_numbers() {
        assert!(parse_message("bestmove nonsense").is_err());
        assert!(parse_message("bestmove e2e4 ponder").is_err());
        assert!(parse_message("info depth nope").is_err());
    }

    #[test]
    fn preserves_unknown_engine_output() {
        assert_eq!(
            parse_message("copyprotection checking").unwrap(),
            Message::Unknown("copyprotection checking".into())
        );
    }
}
