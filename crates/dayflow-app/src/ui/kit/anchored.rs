//! `Anchored`: shows a popup element right below a base widget while `open`.
//! This is the S2 spike result (see the PRP): a small `Widget::overlay`, so the
//! menu follows the base when the page scrolls. A press outside both emits
//! `on_dismiss`.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::{Element, Event, Length, Rectangle, Size, Vector, mouse};

pub struct Anchored<'a, M, T, R> {
    base: Element<'a, M, T, R>,
    popup: Element<'a, M, T, R>,
    open: bool,
    gap: f32,
    match_width: bool,
    on_dismiss: Option<M>,
}

impl<'a, M, T, R> Anchored<'a, M, T, R> {
    pub fn new(
        base: impl Into<Element<'a, M, T, R>>,
        popup: impl Into<Element<'a, M, T, R>>,
    ) -> Self {
        Self {
            base: base.into(),
            popup: popup.into(),
            open: false,
            gap: 4.0,
            match_width: false,
            on_dismiss: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Popup is at least as wide as the base.
    pub fn match_width(mut self, yes: bool) -> Self {
        self.match_width = yes;
        self
    }

    pub fn on_dismiss(mut self, message: M) -> Self {
        self.on_dismiss = Some(message);
        self
    }
}

impl<M: Clone, T, R: iced::advanced::Renderer> Widget<M, T, R> for Anchored<'_, M, T, R> {
    fn children(&self) -> Vec<widget::Tree> {
        vec![
            widget::Tree::new(&self.base),
            widget::Tree::new(&self.popup),
        ]
    }

    fn diff(&self, tree: &mut widget::Tree) {
        tree.diff_children(&[&self.base, &self.popup]);
    }

    fn size(&self) -> Size<Length> {
        self.base.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut widget::Tree,
        renderer: &R,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.base
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut widget::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.base.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &R,
    ) -> mouse::Interaction {
        self.base.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut R,
        theme: &T,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.base.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut widget::Tree,
        layout: Layout<'_>,
        renderer: &R,
        operation: &mut dyn widget::Operation,
    ) {
        self.base
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut widget::Tree,
        layout: Layout<'b>,
        renderer: &R,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, T, R>> {
        let (base_tree, popup_tree) = tree.children.split_at_mut(1);
        let base_overlay = self.base.as_widget_mut().overlay(
            &mut base_tree[0],
            layout,
            renderer,
            viewport,
            translation,
        );
        let popup_overlay = self.open.then(|| {
            overlay::Element::new(Box::new(Popup {
                popup: &mut self.popup,
                tree: &mut popup_tree[0],
                base: layout.bounds() + translation,
                gap: self.gap,
                match_width: self.match_width,
                on_dismiss: self.on_dismiss.clone(),
            }))
        });
        match (base_overlay, popup_overlay) {
            (None, None) => None,
            (a, b) => {
                Some(overlay::Group::with_children(a.into_iter().chain(b).collect()).overlay())
            }
        }
    }
}

struct Popup<'a, 'b, M, T, R> {
    popup: &'b mut Element<'a, M, T, R>,
    tree: &'b mut widget::Tree,
    base: Rectangle,
    gap: f32,
    match_width: bool,
    on_dismiss: Option<M>,
}

impl<M: Clone, T, R: iced::advanced::Renderer> overlay::Overlay<M, T, R>
    for Popup<'_, '_, M, T, R>
{
    fn layout(&mut self, renderer: &R, bounds: Size) -> layout::Node {
        let (min_w, max_w) = if self.match_width {
            (
                self.base.width,
                self.base.width.max(200.0).min(bounds.width),
            )
        } else {
            (0.0, bounds.width)
        };
        let limits = layout::Limits::new(
            Size::new(min_w, 0.0),
            Size::new(max_w, (bounds.height - 16.0).max(0.0)),
        );
        let mut node = self
            .popup
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let size = node.size();
        // Below the base; flip above when it does not fit; clamp horizontally.
        let mut y = self.base.y + self.base.height + self.gap;
        if y + size.height > bounds.height && self.base.y - self.gap - size.height >= 0.0 {
            y = self.base.y - self.gap - size.height;
        }
        // Still too tall for either side: keep it inside the window.
        y = y.min(bounds.height - size.height).max(0.0);
        let x = self.base.x.min(bounds.width - size.width).max(0.0);
        node = node.move_to((x, y));
        node
    }

    fn draw(
        &self,
        renderer: &mut R,
        theme: &T,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.popup.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &Rectangle::with_size(Size::INFINITE),
        );
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let inside = cursor.is_over(layout.bounds());
        if let Event::Mouse(mouse::Event::ButtonPressed(_)) = event
            && !inside
            && !cursor.is_over(self.base)
            && let Some(m) = self.on_dismiss.clone()
        {
            shell.publish(m);
        }
        self.popup.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &Rectangle::with_size(Size::INFINITE),
        );
        if inside && matches!(event, Event::Mouse(_)) {
            shell.capture_event();
        }
    }

    /// Operations (focus a field in the popup, scroll its list) must reach the popup too.
    fn operate(&mut self, layout: Layout<'_>, renderer: &R, operation: &mut dyn widget::Operation) {
        self.popup
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
    ) -> mouse::Interaction {
        self.popup.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &Rectangle::with_size(Size::INFINITE),
            renderer,
        )
    }
}

impl<'a, M: Clone + 'a, T: 'a, R: iced::advanced::Renderer + 'a> From<Anchored<'a, M, T, R>>
    for Element<'a, M, T, R>
{
    fn from(a: Anchored<'a, M, T, R>) -> Self {
        Element::new(a)
    }
}
