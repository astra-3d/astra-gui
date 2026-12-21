//! Typed property descriptions and the controls built from them.
use crate::{
    ArrayEditor, ColorPicker, ComboBox, Curve, CurveEditor, Flex, Gradient, GradientEditor, Icon,
    IconButton, Label, NumberField, PointEditor, Prop, RangeBar, Section, Slider, TextField,
    Toggle, Tooltip, VectorEditor, XYPad,
};
use astra_core::{Color, FileDialogMode, FileDialogRequest, Point, Vec2};
use astra_layout::{Align, SizeHint};
use astra_reactive::{Signal, memo};
use astra_style::{Styles, TextRole};
use astra_ui::{ArrangeCx, Element, MeasureCx, Role, Widget};
use std::{ops::RangeInclusive, path::PathBuf};

/// These groups delegate sizing and placement to Flex, resolving gaps from the
/// current theme on each layout pass.
enum Group {
    Sections,
    Field,
    PathRow,
}
impl Group {
    fn layout(&self, styles: &Styles) -> Flex {
        let m = &styles.theme.metrics;
        match self {
            Self::Sections => Flex::column().spacing(m.spacing),
            Self::Field => Flex::column().spacing(m.row_spacing),
            Self::PathRow => Flex::row()
                .spacing(m.row_spacing)
                .cross_align(Align::Center),
        }
    }
}
impl Widget for Group {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.layout(&cx.styles()).measure(cx)
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        self.layout(&cx.styles()).arrange(cx);
    }
    fn role(&self) -> Role {
        Role::Group
    }
}

fn labelled(label: Prop<String>, disabled: Prop<bool>, field: Element) -> Element {
    Element::new(Group::Field)
        .child(Label::new(label).role(TextRole::Muted).disabled(disabled))
        .child(field)
}

/// A labelled path input and a browse button. Convert to an [Element] to mount both.
/// Typing updates the path immediately. A native selection replaces it only on acceptance.
/// The field never opens or writes the file itself.
pub struct FilePathField {
    label: Prop<String>,
    value: Signal<PathBuf>,
    mode: FileDialogMode,
    filters: Vec<(String, Vec<String>)>,
    disabled: Prop<bool>,
    loading: Prop<bool>,
}
impl FilePathField {
    /// Create a field for choosing an existing file.
    pub fn new(label: impl Into<Prop<String>>, value: Signal<PathBuf>) -> Self {
        Self {
            label: label.into(),
            value,
            mode: FileDialogMode::Open,
            filters: Vec::new(),
            disabled: false.into(),
            loading: false.into(),
        }
    }
    /// Choose an existing file, save destination or folder.
    #[must_use]
    pub fn mode(mut self, mode: FileDialogMode) -> Self {
        self.mode = mode;
        self
    }
    /// Add a named extension filter to the chooser. Entering a path manually is unrestricted.
    #[must_use]
    pub fn filter(mut self, name: impl Into<String>, extensions: &[&str]) -> Self {
        let extensions: Vec<_> = extensions
            .iter()
            .map(|e| e.trim().trim_start_matches('.'))
            .filter(|e| !e.is_empty())
            .map(str::to_owned)
            .collect();
        if !extensions.is_empty() {
            self.filters.push((name.into(), extensions));
        }
        self
    }
    /// Prevent typing and browsing, and skip both controls when tabbing.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    /// Show a busy indicator and suspend editing and browsing.
    #[must_use]
    pub fn loading(mut self, loading: impl Into<Prop<bool>>) -> Self {
        self.loading = loading.into();
        self
    }
}
impl From<FilePathField> for Element {
    fn from(field: FilePathField) -> Self {
        let FilePathField {
            label,
            value,
            mode,
            filters,
            disabled,
            loading,
        } = field;
        let action = match mode {
            FileDialogMode::Open => "Choose file",
            FileDialogMode::Folder => "Choose folder",
            FileDialogMode::Save => "Choose destination",
        };
        let input = TextField::path(value)
            .placeholder(label.clone())
            .disabled(disabled.clone())
            .loading(loading.clone());
        let blocked = match (&disabled, &loading) {
            (_, Prop::Fixed(false)) => disabled.clone(),
            (Prop::Fixed(false), _) => loading,
            _ => {
                let disabled = disabled.clone();
                memo(move || disabled.get() || loading.get()).into()
            }
        };
        let title = label.clone();
        let button = IconButton::with_context(Icon::FOLDER, action, move |cx| {
            let request = FileDialogRequest {
                mode,
                title: title.get_untracked(),
                current: value.get_untracked(),
                filters: if mode == FileDialogMode::Folder {
                    Vec::new()
                } else {
                    filters.clone()
                },
            };
            if let Some(path) = cx.pick_path(&request) {
                value.set_if_changed(path);
            }
        })
        .disabled(blocked);
        labelled(
            label,
            disabled,
            Element::new(Group::PathRow)
                .child(input)
                .child(Tooltip::new(action).with(button)),
        )
    }
}

/// A signal type with a default property editor. Implement this for application types
/// to make them available to [Property::new].
pub trait PropertyValue: Sized + 'static {
    /// Bind the provided value, respecting the panel's disabled state.
    fn editor(label: Prop<String>, value: Signal<Self>, disabled: Prop<bool>) -> Element;
}
impl PropertyValue for bool {
    fn editor(label: Prop<String>, value: Signal<Self>, disabled: Prop<bool>) -> Element {
        Toggle::new(value).label(label).disabled(disabled).into()
    }
}
impl PropertyValue for String {
    fn editor(label: Prop<String>, value: Signal<Self>, disabled: Prop<bool>) -> Element {
        let field = TextField::new(value)
            .placeholder(label.clone())
            .disabled(disabled.clone());
        labelled(label, disabled, field.into())
    }
}

macro_rules! default_editor {
    ($ty:ty, $control:ident) => {
        impl PropertyValue for $ty {
            fn editor(label: Prop<String>, value: Signal<Self>, disabled: Prop<bool>) -> Element {
                $control::new(label, value).disabled(disabled).into()
            }
        }
    };
}
default_editor!(PathBuf, FilePathField);
default_editor!(Point, XYPad);
default_editor!(Vec2, VectorEditor);
default_editor!(Vec<Point>, PointEditor);
default_editor!(Color, ColorPicker);
default_editor!(Curve, CurveEditor);
default_editor!(Gradient, GradientEditor);
impl<const R: usize, const C: usize> PropertyValue for [[f32; C]; R] {
    fn editor(label: Prop<String>, value: Signal<Self>, disabled: Prop<bool>) -> Element {
        ArrayEditor::new(label, value).disabled(disabled).into()
    }
}

/// A typed row description. The panel builds its element once, in declaration order.
pub struct Property(Box<dyn FnOnce(Prop<bool>) -> Element>);
impl Property {
    /// Infer the editor from the type of the bound signal.
    pub fn new<T: PropertyValue>(label: impl Into<Prop<String>>, value: Signal<T>) -> Self {
        let label = label.into();
        Self::custom(move |disabled| T::editor(label, value, disabled))
    }
    /// A bounded number with direct entry.
    pub fn number(
        label: impl Into<Prop<String>>,
        value: Signal<f64>,
        bounds: RangeInclusive<f64>,
    ) -> Self {
        let field = NumberField::new(label, value, bounds);
        Self::custom(move |disabled| field.disabled(disabled).into())
    }
    /// A bounded number with a draggable track.
    pub fn slider(
        label: impl Into<Prop<String>>,
        value: Signal<f64>,
        bounds: RangeInclusive<f64>,
    ) -> Self {
        let field = Slider::new(label, value, bounds);
        Self::custom(move |disabled| field.disabled(disabled).into())
    }
    /// An ordered interval with two handles.
    pub fn range(
        label: impl Into<Prop<String>>,
        value: Signal<(f64, f64)>,
        bounds: RangeInclusive<f64>,
    ) -> Self {
        let field = RangeBar::new(label, value, bounds);
        Self::custom(move |disabled| field.disabled(disabled).into())
    }
    /// An indexed choice with fixed or reactive options.
    pub fn choice(
        label: impl Into<Prop<String>>,
        value: Signal<usize>,
        options: impl Into<Prop<Vec<String>>>,
    ) -> Self {
        let field = ComboBox::new(options, value).label(label);
        Self::custom(move |disabled| field.disabled(disabled).into())
    }
    /// Supply an editor or compound row. The factory receives the panel's disabled property.
    pub fn custom(make: impl FnOnce(Prop<bool>) -> Element + 'static) -> Self {
        Self(Box::new(make))
    }
}

/// A column of titled sections generated from typed properties. Wrap it in a
/// [ScrollArea](crate::ScrollArea) when the available height is limited.
///
/// ```
/// use astra_reactive::signal;
/// use astra_ui::Element;
/// use astra_widgets::{Property, PropertyPanel};
/// let panel: Element = PropertyPanel::new().section("Brush", [
///     Property::new("Visible", signal(true)),
///     Property::slider("Opacity", signal(0.8), 0.0..=1.0),
///     Property::choice("Blend", signal(0), ["Normal", "Multiply"]),
/// ]).into();
/// ```
pub struct PropertyPanel {
    groups: Vec<(Prop<String>, Vec<Property>)>,
    disabled: Prop<bool>,
}
impl Default for PropertyPanel {
    fn default() -> Self {
        Self::new()
    }
}
impl PropertyPanel {
    /// Begin an empty panel.
    #[must_use]
    pub fn new() -> Self {
        Self {
            groups: Vec::new(),
            disabled: false.into(),
        }
    }
    /// Append a titled group. Empty groups are skipped.
    #[must_use]
    pub fn section(
        mut self,
        title: impl Into<Prop<String>>,
        rows: impl IntoIterator<Item = Property>,
    ) -> Self {
        let rows: Vec<_> = rows.into_iter().collect();
        if !rows.is_empty() {
            self.groups.push((title.into(), rows));
        }
        self
    }
    /// Apply a shared disabled state to all generated controls.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}
impl From<PropertyPanel> for Element {
    fn from(panel: PropertyPanel) -> Self {
        Element::new(Group::Sections).children(panel.groups.into_iter().map(|(title, rows)| {
            Section::new(title).with(rows.into_iter().map(|row| (row.0)(panel.disabled.clone())))
        }))
    }
}
