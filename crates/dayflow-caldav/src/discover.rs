//! DAV-1: finding the user's calendars (RFC 4791 §6, RFC 5397, RFC 6764).

use dayflow_core::{Calendar, Components};
use url::Url;

use crate::xml::{self, Response};
use crate::{CalDavClient, Error, Result};

#[derive(Debug, Clone)]
pub struct Discovery {
    pub principal: Url,
    pub calendar_home: Url,
    /// VEVENT-capable calendars only, sorted by display name.
    pub calendars: Vec<Calendar>,
}

/// Same URL with a trailing slash on the path.
fn with_slash(mut url: Url) -> Url {
    if !url.path().ends_with('/') {
        let p = format!("{}/", url.path());
        url.set_path(&p);
    }
    url
}

/// `#RRGGBB` or Apple's `#RRGGBBAA` -> `#RRGGBB` (upper case). Anything else -> `None`.
pub(crate) fn normalize_color(raw: &str) -> Option<String> {
    let hex = raw.trim().strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", hex[..6].to_ascii_uppercase()))
}

fn last_segment(url: &Url) -> String {
    let seg = url
        .path_segments()
        .and_then(|mut s| s.rfind(|s| !s.is_empty()))
        .unwrap_or("");
    percent_encoding::percent_decode_str(seg)
        .decode_utf8_lossy()
        .into_owned()
}

/// TODO-1: which component types a collection accepts. No declared set means both.
fn components_of(r: &Response) -> Components {
    match &r.components {
        None => Components::default(),
        Some(c) => Components {
            events: c.iter().any(|n| n.eq_ignore_ascii_case("VEVENT")),
            todos: c.iter().any(|n| n.eq_ignore_ascii_case("VTODO")),
        },
    }
}

/// Maps the responses of a `Depth: 1` listing to calendars (see PRP §4 table).
pub(crate) fn calendars_from(responses: &[Response], base: &Url, home: &Url) -> Vec<Calendar> {
    let home = with_slash(home.clone());
    let mut out: Vec<Calendar> = responses
        .iter()
        .filter(|r| r.is_calendar)
        .filter(|r| {
            let c = components_of(r);
            c.events || c.todos
        })
        .filter_map(|r| {
            let url = with_slash(base.join(&r.href).ok()?);
            if url == home {
                return None;
            }
            let display_name = r
                .displayname
                .clone()
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| last_segment(&url));
            Some(Calendar {
                url,
                display_name,
                color: r.color.as_deref().and_then(normalize_color),
                ctag: r.ctag.clone(),
                components: components_of(r),
            })
        })
        .collect();
    out.sort_by_key(|c| c.display_name.to_lowercase());
    out
}

impl CalDavClient {
    /// Finds the principal, the calendar home and the calendars, starting from
    /// the configured URL (domain root, principal or calendar URL).
    pub async fn discover(&self) -> Result<Discovery> {
        let principal = self.find_principal().await?;
        let home_resp = self
            .send_dav("PROPFIND", &principal, 0, xml::PROPFIND_HOME)
            .await?;
        let home = xml::parse_multistatus(&home_resp.body)?
            .into_iter()
            .find_map(|r| r.home_set)
            .ok_or_else(|| Error::NotCalDav("no calendar-home-set".into()))
            .and_then(|h| Ok(with_slash(home_resp.url.join(&h)?)))?;
        let calendars = self.list_calendars(&home).await?;
        Ok(Discovery {
            principal,
            calendar_home: home,
            calendars,
        })
    }

    /// `PROPFIND Depth: 1` on the calendar home.
    pub async fn list_calendars(&self, home: &Url) -> Result<Vec<Calendar>> {
        let resp = self
            .send_dav("PROPFIND", home, 1, xml::PROPFIND_CALENDARS)
            .await?;
        let responses = xml::parse_multistatus(&resp.body)?;
        Ok(calendars_from(&responses, &resp.url, home))
    }

    async fn principal_at(&self, url: &Url) -> Result<Option<Url>> {
        let resp = match self
            .send_dav("PROPFIND", url, 0, xml::PROPFIND_PRINCIPAL)
            .await
        {
            Ok(r) => r,
            Err(Error::NotFound { .. }) => return Ok(None),
            Err(e) => return Err(e),
        };
        xml::parse_multistatus(&resp.body)?
            .into_iter()
            .find_map(|r| r.principal)
            .map(|p| resp.url.join(&p).map_err(Error::from))
            .transpose()
    }

    async fn find_principal(&self) -> Result<Url> {
        if let Some(p) = self.principal_at(self.base_url()).await? {
            return Ok(p);
        }
        let well_known = self.base_url().join("/.well-known/caldav")?;
        self.principal_at(&well_known)
            .await?
            .ok_or_else(|| Error::NotCalDav("no current-user-principal".into()))
    }
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{body_string_contains, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::Credentials;

    const LISTING: &str = include_str!("../tests/fixtures/calendars-radicale.xml");

    fn multistatus(body: &str) -> ResponseTemplate {
        ResponseTemplate::new(207).set_body_string(body.to_owned())
    }

    fn principal_body(href: &str) -> String {
        format!(
            r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/</d:href><d:propstat><d:prop>
            <d:current-user-principal><d:href>{href}</d:href></d:current-user-principal>
            </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#
        )
    }

    fn home_body(href: &str) -> String {
        format!(
            r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:response><d:href>/alice/</d:href><d:propstat><d:prop>
            <c:calendar-home-set><d:href>{href}</d:href></c:calendar-home-set>
            </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#
        )
    }

    fn client(server: &MockServer, suffix: &str) -> CalDavClient {
        CalDavClient::new(
            Url::parse(&format!("{}{suffix}", server.uri())).unwrap(),
            Credentials {
                username: "alice".into(),
                password: "pw".into(),
            },
        )
        .unwrap()
    }

    async fn mount_alice(server: &MockServer) {
        Mock::given(method("PROPFIND"))
            .and(path("/alice/"))
            .and(body_string_contains("calendar-home-set"))
            .respond_with(multistatus(&home_body("/alice/")))
            .mount(server)
            .await;
        Mock::given(method("PROPFIND"))
            .and(path("/alice/"))
            .and(body_string_contains("calendar-color"))
            .respond_with(multistatus(LISTING))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn domain_root_via_well_known() {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .and(path("/"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        Mock::given(method("PROPFIND"))
            .and(path("/.well-known/caldav"))
            .respond_with(ResponseTemplate::new(301).insert_header("Location", "/wk-final/"))
            .mount(&server)
            .await;
        Mock::given(method("PROPFIND"))
            .and(path("/wk-final/"))
            .respond_with(multistatus(&principal_body("/alice/")))
            .mount(&server)
            .await;
        mount_alice(&server).await;

        let d = client(&server, "/").discover().await.unwrap();
        assert_eq!(d.principal.path(), "/alice/");
        assert_eq!(d.calendar_home.path(), "/alice/");
        let names: Vec<_> = d
            .calendars
            .iter()
            .map(|c| c.display_name.as_str())
            .collect();
        assert_eq!(
            names,
            ["Todos", "Work"],
            "VTODO-only calendars are kept (TODO-1), the home is dropped"
        );
        assert_eq!(d.calendars[1].url.path(), "/alice/work/");
        assert_eq!(
            d.calendars[0].components,
            Components {
                events: false,
                todos: true
            }
        );
        assert_eq!(d.calendars[1].color.as_deref(), Some("#0969DA"));
        assert_eq!(d.calendars[1].ctag.as_deref(), Some("\"ctag-work-1\""));
    }

    #[tokio::test]
    async fn starting_from_principal_url() {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .and(path("/alice/"))
            .and(body_string_contains("current-user-principal"))
            .respond_with(multistatus(&principal_body("/alice/")))
            .mount(&server)
            .await;
        mount_alice(&server).await;
        let d = client(&server, "/alice/").discover().await.unwrap();
        assert_eq!(d.calendars.len(), 2, "Work and the task list");
    }

    #[tokio::test]
    async fn missing_home_set_is_not_caldav() {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .and(body_string_contains("current-user-principal"))
            .respond_with(multistatus(&principal_body("/alice/")))
            .mount(&server)
            .await;
        Mock::given(method("PROPFIND"))
            .and(body_string_contains("calendar-home-set"))
            .respond_with(multistatus(
                r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/alice/</d:href></d:response></d:multistatus>"#,
            ))
            .mount(&server)
            .await;
        let err = client(&server, "/").discover().await.unwrap_err();
        assert!(matches!(err, Error::NotCalDav(m) if m.contains("calendar-home-set")));
    }

    #[tokio::test]
    async fn no_principal_anywhere_is_not_caldav_and_401_is_immediate() {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        let err = client(&server, "/").discover().await.unwrap_err();
        assert!(matches!(err, Error::NotCalDav(m) if m.contains("principal")));

        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .respond_with(ResponseTemplate::new(401))
            .expect(1)
            .mount(&server)
            .await;
        let err = client(&server, "/").discover().await.unwrap_err();
        assert!(matches!(err, Error::Unauthorized));
    }

    fn resp(href: &str) -> Response {
        Response {
            href: href.into(),
            is_calendar: true,
            ..Default::default()
        }
    }

    #[test]
    fn mapping_rules() {
        let base = Url::parse("https://cal.example.com/alice/").unwrap();
        let mut no_set = resp("/alice/p%C3%A9rso%20nal");
        no_set.color = Some("not-a-color".into());
        let mut blank = resp("/alice/blank/");
        blank.displayname = Some("".into());
        let mut todo = resp("/alice/todo/");
        todo.components = Some(vec!["VTODO".into()]);
        let mut home = resp("/alice");
        home.components = Some(vec!["VEVENT".into()]);
        let mut not_cal = resp("/alice/folder/");
        not_cal.is_calendar = false;
        let cals = calendars_from(&[no_set, blank, todo, home, not_cal], &base, &base);
        assert_eq!(cals.len(), 3, "the VTODO-only calendar stays");
        let personal = cals.iter().find(|c| c.url.path().contains("rso")).unwrap();
        assert_eq!(personal.display_name, "pérso nal", "path fallback, decoded");
        assert!(personal.url.path().ends_with('/'));
        assert!(personal.url.path().contains("%C3%A9"), "encoding kept");
        assert_eq!(personal.color, None, "bad colour");
        assert_eq!(
            cals.iter()
                .find(|c| c.url.path() == "/alice/blank/")
                .unwrap()
                .display_name,
            "blank"
        );
    }

    #[test]
    fn colour_normalisation() {
        assert_eq!(normalize_color("#0969DAFF").as_deref(), Some("#0969DA"));
        assert_eq!(normalize_color("#0969da").as_deref(), Some("#0969DA"));
        assert_eq!(normalize_color("red"), None);
        assert_eq!(normalize_color("#12345"), None);
        assert_eq!(normalize_color("#GGGGGG"), None);
    }
}
