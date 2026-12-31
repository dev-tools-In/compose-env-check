use crate::expand::{self, Problem, Vars};

pub fn load(
    input: &str,
    vars: &mut Vars,
    shell: &Vars,
    mut report: impl FnMut(usize, Problem),
) -> Result<(), (usize, &'static str)> {
    let mut lines = input.trim_start_matches('\u{feff}').lines().enumerate();
    while let Some((index, line)) = lines.next() {
        let at = index + 1;
        let line = line.trim_start();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line
            .strip_prefix("export")
            .filter(|s| s.starts_with(char::is_whitespace))
            .unwrap_or(line)
            .trim_start();
        let Some((name, raw)) = line.split_once(['=', ':']) else {
            if valid_key(line.trim()) {
                continue;
            }
            return Err((at, "expected a variable assignment"));
        };
        let name = name.trim();
        if !valid_key(name) {
            return Err((at, "invalid variable name"));
        }
        let value = raw.trim_start();
        let mut literal = false;
        let body = if let Some(quote @ ('\'' | '"')) = value.chars().next() {
            literal = quote == '\'';
            let mut buf = String::new();
            let mut part = &value[1..];
            loop {
                let mut escaped = false;
                let mut closed = false;
                for (i, ch) in part.char_indices() {
                    if !escaped && ch == quote {
                        let tail = part[i + 1..].trim_start();
                        if !tail.is_empty() && !tail.starts_with('#') {
                            return Err((at, "unexpected content after quote"));
                        }
                        closed = true;
                        break;
                    }
                    buf.push(ch);
                    escaped = !escaped && ch == '\\';
                }
                if closed {
                    break;
                }
                let Some((_, next)) = lines.next() else {
                    return Err((at, "unterminated quoted value"));
                };
                buf.push('\n');
                part = next;
            }
            buf
        } else {
            let comment = raw
                .match_indices('#')
                .find(|(i, _)| raw[..*i].ends_with(char::is_whitespace));
            raw[..comment.map_or(raw.len(), |(i, _)| i)]
                .trim()
                .to_owned()
        };
        let nonempty = if literal {
            !body.is_empty()
        } else {
            let mut issues = Vec::new();
            let result = expand::check(&body, vars, false, &mut issues).map_err(|why| (at, why))?;
            for problem in issues {
                report(at, problem);
            }
            result
        };
        if !shell.contains_key(name) {
            vars.insert(name.to_owned(), nonempty);
        }
    }
    Ok(())
}

fn valid_key(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| expand::name_start(b) || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comments_quotes_and_multiline() {
        let mut vars = Vars::new();
        load(
            "A= # empty\nB=#hash\nC='a\n$LITERAL'\nD: \"\"\nE=${D:-$B}",
            &mut vars,
            &Vars::new(),
            |_, _| panic!(),
        )
        .unwrap();
        for (key, expected) in [
            ("A", false),
            ("B", true),
            ("C", true),
            ("D", false),
            ("E", true),
        ] {
            assert_eq!(vars[key], expected, "{key}");
        }
    }
}
