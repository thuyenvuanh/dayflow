//! [`Document`] -> bytes, including folding of rebuilt properties.

use crate::document::{Component, Document, LineEnding, Node, Param, Property};

/// Maximum octets per physical line, excluding the line ending (RFC 5545 §3.1).
const FOLD_AT: usize = 75;

impl Document {
    /// Serialise. Untouched nodes come out byte-for-byte as they were read.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.prefix.clone();
        self.root.write_into(&mut out, self.line_ending);
        out.extend_from_slice(&self.suffix);
        out
    }
}

impl Component {
    fn write_into(&self, out: &mut Vec<u8>, le: LineEnding) {
        out.extend_from_slice(&self.begin_raw);
        for node in &self.children {
            match node {
                Node::Property(p) => p.write_into(out, le),
                Node::Component(c) => c.write_into(out, le),
                Node::Raw(raw) => out.extend_from_slice(raw),
            }
        }
        out.extend_from_slice(&self.end_raw);
    }
}

impl Property {
    fn write_into(&self, out: &mut Vec<u8>, le: LineEnding) {
        match &self.raw {
            Some(raw) => out.extend_from_slice(raw),
            None => fold_into(self.to_line().as_bytes(), out, le),
        }
    }

    /// Unfolded `NAME;PARAM=v:value`.
    fn to_line(&self) -> String {
        let mut line = self.name.clone();
        for p in &self.params {
            push_param(&mut line, p);
        }
        line.push(':');
        // The value is already escaped, so a raw line break can only be a
        // caller bug; never let it split the line (content injection).
        line.push_str(
            &self
                .value
                .replace("\r\n", "\\n")
                .replace(['\r', '\n'], "\\n"),
        );
        line
    }
}

fn push_param(line: &mut String, p: &Param) {
    line.push(';');
    line.push_str(&p.name);
    line.push('=');
    for (i, v) in p.values.iter().enumerate() {
        if i > 0 {
            line.push(',');
        }
        // A double quote cannot be represented inside a quoted value.
        let v = v.replace('"', "");
        if v.contains([':', ';', ',']) {
            line.push('"');
            line.push_str(&v);
            line.push('"');
        } else {
            line.push_str(&v);
        }
    }
}

/// Fold at 75 octets without splitting a UTF-8 character; continuation lines
/// start with one space (which counts toward their 75).
fn fold_into(line: &[u8], out: &mut Vec<u8>, le: LineEnding) {
    let mut rest = line;
    let mut limit = FOLD_AT;
    loop {
        if rest.len() <= limit {
            out.extend_from_slice(rest);
            out.extend_from_slice(le.as_bytes());
            return;
        }
        let mut cut = limit;
        // `line` comes from a `String`, so continuation bytes are 0b10xxxxxx.
        while cut > 0 && (rest[cut] & 0xC0) == 0x80 {
            cut -= 1;
        }
        if cut == 0 {
            // Unreachable for valid UTF-8 (a char is at most 4 bytes), but never loop forever.
            cut = limit;
        }
        out.extend_from_slice(&rest[..cut]);
        out.extend_from_slice(le.as_bytes());
        out.push(b' ');
        rest = &rest[cut..];
        limit = FOLD_AT - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(doc: &Document) -> Vec<Vec<u8>> {
        doc.to_bytes()
            .split_inclusive(|&b| b == b'\n')
            .map(<[u8]>::to_vec)
            .collect()
    }

    fn base() -> Document {
        Document::parse(
            b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Old\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        )
        .expect("parses")
    }

    #[test]
    fn short_dirty_line_not_folded() {
        let mut d = base();
        let ev = d.root.components_named_mut("VEVENT").next().expect("event");
        ev.property_mut("SUMMARY")
            .expect("summary")
            .set_value("New".into());
        assert_eq!(
            d.to_bytes(),
            b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:New\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
    }

    #[test]
    fn long_line_folds_at_75_octets() {
        let mut d = base();
        let ev = d.root.components_named_mut("VEVENT").next().expect("event");
        ev.property_mut("SUMMARY")
            .expect("summary")
            .set_value("x".repeat(200));
        for l in lines(&d) {
            assert!(strip(&l).len() <= 75, "line too long: {l:?}");
        }
        let re = Document::parse(&d.to_bytes()).expect("re-parses");
        let ev = re.root.components_named("VEVENT").next().expect("event");
        assert_eq!(
            ev.property("SUMMARY").map(Property::value),
            Some("x".repeat(200).as_str())
        );
    }

    fn strip(l: &[u8]) -> &[u8] {
        let l = l.strip_suffix(b"\n").unwrap_or(l);
        l.strip_suffix(b"\r").unwrap_or(l)
    }

    #[test]
    fn folding_never_splits_utf8() {
        let mut d = base();
        let ev = d.root.components_named_mut("VEVENT").next().expect("event");
        let text = "Họp kế hoạch ".repeat(30);
        ev.property_mut("SUMMARY")
            .expect("summary")
            .set_value(text.clone());
        let bytes = d.to_bytes();
        for l in lines(&d) {
            assert!(strip(&l).len() <= 75);
            assert!(std::str::from_utf8(strip(&l)).is_ok(), "split char: {l:?}");
        }
        let re = Document::parse(&bytes).expect("re-parses");
        let ev = re.root.components_named("VEVENT").next().expect("event");
        assert_eq!(
            ev.property("SUMMARY").map(Property::value),
            Some(text.as_str())
        );
    }

    #[test]
    fn dirty_line_uses_document_line_ending() {
        let mut d = Document::parse(
            b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:a\nEND:VEVENT\nEND:VCALENDAR\n",
        )
        .expect("parses");
        let ev = d.root.components_named_mut("VEVENT").next().expect("event");
        ev.property_mut("SUMMARY")
            .expect("summary")
            .set_value("b".into());
        assert_eq!(
            d.to_bytes(),
            b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:b\nEND:VEVENT\nEND:VCALENDAR\n"
        );
    }

    #[test]
    fn raw_newline_in_value_cannot_inject_lines() {
        let mut p = Property::new("SUMMARY", "");
        p.set_value("a\r\nATTENDEE:evil\nb".into());
        assert_eq!(p.to_line(), "SUMMARY:a\\nATTENDEE:evil\\nb");
    }

    #[test]
    fn params_are_quoted_when_needed() {
        let mut p = Property::new("x-test", "v");
        p.set_param("CN", "Doe; John");
        p.set_param("TZID", "Asia/Ho_Chi_Minh");
        assert_eq!(
            p.to_line(),
            "X-TEST;CN=\"Doe; John\";TZID=Asia/Ho_Chi_Minh:v"
        );
    }

    #[test]
    fn insert_goes_before_first_child_component() {
        let mut d = Document::parse(
            b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:a\r\nBEGIN:VALARM\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        )
        .expect("parses");
        let ev = d.root.components_named_mut("VEVENT").next().expect("event");
        ev.insert_property(Property::new("SEQUENCE", "1"));
        assert_eq!(
            d.to_bytes(),
            b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:a\r\nSEQUENCE:1\r\nBEGIN:VALARM\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
                .as_slice()
        );
    }

    #[test]
    fn remove_properties_counts() {
        let mut d =
            Document::parse(b"BEGIN:VCALENDAR\r\nX-A:1\r\nx-a:2\r\nX-B:3\r\nEND:VCALENDAR\r\n")
                .expect("parses");
        assert_eq!(d.root.remove_properties("X-A"), 2);
        assert_eq!(
            d.to_bytes(),
            b"BEGIN:VCALENDAR\r\nX-B:3\r\nEND:VCALENDAR\r\n"
        );
    }
}
