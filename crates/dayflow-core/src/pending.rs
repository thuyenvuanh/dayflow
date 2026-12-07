//! CORE-2: writes in flight, laid over the cache.
//!
//! The cache (`SyncState`) only ever holds what the server confirmed. A write
//! that has started shows its expected result through [`PendingWrites::overlay`]
//! (optimistic update); when it fails, [`PendingWrites::rollback`] simply drops
//! it and the view falls back to the cache, so there is nothing to undo.

use std::collections::{HashMap, HashSet};

use url::Url;

use crate::model::EventResource;

#[derive(Debug, Clone)]
struct Pending {
    op: u64,
    /// What the view shows for this href while the write runs; `None` hides it.
    shown: Option<EventResource>,
}

#[derive(Debug, Default)]
pub struct PendingWrites {
    by_href: HashMap<Url, Pending>,
    last_op: u64,
}

impl PendingWrites {
    /// A fresh operation id.
    pub fn next_op(&mut self) -> u64 {
        self.last_op += 1;
        self.last_op
    }

    /// Show `after` instead of `before` until the write finishes.
    ///
    /// * edit: same href in both;
    /// * create / duplicate: `before = None`;
    /// * delete: `after = None` (the event disappears);
    /// * move: `before` is hidden, `after` (another href) appears.
    pub fn begin(&mut self, op: u64, before: Option<&EventResource>, after: Option<EventResource>) {
        if let Some(b) = before
            && after.as_ref().is_none_or(|a| a.href != b.href)
        {
            self.by_href
                .insert(b.href.clone(), Pending { op, shown: None });
        }
        if let Some(a) = after {
            self.by_href
                .insert(a.href.clone(), Pending { op, shown: Some(a) });
        }
    }

    /// The write succeeded: drop its layer. The caller then updates the cache
    /// (`SyncState::upsert` / `remove`). `false` when `op` is not current
    /// (a newer operation replaced it), in which case nothing changed.
    pub fn commit(&mut self, op: u64) -> bool {
        self.finish(op)
    }

    /// The write failed: drop its layer so the view falls back to the cache.
    pub fn rollback(&mut self, op: u64) -> bool {
        self.finish(op)
    }

    fn finish(&mut self, op: u64) -> bool {
        let before = self.by_href.len();
        self.by_href.retain(|_, p| p.op != op);
        self.by_href.len() != before
    }

    pub fn is_pending(&self, href: &Url) -> bool {
        self.by_href.contains_key(href)
    }

    pub fn is_empty(&self) -> bool {
        self.by_href.is_empty()
    }

    /// `base` with pending writes applied: replaced, hidden or added.
    pub fn overlay<'a>(
        &'a self,
        base: impl Iterator<Item = &'a EventResource>,
    ) -> impl Iterator<Item = &'a EventResource> {
        let mut seen: HashSet<&Url> = HashSet::new();
        let mut out: Vec<&'a EventResource> = Vec::new();
        for r in base {
            seen.insert(&r.href);
            match self.by_href.get(&r.href) {
                None => out.push(r),
                Some(p) => out.extend(p.shown.as_ref()),
            }
        }
        for (href, p) in &self.by_href {
            if !seen.contains(href) {
                out.extend(p.shown.as_ref());
            }
        }
        out.into_iter()
    }
}

/// One write in flight per href; at most one more waits behind it and a newer
/// request replaces the waiting one (dragging the same event twice).
#[derive(Debug)]
pub struct WriteQueue<T> {
    busy: HashMap<Url, Option<T>>,
}

impl<T> Default for WriteQueue<T> {
    fn default() -> Self {
        Self {
            busy: HashMap::new(),
        }
    }
}

impl<T> WriteQueue<T> {
    /// `Some(item)`: nothing is running for `href`, start it now. `None`: it
    /// waits (replacing any earlier waiting item) until [`finish`](Self::finish).
    pub fn submit(&mut self, href: &Url, item: T) -> Option<T> {
        match self.busy.get_mut(href) {
            None => {
                self.busy.insert(href.clone(), None);
                Some(item)
            }
            Some(waiting) => {
                *waiting = Some(item);
                None
            }
        }
    }

    /// The running write for `href` ended (either way). Returns the waiting
    /// item to run next, if any; the href stays busy for it.
    pub fn finish(&mut self, href: &Url) -> Option<T> {
        match self.busy.get_mut(href)?.take() {
            Some(next) => Some(next),
            None => {
                self.busy.remove(href);
                None
            }
        }
    }

    pub fn is_busy(&self, href: &Url) -> bool {
        self.busy.contains_key(href)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EndSource, EventData, EventTime};
    use chrono::NaiveDate;

    fn url(name: &str) -> Url {
        Url::parse(&format!("https://example.invalid/cal/{name}.ics")).expect("url")
    }

    fn res(name: &str, title: &str) -> EventResource {
        let start = EventTime::Date(NaiveDate::from_ymd_opt(2026, 12, 10).expect("date"));
        EventResource {
            calendar: Url::parse("https://example.invalid/cal/").expect("url"),
            href: url(name),
            etag: Some("\"e\"".into()),
            uid: name.into(),
            master: Some(EventData {
                recurrence_id: None,
                range_this_and_future: false,
                summary: title.into(),
                description: None,
                location: None,
                end: start.clone(),
                start,
                end_source: EndSource::Implicit,
                travel_time: None,
                alarms: vec![],
                broken_alarms: 0,
                rrule: None,
                rdates: vec![],
                exdates: vec![],
                sequence: 0,
                cancelled: false,
            }),
            overrides: vec![],
            raw: String::new(),
            warnings: vec![],
        }
    }

    fn titles(p: &PendingWrites, base: &[EventResource]) -> Vec<String> {
        let mut t: Vec<String> = p
            .overlay(base.iter())
            .filter_map(|r| r.master.as_ref().map(|m| m.summary.clone()))
            .collect();
        t.sort();
        t
    }

    #[test]
    fn edit_shows_after_until_rollback() {
        let base = vec![res("a", "old"), res("b", "other")];
        let mut p = PendingWrites::default();
        let op = p.next_op();
        p.begin(op, Some(&base[0]), Some(res("a", "new")));
        assert_eq!(titles(&p, &base), ["new", "other"]);
        assert!(p.is_pending(&url("a")));
        assert!(p.rollback(op));
        assert_eq!(titles(&p, &base), ["old", "other"]);
        assert!(p.is_empty());
    }

    #[test]
    fn commit_drops_the_layer() {
        let base = [res("a", "old")];
        let mut p = PendingWrites::default();
        let op = p.next_op();
        p.begin(op, Some(&base[0]), Some(res("a", "new")));
        assert!(p.commit(op));
        // The cache now holds the confirmed version; the layer is gone.
        assert_eq!(titles(&p, &[res("a", "new")]), ["new"]);
    }

    #[test]
    fn create_adds_and_delete_hides() {
        let base = vec![res("a", "keep"), res("b", "gone")];
        let mut p = PendingWrites::default();
        let create = p.next_op();
        p.begin(create, None, Some(res("c", "created")));
        let del = p.next_op();
        p.begin(del, Some(&base[1]), None);
        assert_eq!(titles(&p, &base), ["created", "keep"]);
        p.rollback(del);
        assert_eq!(titles(&p, &base), ["created", "gone", "keep"]);
        p.rollback(create);
        assert_eq!(titles(&p, &base), ["gone", "keep"]);
    }

    #[test]
    fn move_hides_the_old_href_and_shows_the_new_one() {
        let base = [res("a", "ev")];
        let mut p = PendingWrites::default();
        let op = p.next_op();
        p.begin(op, Some(&base[0]), Some(res("moved", "ev")));
        let shown: Vec<_> = p.overlay(base.iter()).map(|r| r.href.clone()).collect();
        assert_eq!(shown, [url("moved")]);
        p.rollback(op);
        let shown: Vec<_> = p.overlay(base.iter()).map(|r| r.href.clone()).collect();
        assert_eq!(shown, [url("a")]);
    }

    #[test]
    fn an_old_op_is_ignored_once_replaced() {
        let base = vec![res("a", "v0")];
        let mut p = PendingWrites::default();
        let first = p.next_op();
        p.begin(first, Some(&base[0]), Some(res("a", "v1")));
        let second = p.next_op();
        p.begin(second, Some(&base[0]), Some(res("a", "v2")));
        // The first write ends late: it must not drop the second layer.
        assert!(!p.commit(first));
        assert_eq!(titles(&p, &base), ["v2"]);
        assert!(p.rollback(second));
        assert_eq!(titles(&p, &base), ["v0"]);
        assert!(!p.rollback(second), "unknown op is a no-op");
    }

    #[test]
    fn queue_runs_one_per_href_and_keeps_only_the_latest_waiting() {
        let a = url("a");
        let mut q: WriteQueue<&str> = WriteQueue::default();
        assert_eq!(q.submit(&a, "first"), Some("first"));
        assert_eq!(q.submit(&a, "second"), None);
        assert_eq!(q.submit(&a, "third"), None, "replaces the waiting one");
        assert!(q.is_busy(&a));
        assert_eq!(q.finish(&a), Some("third"));
        assert!(q.is_busy(&a), "still busy for the item that now runs");
        assert_eq!(q.finish(&a), None);
        assert!(!q.is_busy(&a));
        // Another href is independent.
        assert_eq!(q.submit(&a, "x"), Some("x"));
        assert_eq!(q.submit(&url("b"), "y"), Some("y"));
    }
}
