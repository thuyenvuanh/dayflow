//! Request bodies and `207 Multi-Status` parsing.
//!
//! Namespaces are compared by URI, never by prefix: servers pick arbitrary
//! prefixes (or a default namespace).

use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

use crate::{Error, Result};

const DAV: &str = "DAV:";
const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const CS: &str = "http://calendarserver.org/ns/";
const ICAL: &str = "http://apple.com/ns/ical/";

pub(crate) const PROPFIND_PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>"#;

pub(crate) const PROPFIND_HOME: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#;

pub(crate) const PROPFIND_CALENDARS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:ical="http://apple.com/ns/ical/">
  <d:prop>
    <d:resourcetype/><d:displayname/><ical:calendar-color/>
    <cs:getctag/><c:supported-calendar-component-set/>
  </d:prop>
</d:propfind>"#;

/// `calendar-multiget` for one resource path (already percent-encoded).
pub(crate) fn multiget_body(path: &str) -> String {
    let escaped = path
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:prop><d:getetag/><c:calendar-data/></d:prop>
  <d:href>{escaped}</d:href>
</c:calendar-multiget>"#
    )
}

/// Properties of one `<d:response>`, merged over its successful `propstat`s.
/// A property in a non-2xx propstat (e.g. 404) counts as absent.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Response {
    pub href: String,
    pub is_calendar: bool,
    pub displayname: Option<String>,
    pub color: Option<String>,
    pub ctag: Option<String>,
    /// `None` when the server did not report the property.
    pub components: Option<Vec<String>>,
    pub etag: Option<String>,
    pub calendar_data: Option<String>,
    pub principal: Option<String>,
    pub home_set: Option<String>,
}

fn ns_of<'a>(r: &'a ResolveResult<'a>) -> &'a str {
    match r {
        ResolveResult::Bound(ns) => ns.as_ref(),
        _ => "",
    }
}

fn xml_err(e: impl std::fmt::Display) -> Error {
    Error::Xml(e.to_string())
}

fn status_code(line: &str) -> u16 {
    line.split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0)
}

/// Parses a multistatus body into one [`Response`] per `<d:response>`.
pub(crate) fn parse_multistatus(xml: &str) -> Result<Vec<Response>> {
    let mut reader = NsReader::from_str(xml);
    let mut out = Vec::new();
    // Stack of (namespace, local name) of open elements.
    let mut stack: Vec<(String, String)> = Vec::new();
    let mut cur = Response::default();
    // Props collected in the current propstat, applied if its status is 2xx.
    let mut prop = Response::default();
    let mut propstat_status = 200u16;
    let mut text = String::new();
    let mut saw_root = false;

    loop {
        let (ns, ev) = reader.read_resolved_event().map_err(xml_err)?;
        let (is_start, is_end) = match &ev {
            Event::Start(_) => (true, false),
            Event::Empty(_) => (true, true),
            Event::End(_) => (false, true),
            _ => (false, false),
        };

        if is_start {
            let (name, comp_attr) = match &ev {
                Event::Start(e) | Event::Empty(e) => {
                    let local = e.local_name().as_ref().to_owned();
                    let mut comp = None;
                    for a in e.attributes().flatten() {
                        if a.key.local_name().as_ref() == "name" {
                            comp = a
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned());
                        }
                    }
                    (local, comp)
                }
                _ => unreachable!(),
            };
            let ns = ns_of(&ns).to_owned();
            if stack.is_empty() {
                saw_root = true;
                if !(ns == DAV && name == "multistatus") {
                    return Err(Error::Xml(format!("unexpected root element <{name}>")));
                }
            }
            text.clear();
            let parent = stack.last().map(|(n, l)| (n.as_str(), l.as_str()));
            match (ns.as_str(), name.as_str(), parent) {
                (DAV, "response", _) => cur = Response::default(),
                (DAV, "propstat", _) => {
                    prop = Response::default();
                    propstat_status = 200;
                }
                (CALDAV, "calendar", Some((DAV, "resourcetype"))) => prop.is_calendar = true,
                (CALDAV, "supported-calendar-component-set", _) => {
                    prop.components.get_or_insert_with(Vec::new);
                }
                (CALDAV, "comp", Some((CALDAV, "supported-calendar-component-set"))) => {
                    if let Some(c) = comp_attr {
                        prop.components.get_or_insert_with(Vec::new).push(c);
                    }
                }
                _ => {}
            }
            stack.push((ns, name));
        } else if let Event::Text(t) = &ev {
            // Raw text, not newline-normalised: keeps the iCalendar bytes as sent.
            text.push_str(&t.clone().into_inner());
        } else if let Event::CData(c) = &ev {
            text.push_str(&c.clone().into_inner());
        } else if let Event::GeneralRef(r) = &ev {
            if let Some(ch) = r.resolve_char_ref().map_err(xml_err)? {
                text.push(ch);
            } else {
                match r.clone().into_inner().as_ref() {
                    "amp" => text.push('&'),
                    "lt" => text.push('<'),
                    "gt" => text.push('>'),
                    "quot" => text.push('"'),
                    "apos" => text.push('\''),
                    other => return Err(Error::Xml(format!("unknown entity &{other};"))),
                }
            }
        } else if matches!(ev, Event::Eof) {
            break;
        }

        if is_end {
            let Some((ns, name)) = stack.pop() else {
                continue;
            };
            let parent = stack.last().map(|(n, l)| (n.as_str(), l.as_str()));
            let value = text.trim().to_owned();
            let non_empty = (!value.is_empty()).then(|| value.clone());
            match (ns.as_str(), name.as_str(), parent) {
                (DAV, "href", Some((DAV, "response"))) => cur.href = value,
                (DAV, "href", Some((DAV, "current-user-principal"))) => {
                    prop.principal.get_or_insert(value);
                }
                (DAV, "href", Some((CALDAV, "calendar-home-set"))) => {
                    prop.home_set.get_or_insert(value);
                }
                (DAV, "status", Some((DAV, "propstat"))) => propstat_status = status_code(&value),
                (DAV, "displayname", _) => prop.displayname = non_empty,
                (ICAL, "calendar-color", _) => prop.color = non_empty,
                (CS, "getctag", _) => prop.ctag = non_empty,
                (DAV, "getetag", _) => prop.etag = non_empty,
                // Not trimmed: this is the iCalendar text, kept verbatim.
                (CALDAV, "calendar-data", _) => prop.calendar_data = Some(text.clone()),
                (DAV, "propstat", _) if (200..300).contains(&propstat_status) => {
                    merge(&mut cur, std::mem::take(&mut prop));
                }
                (DAV, "response", _) => out.push(std::mem::take(&mut cur)),
                _ => {}
            }
            text.clear();
        }
    }
    if !saw_root {
        return Err(Error::Xml("empty document".into()));
    }
    if !stack.is_empty() {
        return Err(Error::Xml("unexpected end of document".into()));
    }
    Ok(out)
}

fn merge(into: &mut Response, p: Response) {
    into.is_calendar |= p.is_calendar;
    into.displayname = p.displayname.or(into.displayname.take());
    into.color = p.color.or(into.color.take());
    into.ctag = p.ctag.or(into.ctag.take());
    into.components = p.components.or(into.components.take());
    into.etag = p.etag.or(into.etag.take());
    into.calendar_data = p.calendar_data.or(into.calendar_data.take());
    into.principal = p.principal.or(into.principal.take());
    into.home_set = p.home_set.or(into.home_set.take());
}

/// Test server side of [`multiget_body`]: answers with one resource whose
/// `href` is echoed from the request.
#[cfg(test)]
pub(crate) struct Multiget {
    pub body: String,
    pub etag: String,
}

#[cfg(test)]
impl Multiget {
    pub(crate) fn new(body: &str, etag: &str) -> Self {
        Self {
            body: body.to_owned(),
            etag: etag.to_owned(),
        }
    }
}

#[cfg(test)]
impl wiremock::Respond for Multiget {
    fn respond(&self, req: &wiremock::Request) -> wiremock::ResponseTemplate {
        let text = String::from_utf8_lossy(&req.body);
        let href = text
            .split_once("<d:href>")
            .and_then(|(_, rest)| rest.split_once("</d:href>"))
            .map_or("", |(h, _)| h);
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        };
        wiremock::ResponseTemplate::new(207).set_body_string(format!(
            r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:response><d:href>{href}</d:href><d:propstat><d:prop><d:getetag>{}</d:getetag><c:calendar-data>{}</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#,
            esc(&self.etag),
            esc(&self.body)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADICALE: &str = include_str!("../tests/fixtures/calendars-radicale.xml");

    #[test]
    fn radicale_calendar_listing() {
        let r = parse_multistatus(RADICALE).unwrap();
        assert_eq!(r.len(), 3);
        assert!(!r[0].is_calendar);
        let work = &r[1];
        assert!(work.is_calendar);
        assert_eq!(work.href, "/alice/work/");
        assert_eq!(work.displayname.as_deref(), Some("Work"));
        assert_eq!(work.color.as_deref(), Some("#0969DAFF"));
        assert_eq!(work.ctag.as_deref(), Some("\"ctag-work-1\""));
        assert_eq!(
            work.components.as_deref(),
            Some(&["VEVENT".to_string(), "VTODO".to_string()][..])
        );
        assert_eq!(r[2].components.as_deref(), Some(&["VTODO".to_string()][..]));
    }

    #[test]
    fn arbitrary_prefixes_and_default_namespace() {
        let xml = r#"<multistatus xmlns="DAV:" xmlns:Z="urn:ietf:params:xml:ns:caldav">
          <response><href>/a/b/</href><propstat><prop>
            <resourcetype><collection/><Z:calendar/></resourcetype>
            <displayname>Zed</displayname>
          </prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;
        let r = parse_multistatus(xml).unwrap();
        assert!(r[0].is_calendar);
        assert_eq!(r[0].displayname.as_deref(), Some("Zed"));
    }

    #[test]
    fn propstat_404_props_are_absent() {
        let xml = r#"<d:multistatus xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/">
          <d:response><d:href>/x/</d:href>
            <d:propstat><d:prop><d:displayname>Ok</d:displayname></d:prop>
              <d:status>HTTP/1.1 200 OK</d:status></d:propstat>
            <d:propstat><d:prop><cs:getctag>stale</cs:getctag></d:prop>
              <d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>
          </d:response></d:multistatus>"#;
        let r = parse_multistatus(xml).unwrap();
        assert_eq!(r[0].displayname.as_deref(), Some("Ok"));
        assert_eq!(r[0].ctag, None);
    }

    #[test]
    fn calendar_data_escaped_and_cdata() {
        let xml = r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
          <d:response><d:href>/a.ics</d:href><d:propstat><d:prop>
            <d:getetag>"e1"</d:getetag>
            <c:calendar-data>SUMMARY:A &amp; B&#13;
</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
          <d:response><d:href>/b.ics</d:href><d:propstat><d:prop>
            <c:calendar-data><![CDATA[SUMMARY:A & B]]></c:calendar-data>
          </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
          </d:multistatus>"#;
        let r = parse_multistatus(xml).unwrap();
        assert_eq!(r[0].etag.as_deref(), Some("\"e1\""));
        assert_eq!(r[0].calendar_data.as_deref(), Some("SUMMARY:A & B\r\n"));
        assert_eq!(r[1].calendar_data.as_deref(), Some("SUMMARY:A & B"));
    }

    #[test]
    fn raw_crlf_in_calendar_data_is_kept() {
        // Not newline-normalised on purpose: the iCalendar bytes must survive.
        let xml = "<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\">\
            <d:response><d:href>/a.ics</d:href><d:propstat><d:prop>\
            <c:calendar-data>BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n</c:calendar-data>\
            </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>";
        let r = parse_multistatus(xml).unwrap();
        assert_eq!(
            r[0].calendar_data.as_deref(),
            Some("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n")
        );
    }

    #[test]
    fn principal_and_home_set() {
        let xml = r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
          <d:response><d:href>/</d:href><d:propstat><d:prop>
            <d:current-user-principal><d:href>/alice/</d:href></d:current-user-principal>
            <c:calendar-home-set><d:href>/alice/</d:href><d:href>/other/</d:href></c:calendar-home-set>
          </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
        let r = parse_multistatus(xml).unwrap();
        assert_eq!(r[0].principal.as_deref(), Some("/alice/"));
        assert_eq!(r[0].home_set.as_deref(), Some("/alice/"));
        assert_eq!(r[0].href, "/");
    }

    #[test]
    fn malformed_xml_is_error() {
        for bad in [
            "",
            "not xml",
            "<d:multistatus xmlns:d=\"DAV:\"><d:response>",
            "<html/>",
        ] {
            assert!(
                matches!(parse_multistatus(bad), Err(Error::Xml(_))),
                "{bad:?}"
            );
        }
    }
}
