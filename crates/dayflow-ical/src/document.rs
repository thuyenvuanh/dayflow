//! Lossless iCalendar tree.
//!
//! Every node remembers the exact bytes it was read from. A node that was not
//! modified is written back verbatim; only modified ("dirty") properties are
//! serialised again.

/// Line ending used when a modified property has to be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    CrLf,
    Lf,
}

impl LineEnding {
    pub(crate) fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::CrLf => b"\r\n",
            Self::Lf => b"\n",
        }
    }
}

/// A whole `.ics` body: one `VCALENDAR` plus whatever surrounds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// BOM and blank lines before `BEGIN:VCALENDAR` (usually empty).
    pub(crate) prefix: Vec<u8>,
    pub root: Component,
    /// Bytes after the `END:VCALENDAR` line (usually empty).
    pub(crate) suffix: Vec<u8>,
    pub(crate) line_ending: LineEnding,
}

impl Document {
    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }
}

/// `BEGIN:X ... END:X`, with children in their original order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    /// Upper-cased name, e.g. `VEVENT`.
    pub name: String,
    pub(crate) begin_raw: Vec<u8>,
    pub(crate) children: Vec<Node>,
    pub(crate) end_raw: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Property(Property),
    Component(Component),
    /// Blank or unparseable line, kept verbatim and never interpreted.
    Raw(Vec<u8>),
}

/// One content line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    pub(crate) name: String,
    pub(crate) params: Vec<Param>,
    pub(crate) value: String,
    /// Original physical lines (folds and line endings included).
    /// `None` means the property was created or modified and must be rebuilt.
    pub(crate) raw: Option<Vec<u8>>,
}

/// A property parameter. Values are stored unquoted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    /// Upper-cased name.
    pub name: String,
    pub values: Vec<String>,
}

impl Component {
    pub(crate) fn new(name: String, begin_raw: Vec<u8>) -> Self {
        Self {
            name,
            begin_raw,
            children: Vec::new(),
            end_raw: Vec::new(),
        }
    }

    /// A new, empty component whose `BEGIN`/`END` lines use `le`.
    pub(crate) fn build(name: &str, le: LineEnding) -> Self {
        let line = |kw: &str| {
            let mut v = format!("{kw}:{name}").into_bytes();
            v.extend_from_slice(le.as_bytes());
            v
        };
        Self {
            name: name.to_ascii_uppercase(),
            begin_raw: line("BEGIN"),
            children: Vec::new(),
            end_raw: line("END"),
        }
    }

    /// Append a property after the existing children.
    pub(crate) fn push_property(&mut self, prop: Property) {
        self.children.push(Node::Property(prop));
    }

    pub(crate) fn push_component(&mut self, c: Component) {
        self.children.push(Node::Component(c));
    }

    pub fn nodes(&self) -> &[Node] {
        &self.children
    }

    pub fn components(&self) -> impl Iterator<Item = &Component> {
        self.children.iter().filter_map(|n| match n {
            Node::Component(c) => Some(c),
            _ => None,
        })
    }

    pub fn components_mut(&mut self) -> impl Iterator<Item = &mut Component> {
        self.children.iter_mut().filter_map(|n| match n {
            Node::Component(c) => Some(c),
            _ => None,
        })
    }

    /// Child components with the given name (case-insensitive).
    pub fn components_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Component> {
        self.components()
            .filter(move |c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn components_named_mut<'a>(
        &'a mut self,
        name: &'a str,
    ) -> impl Iterator<Item = &'a mut Component> {
        self.components_mut()
            .filter(move |c| c.name.eq_ignore_ascii_case(name))
    }

    fn all_properties(&self) -> impl Iterator<Item = &Property> {
        self.children.iter().filter_map(|n| match n {
            Node::Property(p) => Some(p),
            _ => None,
        })
    }

    /// First property with this name (case-insensitive).
    pub fn property<'a>(&'a self, name: &'a str) -> Option<&'a Property> {
        self.properties(name).next()
    }

    pub fn properties<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Property> {
        self.all_properties()
            .filter(move |p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn property_mut(&mut self, name: &str) -> Option<&mut Property> {
        self.children.iter_mut().find_map(|n| match n {
            Node::Property(p) if p.name.eq_ignore_ascii_case(name) => Some(p),
            _ => None,
        })
    }

    /// Insert before the first child component, or at the end if there is none.
    pub fn insert_property(&mut self, prop: Property) {
        let at = self
            .children
            .iter()
            .position(|n| matches!(n, Node::Component(_)))
            .unwrap_or(self.children.len());
        self.children.insert(at, Node::Property(prop));
    }

    /// Remove every property with this name; returns how many were removed.
    pub fn remove_properties(&mut self, name: &str) -> usize {
        let before = self.children.len();
        self.children
            .retain(|n| !matches!(n, Node::Property(p) if p.name.eq_ignore_ascii_case(name)));
        before - self.children.len()
    }
}

impl Property {
    /// A new (dirty) property. `value` must already be escaped for its type.
    pub fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_ascii_uppercase(),
            params: Vec::new(),
            value: value.to_owned(),
            raw: None,
        }
    }

    /// Upper-cased name.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn params(&self) -> &[Param] {
        &self.params
    }

    /// Unfolded value, still escaped (see [`crate::value::unescape_text`]).
    pub fn value(&self) -> &str {
        &self.value
    }

    /// First value of the named parameter (case-insensitive).
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .and_then(|p| p.values.first())
            .map(String::as_str)
    }

    pub fn is_dirty(&self) -> bool {
        self.raw.is_none()
    }

    pub fn set_value(&mut self, value: String) {
        self.value = value;
        self.raw = None;
    }

    /// Drop a parameter; the line is rebuilt when it was present.
    pub fn remove_param(&mut self, name: &str) {
        let before = self.params.len();
        self.params.retain(|p| !p.name.eq_ignore_ascii_case(name));
        if self.params.len() != before {
            self.raw = None;
        }
    }

    /// Builder form of [`Property::set_param`].
    pub(crate) fn with_param(mut self, name: &str, value: &str) -> Self {
        self.set_param(name, value);
        self
    }

    pub fn set_param(&mut self, name: &str, value: &str) {
        let values = vec![value.to_owned()];
        match self
            .params
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(name))
        {
            Some(p) => p.values = values,
            None => self.params.push(Param {
                name: name.to_ascii_uppercase(),
                values,
            }),
        }
        self.raw = None;
    }
}
