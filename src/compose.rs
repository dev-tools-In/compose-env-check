use crate::expand::{self, Problem, Vars};
use saphyr_parser::{Event, Parser};

enum Frame {
    Sequence,
    Mapping { next_is_key: bool },
}

// Walk the event stream so we can report source lines and avoid expanding aliases.
// A scalar anchor is checked once at its definition.
pub fn scan(
    input: &str,
    vars: &Vars,
    strict: bool,
    mut report: impl FnMut(usize, Problem),
) -> Result<(), (usize, &'static str)> {
    let mut frames = Vec::new();
    let mut seen = false;
    for event in Parser::new_from_str(input.trim_start_matches('\u{feff}')) {
        let (event, span) = event.map_err(|e| (e.marker().line(), "invalid YAML"))?;
        let at = span.start.line();
        match event {
            Event::MappingEnd | Event::SequenceEnd => {
                frames.pop();
                continue;
            }
            Event::MappingStart(..)
            | Event::SequenceStart(..)
            | Event::Scalar(..)
            | Event::Alias(_) => (),
            _ => continue,
        }
        if frames.is_empty() {
            if !matches!(event, Event::MappingStart(..)) {
                return Err((at, "expected a YAML mapping"));
            }
            seen = true;
        }
        if let Some(Frame::Mapping { next_is_key }) = frames.last_mut() {
            let key = *next_is_key;
            *next_is_key = !key;
            if key {
                if !matches!(event, Event::Scalar(..)) {
                    return Err((at, "expected a scalar mapping key"));
                }
                continue;
            }
        }
        match event {
            Event::MappingStart(..) => frames.push(Frame::Mapping { next_is_key: true }),
            Event::SequenceStart(..) => frames.push(Frame::Sequence),
            Event::Scalar(value, ..) if value.contains('$') => {
                let mut issues = Vec::new();
                expand::check(&value, vars, strict, &mut issues).map_err(|why| (at, why))?;
                for problem in issues {
                    report(at, problem);
                }
            }
            _ => (),
        }
    }
    if !seen {
        return Err((1, "empty Compose file"));
    }
    Ok(())
}
