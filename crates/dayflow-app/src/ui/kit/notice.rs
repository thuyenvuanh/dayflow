//! Notices: floating banners at the bottom-right, auto-hiding after 6 s.
//!
//! [`Notices`] is the pure queue. The app owns it, shows `current()` in the root
//! `stack`, and schedules `Task::perform(sleep(TTL), |_| Msg::NoticeExpired(id))`
//! for each pushed notice. A newer notice replaces the older one, so an expiry
//! carrying an old id is ignored.

use std::time::Duration;

use iced::widget::{column, container, mouse_area, stack};
use iced::{Element, Length, Padding};

use super::banner::{Severity, banner};

pub const TTL: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice<M> {
    pub id: u64,
    pub severity: Severity,
    pub title: String,
    pub action: Option<(String, M)>,
}

#[derive(Debug, Clone)]
pub struct Notices<M> {
    next_id: u64,
    current: Option<Notice<M>>,
    /// Pointer is over the notice: expiry is postponed.
    hovered: bool,
}

impl<M> Default for Notices<M> {
    fn default() -> Self {
        Self {
            next_id: 1,
            current: None,
            hovered: false,
        }
    }
}

impl<M> Notices<M> {
    /// Show a notice, replacing any current one. Returns its id for the timer.
    pub fn push(
        &mut self,
        severity: Severity,
        title: impl Into<String>,
        action: Option<(String, M)>,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.hovered = false; // the previous card (and its pointer state) is gone
        self.current = Some(Notice {
            id,
            severity,
            title: title.into(),
            action,
        });
        id
    }

    pub fn current(&self) -> Option<&Notice<M>> {
        self.current.as_ref()
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered;
    }

    pub fn dismiss(&mut self) {
        self.current = None;
        self.hovered = false;
    }

    /// Timer for `id` fired. Returns `true` if a notice is still waiting on the
    /// pointer (caller should re-arm the timer for the same id).
    pub fn expire(&mut self, id: u64) -> bool {
        match &self.current {
            Some(n) if n.id == id => {
                if self.hovered {
                    true
                } else {
                    self.current = None;
                    false
                }
            }
            _ => false,
        }
    }
}

/// The current notice alone (bottom-right), or an empty layer; for a root
/// `stack` with a fixed number of layers.
pub fn layer<'a, M: Clone + 'a>(
    notices: &'a Notices<M>,
    on_dismiss: M,
    on_hover: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    let Some(n) = notices.current() else {
        return iced::widget::space().into();
    };
    let mut b = banner::<M>(n.severity, n.title.clone())
        .dismiss(on_dismiss)
        .floating();
    if let Some((label, m)) = &n.action {
        b = b.action(label.clone(), m.clone());
    }
    let card: Element<'a, M> = mouse_area(Element::from(b))
        .on_enter(on_hover(true))
        .on_exit(on_hover(false))
        .into();
    container(column![card])
        .align_right(Length::Fill)
        .align_bottom(Length::Fill)
        .padding(Padding::from(16.0))
        .into()
}

/// Overlay the current notice on `base`.
pub fn view<'a, M: Clone + 'a>(
    base: impl Into<Element<'a, M>>,
    notices: &'a Notices<M>,
    on_dismiss: M,
    on_hover: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    let Some(n) = notices.current() else {
        return base.into();
    };
    let mut b = banner::<M>(n.severity, n.title.clone())
        .dismiss(on_dismiss)
        .floating();
    if let Some((label, m)) = &n.action {
        b = b.action(label.clone(), m.clone());
    }
    let card: Element<'a, M> = mouse_area(Element::from(b))
        .on_enter(on_hover(true))
        .on_exit(on_hover(false))
        .into();
    stack![
        base.into(),
        container(column![card])
            .align_right(Length::Fill)
            .align_bottom(Length::Fill)
            .padding(Padding::from(16.0))
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    type N = Notices<()>;

    #[test]
    fn new_notice_replaces_old() {
        let mut n = N::default();
        let a = n.push(Severity::Info, "a", None);
        let b = n.push(Severity::Critical, "b", None);
        assert_ne!(a, b);
        assert_eq!(n.current().map(|x| x.title.as_str()), Some("b"));
    }

    #[test]
    fn expiry_removes_only_matching_id() {
        let mut n = N::default();
        let a = n.push(Severity::Info, "a", None);
        let b = n.push(Severity::Info, "b", None);
        n.expire(a); // stale timer of the replaced notice
        assert_eq!(n.current().map(|x| x.id), Some(b));
        n.expire(b);
        assert!(n.current().is_none());
    }

    #[test]
    fn hover_postpones_expiry() {
        let mut n = N::default();
        let a = n.push(Severity::Info, "a", None);
        n.set_hovered(true);
        assert!(n.expire(a), "caller must re-arm");
        assert!(n.current().is_some());
        n.set_hovered(false);
        assert!(!n.expire(a));
        assert!(n.current().is_none());
    }

    #[test]
    fn push_and_dismiss_clear_a_stuck_hover() {
        let mut n = N::default();
        n.push(Severity::Info, "a", None);
        n.set_hovered(true);
        let b = n.push(Severity::Info, "b", None);
        assert!(!n.expire(b), "new notice must not inherit hover");
        assert!(n.current().is_none());
        n.push(Severity::Info, "c", None);
        n.set_hovered(true);
        n.dismiss();
        let d = n.push(Severity::Info, "d", None);
        n.set_hovered(false);
        assert!(!n.expire(d));
    }

    #[test]
    fn unknown_id_is_ignored() {
        let mut n = N::default();
        n.expire(99);
        assert!(n.current().is_none());
    }
}
