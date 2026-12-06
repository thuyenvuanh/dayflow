//! Bytes -> [`Document`].

use thiserror::Error;

use crate::document::{Component, Document, LineEnding, Node, Param, Property};

/// Structural problems only; odd individual lines never fail the parse.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseError {
    #[error("line {line}: expected BEGIN:VCALENDAR")]
    MissingCalendar { line: usize },
    #[error("line {line}: END:{found} does not match BEGIN:{expected}")]
    MismatchedEnd {
        line: usize,
        expected: String,
        found: String,
    },
    #[error("BEGIN:{name} on line {line} is never closed")]
    UnclosedComponent { name: String, line: usize },
    #[error("line {line}: more than one VCALENDAR")]
    MultipleCalendars { line: usize },
    #[error("line {line}: components nested deeper than {MAX_DEPTH}")]
    TooDeep { line: usize },
}

/// Real calendars nest 3 levels (VCALENDAR > VEVENT > VALARM). Capping it keeps
/// the recursive writer and `Drop` safe from hostile input.
const MAX_DEPTH: usize = 32;

/// One logical (unfolded) line plus the physical bytes it came from.
struct Logical<'a> {
    line: usize,
    raw: Vec<u8>,
    /// Unfolded text; `None` when it is not valid UTF-8.
    text: Option<&'a str>,
}

enum Parsed {
    Begin(String),
    End(String),
    Prop(Property),
}

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

fn strip_eol(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

fn is_blank(bytes: &[u8]) -> bool {
    bytes.iter().all(|b| b.is_ascii_whitespace())
}

impl Document {
    /// Parse an `.ics` body. `to_bytes()` of the result equals `bytes`.
    pub fn parse(bytes: &[u8]) -> Result<Self, ParseError> {
        let bom_len = if bytes.starts_with(BOM) { BOM.len() } else { 0 };
        let body = &bytes[bom_len..];

        let line_ending = match body.iter().position(|&b| b == b'\n') {
            Some(i) if i > 0 && body[i - 1] == b'\r' => LineEnding::CrLf,
            Some(_) => LineEnding::Lf,
            None => LineEnding::CrLf,
        };

        let unfolded = unfold(body);
        let logical: Vec<Logical> = unfolded
            .iter()
            .map(|(line, raw, text)| Logical {
                line: *line,
                raw: raw.clone(),
                text: std::str::from_utf8(text).ok(),
            })
            .collect();

        let mut prefix = bytes[..bom_len].to_vec();
        let mut stack: Vec<(Component, usize)> = Vec::new();
        let mut root: Option<Component> = None;
        let mut suffix = Vec::new();

        let mut iter = logical.into_iter();
        while let Some(l) = iter.next() {
            if stack.is_empty() {
                // Still looking for BEGIN:VCALENDAR.
                if is_blank(&l.raw) {
                    prefix.extend_from_slice(&l.raw);
                    continue;
                }
                match l.text.and_then(parse_content_line) {
                    Some(Parsed::Begin(name)) if name == "VCALENDAR" => {
                        stack.push((Component::new(name, l.raw), l.line));
                    }
                    _ => return Err(ParseError::MissingCalendar { line: l.line }),
                }
                continue;
            }

            match l.text.and_then(parse_content_line) {
                Some(Parsed::Begin(name)) => {
                    if name == "VCALENDAR" {
                        return Err(ParseError::MultipleCalendars { line: l.line });
                    }
                    if stack.len() >= MAX_DEPTH {
                        return Err(ParseError::TooDeep { line: l.line });
                    }
                    stack.push((Component::new(name, l.raw), l.line));
                }
                Some(Parsed::End(name)) => {
                    let Some((mut done, _)) = stack.pop() else {
                        continue;
                    };
                    if done.name != name {
                        return Err(ParseError::MismatchedEnd {
                            line: l.line,
                            expected: done.name,
                            found: name,
                        });
                    }
                    done.end_raw = l.raw;
                    match stack.last_mut() {
                        Some((parent, _)) => parent.children.push(Node::Component(done)),
                        None => {
                            root = Some(done);
                            for rest in iter.by_ref() {
                                if let Some(Parsed::Begin(n)) =
                                    rest.text.and_then(parse_content_line)
                                    && n == "VCALENDAR"
                                {
                                    return Err(ParseError::MultipleCalendars { line: rest.line });
                                }
                                suffix.extend_from_slice(&rest.raw);
                            }
                            break;
                        }
                    }
                }
                Some(Parsed::Prop(mut p)) => {
                    p.raw = Some(l.raw);
                    if let Some((top, _)) = stack.last_mut() {
                        top.children.push(Node::Property(p));
                    }
                }
                None => {
                    if let Some((top, _)) = stack.last_mut() {
                        top.children.push(Node::Raw(l.raw));
                    }
                }
            }
        }

        if let Some((open, line)) = stack.pop() {
            return Err(ParseError::UnclosedComponent {
                name: open.name,
                line,
            });
        }
        let root = root.ok_or(ParseError::MissingCalendar { line: 1 })?;
        Ok(Document {
            prefix,
            root,
            suffix,
            line_ending,
        })
    }
}

/// Group physical lines into logical lines.
/// Returns `(first line number, raw bytes, unfolded bytes)`.
fn unfold(body: &[u8]) -> Vec<(usize, Vec<u8>, Vec<u8>)> {
    let mut out: Vec<(usize, Vec<u8>, Vec<u8>)> = Vec::new();
    for (idx, phys) in body.split_inclusive(|&b| b == b'\n').enumerate() {
        let is_continuation = matches!(phys.first(), Some(b' ' | b'\t'));
        match out.last_mut() {
            Some((_, raw, text)) if is_continuation => {
                raw.extend_from_slice(phys);
                text.extend_from_slice(&strip_eol(phys)[1..]);
            }
            _ => out.push((idx + 1, phys.to_vec(), strip_eol(phys).to_vec())),
        }
    }
    out
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

/// Split `NAME *(";" param) ":" value`. `None` if the line is not a content line.
fn parse_content_line(s: &str) -> Option<Parsed> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_name_byte(b[i]) {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let name = s[..i].to_ascii_uppercase();
    let mut params = Vec::new();
    loop {
        match b.get(i) {
            Some(b':') => {
                let value = &s[i + 1..];
                if params.is_empty() && name == "BEGIN" {
                    return Some(Parsed::Begin(value.trim().to_ascii_uppercase()));
                }
                if params.is_empty() && name == "END" {
                    return Some(Parsed::End(value.trim().to_ascii_uppercase()));
                }
                return Some(Parsed::Prop(Property {
                    name,
                    params,
                    value: value.to_owned(),
                    raw: None,
                }));
            }
            Some(b';') => {
                i += 1;
                let start = i;
                while i < b.len() && is_name_byte(b[i]) {
                    i += 1;
                }
                if i == start || b.get(i) != Some(&b'=') {
                    return None;
                }
                let pname = s[start..i].to_ascii_uppercase();
                i += 1;
                let mut values = Vec::new();
                loop {
                    if b.get(i) == Some(&b'"') {
                        i += 1;
                        let vs = i;
                        while i < b.len() && b[i] != b'"' {
                            i += 1;
                        }
                        if i >= b.len() {
                            return None;
                        }
                        values.push(s[vs..i].to_owned());
                        i += 1;
                    } else {
                        let vs = i;
                        while i < b.len() && !matches!(b[i], b',' | b';' | b':' | b'"') {
                            i += 1;
                        }
                        values.push(s[vs..i].to_owned());
                    }
                    if b.get(i) == Some(&b',') {
                        i += 1;
                    } else {
                        break;
                    }
                }
                params.push(Param {
                    name: pname,
                    values,
                });
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(s: &str) -> Document {
        Document::parse(s.as_bytes()).expect("test input parses")
    }

    #[test]
    fn unfolds_space_and_tab() {
        let d = doc("BEGIN:VCALENDAR\r\nX-A:abc\r\n def\r\n\tghi\r\nEND:VCALENDAR\r\n");
        assert_eq!(
            d.root.property("X-A").map(Property::value),
            Some("abcdefghi")
        );
    }

    #[test]
    fn unfolds_inside_multibyte_char() {
        // "ế" is E1 BA BF; fold between the 2nd and 3rd byte.
        let bytes = b"BEGIN:VCALENDAR\r\nX-A:\xE1\xBA\r\n \xBF!\r\nEND:VCALENDAR\r\n".to_vec();
        let d = Document::parse(&bytes).expect("parses");
        assert_eq!(d.root.property("X-A").map(Property::value), Some("ế!"));
        assert_eq!(d.to_bytes(), bytes);
    }

    #[test]
    fn params_quoted_and_multi() {
        let d = doc(
            "BEGIN:VCALENDAR\r\nATTENDEE;CN=\"Doe; John: Jr.\";X-L=\"a,b\",c;X-E=:mailto:x\r\nEND:VCALENDAR\r\n",
        );
        let p = d.root.property("ATTENDEE").expect("present");
        assert_eq!(p.param("CN"), Some("Doe; John: Jr."));
        assert_eq!(p.params()[1].values, vec!["a,b", "c"]);
        assert_eq!(p.params()[2].values, vec![""]);
        assert_eq!(p.value(), "mailto:x");
    }

    #[test]
    fn lowercase_name_kept_in_raw() {
        let src = "BEGIN:VCALENDAR\r\nx-foo:bar\r\nEND:VCALENDAR\r\n";
        let d = doc(src);
        assert_eq!(d.root.property("X-FOO").map(Property::value), Some("bar"));
        assert_eq!(d.to_bytes(), src.as_bytes());
    }

    #[test]
    fn junk_lines_become_raw() {
        let src = "BEGIN:VCALENDAR\r\n!!! junk\r\n\r\nX-A;BAD:v\r\nEND:VCALENDAR\r\n";
        let d = doc(src);
        let raws = d
            .root
            .nodes()
            .iter()
            .filter(|n| matches!(n, Node::Raw(_)))
            .count();
        assert_eq!(raws, 3);
        assert_eq!(d.to_bytes(), src.as_bytes());
    }

    #[test]
    fn structural_errors() {
        assert_eq!(
            Document::parse(b"VERSION:2.0\r\n"),
            Err(ParseError::MissingCalendar { line: 1 })
        );
        assert_eq!(
            Document::parse(b""),
            Err(ParseError::MissingCalendar { line: 1 })
        );
        assert_eq!(
            Document::parse(b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nEND:VTODO\r\nEND:VCALENDAR\r\n"),
            Err(ParseError::MismatchedEnd {
                line: 3,
                expected: "VEVENT".into(),
                found: "VTODO".into()
            })
        );
        assert_eq!(
            Document::parse(b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nEND:VEVENT\r\n"),
            Err(ParseError::UnclosedComponent {
                name: "VCALENDAR".into(),
                line: 1
            })
        );
        assert_eq!(
            Document::parse(
                b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\nBEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n"
            ),
            Err(ParseError::MultipleCalendars { line: 3 })
        );
        assert_eq!(
            Document::parse(b"BEGIN:VCALENDAR\r\nBEGIN:VCALENDAR\r\n"),
            Err(ParseError::MultipleCalendars { line: 2 })
        );
    }

    #[test]
    fn deep_nesting_is_rejected_not_overflowed() {
        let mut src = String::from("BEGIN:VCALENDAR\r\n");
        for _ in 0..100_000 {
            src.push_str("BEGIN:X\r\n");
        }
        assert!(matches!(
            Document::parse(src.as_bytes()),
            Err(ParseError::TooDeep { .. })
        ));
    }

    #[test]
    fn bom_blank_prefix_and_suffix_kept() {
        let src = "\u{feff}\r\nBEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n\r\ntrailing\r\n";
        assert_eq!(doc(src).to_bytes(), src.as_bytes());
    }

    #[test]
    fn detects_line_ending() {
        assert_eq!(
            doc("BEGIN:VCALENDAR\nEND:VCALENDAR").line_ending(),
            LineEnding::Lf
        );
        assert_eq!(
            doc("BEGIN:VCALENDAR\r\nEND:VCALENDAR").line_ending(),
            LineEnding::CrLf
        );
    }
}
