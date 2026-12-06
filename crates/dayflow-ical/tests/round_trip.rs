//! Byte-for-byte round trips and minimal edits.

use dayflow_ical::{Document, Property};
use proptest::prelude::*;

const FIXTURES: &[&str] = &[
    "apple-recurring",
    "apple-simple",
    "all-day",
    "duration",
    "floating",
    "exdate-comma",
    "mozilla-tzid",
    "lf-only",
    "utf8-fold",
    "quoted-param",
    "multi-uid",
    "vtodo-only",
];

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{name}.ics", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

#[test]
fn every_fixture_round_trips() {
    for name in FIXTURES {
        let bytes = fixture(name);
        let doc = Document::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(doc.to_bytes(), bytes, "{name} changed");
    }
}

#[test]
fn lf_fixture_has_no_trailing_newline() {
    let bytes = fixture("lf-only");
    assert!(!bytes.ends_with(b"\n"));
    assert!(!bytes.contains(&b'\r'));
}

#[test]
fn apple_fixture_keeps_long_folded_line() {
    let doc = Document::parse(&fixture("apple-recurring")).expect("parses");
    let ev = doc
        .root
        .components_named("VEVENT")
        .nth(1)
        .expect("override");
    let loc = ev
        .property("X-APPLE-STRUCTURED-LOCATION")
        .expect("location");
    assert!(
        loc.param("X-APPLE-MAPKIT-HANDLE")
            .is_some_and(|h| h.len() >= 100)
    );
    assert_eq!(
        ev.properties("X-MOZ-SNOOZE-TIME-1790820000000000").count(),
        1
    );
}

fn lines(bytes: &[u8]) -> Vec<&[u8]> {
    bytes.split_inclusive(|&b| b == b'\n').collect()
}

#[test]
fn editing_summary_changes_only_that_line() {
    let original = fixture("apple-recurring");
    let mut doc = Document::parse(&original).expect("parses");
    let ev = doc
        .root
        .components_named_mut("VEVENT")
        .find(|e| e.property("RECURRENCE-ID").is_some())
        .expect("override");
    ev.property_mut("SUMMARY")
        .expect("summary")
        .set_value("Renamed".into());

    let edited = doc.to_bytes();
    let (a, b) = (lines(&original), lines(&edited));
    assert_eq!(a.len(), b.len());
    let changed: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(b[changed[0]], b"SUMMARY:Renamed\r\n");
    assert_eq!(a[changed[0]], b"SUMMARY:Team standup (moved)\r\n");
}

#[test]
fn long_edit_folds_and_survives_reparse() {
    let original = fixture("apple-recurring");
    let mut doc = Document::parse(&original).expect("parses");
    let title = "Họp kế hoạch quý bốn, đánh giá rủi ro; ".repeat(6);
    let ev = doc
        .root
        .components_named_mut("VEVENT")
        .find(|e| e.property("RECURRENCE-ID").is_some())
        .expect("override");
    ev.property_mut("SUMMARY")
        .expect("summary")
        .set_value(dayflow_ical::value::escape_text(&title));
    let edited = doc.to_bytes();
    for l in lines(&edited) {
        let l = l.strip_suffix(b"\n").unwrap_or(l);
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        assert!(l.len() <= 75);
        assert!(std::str::from_utf8(l).is_ok());
    }
    let again = Document::parse(&edited).expect("reparses");
    let ev = again
        .root
        .components_named("VEVENT")
        .find(|e| e.property("RECURRENCE-ID").is_some())
        .expect("override");
    assert_eq!(
        dayflow_ical::value::unescape_text(
            ev.property("SUMMARY").map(Property::value).unwrap_or("")
        ),
        title
    );
}

#[test]
fn insert_property_lands_before_first_valarm() {
    let mut doc = Document::parse(&fixture("apple-simple")).expect("parses");
    let ev = doc
        .root
        .components_named_mut("VEVENT")
        .next()
        .expect("event");
    ev.insert_property(Property::new("SEQUENCE", "1"));
    let text = String::from_utf8(doc.to_bytes()).expect("utf8");
    let seq = text.find("SEQUENCE:1").expect("inserted");
    let alarm = text.find("BEGIN:VALARM").expect("alarm");
    assert!(seq < alarm);
}

// ---------- property tests ----------

fn arb_line() -> impl Strategy<Value = String> {
    let name = "[A-Z][A-Z0-9-]{0,12}".prop_filter("not BEGIN/END", |n| n != "BEGIN" && n != "END");
    let value = "[^\r\n]{0,120}";
    let param = prop_oneof![
        "[A-Z-]{1,8}=[A-Za-z0-9/_.-]{0,10}",
        "[A-Z-]{1,8}=\"[^\"\r\n]{0,10}\"",
        "[A-Z-]{1,8}=[a-z]{1,4},[a-z]{1,4}",
    ];
    prop_oneof![
        8 => (name, prop::collection::vec(param, 0..3), value).prop_map(|(n, ps, v)| {
            let mut s = n;
            for p in ps {
                s.push(';');
                s.push_str(&p);
            }
            s.push(':');
            s.push_str(&v);
            s
        }),
        1 => Just(String::new()),
        1 => "[^\r\n]{0,20}".prop_filter("not structural", |l| {
            let u = l.to_ascii_uppercase();
            !u.starts_with("BEGIN") && !u.starts_with("END") && !l.starts_with([' ', '\t'])
        }),
    ]
}

/// A structurally valid document with random folds and line endings.
fn arb_document() -> impl Strategy<Value = Vec<u8>> {
    let component = (
        "[A-Z]{3,8}".prop_filter("not VCALENDAR", |n| n != "VCALENDAR"),
        prop::collection::vec(arb_line(), 0..6),
    );
    (
        prop::collection::vec(arb_line(), 0..6),
        prop::collection::vec(component, 0..4),
        any::<bool>(),
        any::<bool>(),
        prop::collection::vec(any::<prop::sample::Index>(), 0..40),
        "[ \r\n]{0,4}",
    )
        .prop_map(|(head, comps, crlf, final_eol, cuts, tail)| {
            let eol = if crlf { "\r\n" } else { "\n" };
            let mut lines = vec!["BEGIN:VCALENDAR".to_owned()];
            lines.extend(head);
            for (name, body) in comps {
                lines.push(format!("BEGIN:{name}"));
                lines.extend(body);
                lines.push(format!("END:{name}"));
            }
            lines.push("END:VCALENDAR".to_owned());
            let mut out = String::new();
            for (i, line) in lines.iter().enumerate() {
                let mut line = line.clone();
                // Random folds on char boundaries of the original line (never at
                // position 0), applied back to front so earlier cuts stay valid.
                let mut at: Vec<usize> = Vec::new();
                if i % 3 == 0 && line.len() > 2 {
                    for cut in &cuts {
                        let pos = cut.index(line.len() - 1) + 1;
                        if line.is_char_boundary(pos) {
                            at.push(pos);
                        }
                    }
                }
                at.sort_unstable();
                at.dedup();
                for pos in at.into_iter().rev() {
                    line.insert_str(pos, &format!("{eol} "));
                }
                out.push_str(&line);
                if i + 1 < lines.len() || final_eol {
                    out.push_str(eol);
                }
            }
            if final_eol {
                out.push_str(&tail);
            }
            out.into_bytes()
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn generated_documents_round_trip(bytes in arb_document()) {
        if let Ok(doc) = Document::parse(&bytes) {
            prop_assert_eq!(doc.to_bytes(), bytes);
        }
    }

    #[test]
    fn generated_documents_usually_parse(bytes in arb_document()) {
        // The generator should mostly produce valid input, otherwise the
        // property above proves little.
        let doc = Document::parse(&bytes);
        prop_assert!(doc.is_ok(), "{:?}", doc.err());
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        if let Ok(doc) = Document::parse(&bytes) {
            prop_assert_eq!(doc.to_bytes(), bytes);
        }
    }

    #[test]
    fn arbitrary_bytes_with_calendar_frame_never_panic(body in prop::collection::vec(any::<u8>(), 0..300)) {
        let mut bytes = b"BEGIN:VCALENDAR\r\n".to_vec();
        bytes.extend_from_slice(&body);
        bytes.extend_from_slice(b"\r\nEND:VCALENDAR\r\n");
        if let Ok(doc) = Document::parse(&bytes) {
            prop_assert_eq!(doc.to_bytes(), bytes);
        }
    }
}
