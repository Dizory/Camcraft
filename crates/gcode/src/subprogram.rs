//! Local O programs in one NC file. Provenance: FANUC B-64304EN/03 §13.3
//! (M98/M99), limited to separate call/return blocks and explicit L repeats (#2225).

use std::collections::HashMap;

use crate::block::{decode_block, DecodedBlock, StopOrEnd};
use crate::interp::{check_move_budget, Interpreter};
use crate::lexer::{ParsedLine, Word};
use crate::types::{GcodeError, ParseOptions};

const MAX_STEPS: usize = 100_000;
const MAX_DEPTH: usize = 10;

fn syntax(line: usize, message: impl Into<String>) -> GcodeError {
    GcodeError::Syntax { line, message: message.into() }
}

fn limit(line: usize) -> GcodeError {
    GcodeError::OutOfRange { line, message: format!("M98 program exceeds the {MAX_STEPS}-step budget") }
}

fn is_m(word: &Word, code: u32) -> bool {
    word.letter == 'M' && word.code.as_ref().is_some_and(|c| c.major == code)
}

pub(crate) fn is_call(parsed: &ParsedLine) -> bool {
    parsed.words.iter().any(|w| is_m(w, 98))
}

enum Action {
    Block(Box<DecodedBlock>),
    Call { target: u32, repeats: u32 },
    Return,
}

fn positive(line: usize, word: &Word) -> Result<u32, GcodeError> {
    // Read the original digits: a fractional literal can round to an integer as f64.
    word.raw.get(1..)
        .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&n| n > 0)
        .ok_or_else(|| syntax(line, format!("M98 requires a positive integer for {}", word.letter)))
}

fn action(parsed: &ParsedLine, options: &ParseOptions) -> Result<Action, GcodeError> {
    let line = parsed.line;
    let words = &parsed.words;
    if words.iter().any(|w| is_m(w, 99)) {
        if words.len() != 1 {
            return Err(syntax(line, "only a standalone M99 return is supported"));
        }
        return Ok(Action::Return);
    }
    if !is_call(parsed) {
        return Ok(Action::Block(Box::new(decode_block(parsed, options)?)));
    }
    let mut target = None;
    let mut repeats = None;
    let mut call = false;
    for w in words {
        match w.letter {
            'M' if !call && is_m(w, 98) => call = true,
            'P' if target.is_none() => target = Some(positive(line, w)?),
            'L' if repeats.is_none() => repeats = Some(positive(line, w)?),
            _ => return Err(syntax(line, format!("unexpected {} on M98 P... [L...]", w.raw))),
        }
    }
    let target = target.ok_or_else(|| syntax(line, "M98 needs a P program number"))?;
    // P50001 can mean five calls to O0001. Never guess that it means O50001.
    if target > 9999 {
        return Err(syntax(line, "M98 packed repeats and extended program numbers are unsupported"));
    }
    Ok(Action::Call { target, repeats: repeats.unwrap_or(1) })
}

struct Program {
    code: Vec<(usize, Action)>,
    starts: HashMap<u32, usize>,
}

impl Program {
    /// Only the first call needs look-ahead. Store one copy of each block, never
    /// unroll repeated calls into text. A definition cannot fall into another.
    fn read(
        main: Option<u32>,
        lines: impl Iterator<Item = Result<ParsedLine, GcodeError>>,
        options: &ParseOptions,
    ) -> Result<Self, GcodeError> {
        let mut code = Vec::new();
        let mut starts = HashMap::new();
        let mut sub = None;
        let mut closed = false;
        for parsed in lines {
            let parsed = parsed?;
            let line = parsed.line;
            if let Some(number) = parsed.program_number {
                if !closed {
                    return Err(syntax(line, "expected M2/M30 or M99 before the next O program"));
                }
                if number == 0 || number > 9999 {
                    return Err(syntax(line, "M98 local O number must be in 1..9999"));
                }
                if main == Some(number) || starts.insert(number, code.len()).is_some() {
                    return Err(syntax(line, format!("duplicate O{number} program")));
                }
                sub = Some((number, line));
                closed = false;
                continue;
            }
            if parsed.words.is_empty() {
                if parsed.is_percent && !closed {
                    return Err(syntax(line, "unexpected % before M2/M30 or M99"));
                }
                continue;
            }
            if closed {
                return Err(syntax(line, "expected an O program after M2/M30 or M99"));
            }
            let op = action(&parsed, options)?;
            match &op {
                Action::Return => {
                    if sub.is_none() {
                        return Err(syntax(line, "M99 without a subprogram call"));
                    }
                    closed = true;
                }
                Action::Block(b) if matches!(b.stop_or_end, Some(StopOrEnd::EndM2 | StopOrEnd::EndM30)) => {
                    if sub.is_some() {
                        return Err(syntax(line, "expected M99 in subprogram, found M2/M30"));
                    }
                    closed = true;
                }
                _ => {}
            }
            if code.len() >= MAX_STEPS {
                return Err(limit(line));
            }
            code.push((line, op));
        }
        if let Some((number, line)) = sub && !closed {
            return Err(syntax(line, format!("O{number} is missing M99")));
        }
        Ok(Self { code, starts })
    }
}

struct Frame {
    start: usize,
    resume: usize,
    remaining: u32,
}

/// Run against the same modal state and section builder as the caller. Returning
/// restores the instruction pointer only. A source line can emit moves many times.
pub(crate) fn execute(
    interp: &mut Interpreter<'_>,
    main: Option<u32>,
    lines: impl Iterator<Item = Result<ParsedLine, GcodeError>>,
    mut steps: usize,
) -> Result<usize, GcodeError> {
    let program = Program::read(main, lines, interp.options)?;
    let mut stack: Vec<Frame> = Vec::new();
    let mut pc = 0;
    // A block can expand a whole canned cycle. Bound that work independently
    // of the control-flow budget, including for callers without a move limit.
    let moves = interp.max_moves.unwrap_or(MAX_STEPS).min(MAX_STEPS);
    interp.max_moves = Some(moves);
    while let Some((line, op)) = program.code.get(pc) {
        let line = *line;
        if steps >= MAX_STEPS {
            return Err(limit(line));
        }
        steps += 1;
        pc += 1;
        match op {
            Action::Call { target, repeats } => {
                let Some(&start) = program.starts.get(target) else {
                    return Err(syntax(line, format!("M98 cannot find local O{target}")));
                };
                if stack.len() >= MAX_DEPTH {
                    return Err(syntax(line, format!("M98 exceeds {MAX_DEPTH} call levels")));
                }
                if stack.iter().any(|f| f.start == start) {
                    return Err(syntax(line, format!("recursive M98 call to O{target}")));
                }
                stack.push(Frame { start, resume: pc, remaining: *repeats });
                pc = start;
            }
            Action::Return => {
                let Some(frame) = stack.last_mut() else {
                    return Err(syntax(line, "M99 without a subprogram call"));
                };
                if frame.remaining > 1 {
                    frame.remaining -= 1;
                    pc = frame.start;
                } else {
                    pc = frame.resume;
                    stack.pop();
                }
            }
            Action::Block(block) => {
                interp.step_block(block)?;
                check_move_budget(line, interp.move_work(), moves)?;
                if matches!(block.stop_or_end, Some(StopOrEnd::EndM2 | StopOrEnd::EndM30)) {
                    return Ok(line);
                }
            }
        }
    }
    Err(syntax(program.code.last().map_or(1, |b| b.0), "M98 main program is missing M2/M30"))
}
