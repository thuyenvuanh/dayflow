//! Keyboard focus. iced 0.14 buttons cannot take focus, so the app owns a
//! [`FocusChain`] (pure, tested) and views draw the ring from a `focused` flag.
//!
//! The ring only shows after keyboard use (`:focus-visible`): the app calls
//! [`FocusChain::set`] on click, which moves focus but keeps `visible` false.

use iced::widget::{container, space, stack};
use iced::{Border, Element, Length, Theme, border};

use super::theme::tokens;

/// Identifies a focusable control within one screen. Screens define their own ids.
pub type FocusId = &'static str;

/// Ordered Tab stops with dialog trapping.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FocusChain {
    items: Vec<FocusId>,
    current: Option<FocusId>,
    /// True once the keyboard moved focus; clicks reset it.
    visible: bool,
    /// Saved (items, focus) of the screen below an open dialog.
    saved: Vec<(Vec<FocusId>, Option<FocusId>)>,
}

impl FocusChain {
    pub fn new(items: &[FocusId]) -> Self {
        Self {
            items: items.to_vec(),
            ..Self::default()
        }
    }

    pub fn current(&self) -> Option<FocusId> {
        self.current
    }

    /// Is `id` focused *and* should the ring be drawn?
    pub fn ring(&self, id: FocusId) -> bool {
        self.visible && self.current == Some(id)
    }

    pub fn next(&mut self) -> Option<FocusId> {
        self.step(1)
    }

    pub fn prev(&mut self) -> Option<FocusId> {
        self.step(-1)
    }

    fn step(&mut self, delta: isize) -> Option<FocusId> {
        let len = self.items.len() as isize;
        if len == 0 {
            return None;
        }
        let at = self
            .current
            .and_then(|c| self.items.iter().position(|i| *i == c))
            .map(|p| p as isize);
        let to = match at {
            Some(p) => (p + delta).rem_euclid(len),
            None if delta > 0 => 0,
            None => len - 1,
        };
        self.current = Some(self.items[to as usize]);
        self.visible = true;
        self.current
    }

    /// Mouse click: focus moves, ring stays hidden.
    pub fn set(&mut self, id: FocusId) {
        if self.items.contains(&id) {
            self.current = Some(id);
            self.visible = false;
        }
    }

    /// Keyboard activation keeps the ring visible (unlike a click).
    pub fn refocus_visible(&mut self, id: FocusId) {
        if self.items.contains(&id) {
            self.current = Some(id);
            self.visible = true;
        }
    }

    pub fn clear(&mut self) {
        self.current = None;
    }

    /// A dialog opens: Tab now cycles only `items`; focus starts on the first.
    pub fn open_dialog(&mut self, items: &[FocusId]) {
        let old = (
            std::mem::replace(&mut self.items, items.to_vec()),
            self.current,
        );
        self.saved.push(old);
        self.current = None;
        self.next();
    }

    /// The top dialog closes: focus returns to the control that opened it.
    pub fn close_dialog(&mut self) {
        if let Some((items, current)) = self.saved.pop() {
            self.items = items;
            self.current = current;
        }
    }

    pub fn in_dialog(&self) -> bool {
        !self.saved.is_empty()
    }

    /// The current screen's stops changed (a field appeared or went away):
    /// replace them, keeping focus when its id is still there.
    pub fn set_items(&mut self, items: &[FocusId]) {
        self.items = items.to_vec();
        if self.current.is_some_and(|c| !self.items.contains(&c)) {
            self.current = None;
        }
    }
}

/// Draw the 2px focus ring *inside* `content`'s bounds (no layout shift).
/// Pass `radius` equal to the control's radius.
pub fn ring<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    focused: bool,
    radius: impl Into<border::Radius>,
) -> Element<'a, M> {
    let radius = radius.into();
    let overlay =
        container(space().width(Length::Fill).height(Length::Fill)).style(move |theme: &Theme| {
            container::Style {
                border: Border {
                    color: if focused {
                        tokens(theme).focus_outline
                    } else {
                        iced::Color::TRANSPARENT
                    },
                    width: 2.0,
                    radius,
                },
                ..container::Style::default()
            }
        });
    stack![content.into(), overlay].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_wraps_forward_and_back() {
        let mut c = FocusChain::new(&["a", "b", "c"]);
        assert_eq!(c.next(), Some("a"));
        assert_eq!(c.next(), Some("b"));
        assert_eq!(c.next(), Some("c"));
        assert_eq!(c.next(), Some("a"));
        assert_eq!(c.prev(), Some("c"));
    }

    #[test]
    fn shift_tab_from_nothing_starts_at_the_end() {
        let mut c = FocusChain::new(&["a", "b"]);
        assert_eq!(c.prev(), Some("b"));
    }

    #[test]
    fn empty_chain_is_inert() {
        let mut c = FocusChain::default();
        assert_eq!(c.next(), None);
        assert_eq!(c.prev(), None);
    }

    #[test]
    fn ring_shows_after_keyboard_not_after_click() {
        let mut c = FocusChain::new(&["a", "b"]);
        c.set("a");
        assert_eq!(c.current(), Some("a"));
        assert!(!c.ring("a"));
        c.next();
        assert!(c.ring("b"));
        assert!(!c.ring("a"));
        c.set("a");
        assert!(!c.ring("a"));
    }

    #[test]
    fn keyboard_activation_keeps_ring() {
        let mut c = FocusChain::new(&["a"]);
        c.next();
        c.set("a"); // what a click would do
        assert!(!c.ring("a"));
        c.refocus_visible("a");
        assert!(c.ring("a"));
    }

    #[test]
    fn set_ignores_unknown_ids() {
        let mut c = FocusChain::new(&["a"]);
        c.set("zzz");
        assert_eq!(c.current(), None);
    }

    #[test]
    fn dialog_traps_focus_and_restores_it() {
        let mut c = FocusChain::new(&["new", "today", "next"]);
        c.set("today");
        c.open_dialog(&["title", "save", "cancel"]);
        assert!(c.in_dialog());
        assert_eq!(c.current(), Some("title"));
        for _ in 0..7 {
            let id = c.next().expect("focus");
            assert!(["title", "save", "cancel"].contains(&id), "escaped to {id}");
        }
        assert_eq!(c.prev().map(|_| ()), Some(()));
        c.close_dialog();
        assert!(!c.in_dialog());
        assert_eq!(c.current(), Some("today"));
        assert_eq!(c.next(), Some("next"));
    }

    #[test]
    fn set_items_keeps_focus_when_possible() {
        let mut c = FocusChain::new(&["page"]);
        c.open_dialog(&["a", "b", "c"]);
        c.next();
        assert_eq!(c.current(), Some("b"));
        c.set_items(&["a", "b"]);
        assert_eq!(c.current(), Some("b"));
        c.set_items(&["a"]);
        assert_eq!(c.current(), None);
        c.close_dialog();
        assert_eq!(c.current(), None, "page had no focus");
    }

    #[test]
    fn nested_dialogs_unwind_in_order() {
        let mut c = FocusChain::new(&["page"]);
        c.set("page");
        c.open_dialog(&["d1"]);
        c.open_dialog(&["d2"]);
        c.close_dialog();
        assert_eq!(c.current(), Some("d1"));
        c.close_dialog();
        assert_eq!(c.current(), Some("page"));
    }
}
