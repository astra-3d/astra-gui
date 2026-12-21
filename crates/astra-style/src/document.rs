//! Typography and surfaces for rich documents and conversations.
use crate::Styles;
use astra_core::{Color, FontFamily, FontWeight, LineHeight, TextStyle};

/// Shared styles so an embedded code block looks the same on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct DocumentStyle {
    /// Screen behind a modal.
    pub scrim: Color,
    /// Prose.
    pub body: TextStyle,
    /// Heading.
    pub heading: TextStyle,
    /// Fixed-width source.
    pub code: TextStyle,
    /// Language and action labels.
    pub caption: TextStyle,
    /// Default foreground.
    pub ink: Color,
    /// Secondary foreground.
    pub muted: Color,
    /// Hyperlinks.
    pub link: Color,
    /// Keywords.
    pub keyword: Color,
    /// Strings and inline source.
    pub literal: Color,
    /// Numbers.
    pub number: Color,
    /// Source surface.
    pub panel: Color,
    /// User messages and action hover.
    pub bubble: Color,
    /// Keyboard focus.
    pub focus: Color,
    /// Corner radius.
    pub radius: f32,
    /// Inner margins.
    pub pad: f32,
    /// Paragraph gap.
    pub gap: f32,
    /// Source header height.
    pub bar: f32,
    /// Hairline thickness.
    pub stroke: f32,
    /// Preferred width of a short dialog.
    pub dialog_width: f32,
    /// Preferred reading width.
    pub width: f32,
}
impl DocumentStyle {
    /// Resolve from the current theme.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let p = styles.palette;
        let t = &styles.theme.typography;
        let m = styles.theme.metrics;
        let mut body = t.body.clone();
        body.line_height = LineHeight::Relative(1.55);
        let mut code = body.clone();
        code.family = FontFamily::Monospace;
        let heading = body
            .clone()
            .with_weight(FontWeight::BOLD)
            .with_size(body.size * 1.25);
        Self {
            scrim: Color::BLACK.with_alpha(0.42),
            width: body.size * 50.,
            dialog_width: body.size * 30.,
            body,
            heading,
            code,
            caption: t.small.clone(),
            ink: p.anchors.text,
            muted: p.anchors.text_muted,
            link: p.busy,
            keyword: p.warning,
            literal: p.anchors.accent.mix(p.anchors.text, 0.25),
            number: p.busy,
            panel: p.surface_alt,
            bubble: p.hover,
            focus: p.anchors.accent,
            radius: m.card_radius,
            pad: m.control_padding,
            gap: m.spacing,
            bar: m.control_height,
            stroke: m.border_width,
        }
    }
}
