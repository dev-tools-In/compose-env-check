use serde::Serialize;
use std::collections::HashMap;

// Store only whether a value is nonempty. None means unset.
pub type Vars = HashMap<String, bool>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Missing,
    Empty,
    RequiredMissing,
    RequiredEmpty,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    pub variable: String,
    pub kind: Kind,
}

pub fn name_start(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphabetic()
}

pub fn check(
    input: &str,
    vars: &Vars,
    strict: bool,
    issues: &mut Vec<Problem>,
) -> Result<bool, &'static str> {
    evaluate(input, vars, strict, issues, 0)
}

// Only evaluate the selected branch. In particular an unused fallback must
// never turn an optional variable into a requirement.
fn evaluate(
    mut text: &str,
    vars: &Vars,
    strict: bool,
    issues: &mut Vec<Problem>,
    depth: usize,
) -> Result<bool, &'static str> {
    if depth > 64 {
        return Err("interpolation nesting exceeds 64 levels");
    }
    let mut nonempty = false;
    while let Some((prefix, rest)) = text.split_once('$') {
        nonempty |= !prefix.is_empty();
        if let Some(tail) = rest.strip_prefix('$') {
            nonempty = true;
            text = tail;
            continue;
        }
        let braced = rest.starts_with('{');
        let body = if braced { &rest[1..] } else { rest };
        if !body.bytes().next().is_some_and(name_start) {
            if braced {
                return Err("invalid variable name in interpolation");
            }
            nonempty = true;
            text = rest;
            continue;
        }
        let end = body
            .bytes()
            .take_while(|&b| name_start(b) || b.is_ascii_digit())
            .count();
        let (name, tail) = body.split_at(end);
        let value = vars.get(name).copied();
        let mut report = |kind| {
            issues.push(Problem {
                variable: name.to_owned(),
                kind,
            })
        };
        if !braced || tail.starts_with('}') {
            match value {
                None => report(Kind::Missing),
                Some(false) if strict => report(Kind::Empty),
                Some(v) => nonempty |= v,
            }
            text = if braced { &tail[1..] } else { tail };
            continue;
        }
        let colon = tail.starts_with(':');
        let op = tail.strip_prefix(':').unwrap_or(tail);
        let Some(operator @ (b'-' | b'+' | b'?')) = op.bytes().next() else {
            return Err("invalid interpolation operator or missing closing brace");
        };
        let (word, after) = split_argument(&op[1..])?;
        text = after;
        let present = value.is_some() && (!colon || value == Some(true));
        match (operator, present) {
            (b'?', false) => report(if value.is_some() {
                Kind::RequiredEmpty
            } else {
                Kind::RequiredMissing
            }),
            (b'+', false) => (),
            (b'-', false) | (b'+', true) => {
                nonempty |= evaluate(word, vars, strict, issues, depth + 1)?
            }
            _ => nonempty |= value.unwrap_or(false),
        }
    }
    Ok(nonempty || !text.is_empty())
}

fn split_argument(text: &str) -> Result<(&str, &str), &'static str> {
    let mut level = 0usize;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'{' => level += 1,
            b'}' if level == 0 => return Ok((&text[..i], &text[i + 1..])),
            b'}' => level -= 1,
            _ => (),
        }
    }
    Err("missing closing brace in interpolation")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_operators_for_unset_empty_and_nonempty() {
        let vars = Vars::from([("E".into(), false), ("V".into(), true)]);
        for (key, expected) in [
            ("U", [true, true, false, false, false, false]),
            ("E", [false, true, true, false, false, false]),
            ("V", [true, true, true, true, true, true]),
        ] {
            for (op, nonempty) in ["-", ":-", "+", ":+", "?", ":?"].into_iter().zip(expected) {
                let expression = format!("${{{key}{op}word}}");
                let mut issues = vec![];
                assert_eq!(
                    check(&expression, &vars, false, &mut issues),
                    Ok(nonempty),
                    "{expression}"
                );
                assert_eq!(
                    !issues.is_empty(),
                    (key == "U" && op.ends_with('?')) || (key == "E" && op == ":?"),
                    "{expression}"
                );
            }
        }
    }

    #[test]
    fn depth_is_bounded() {
        let input = "${A:-".repeat(100) + &"}".repeat(100);
        assert!(check(&input, &Vars::new(), false, &mut vec![]).is_err());
    }
}
