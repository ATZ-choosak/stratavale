//! The drawing basics every screen is built from: shapes, text and buttons.

use super::*;

pub(super) struct Canvas {
    pub(super) frame: Frame,
    pub(super) width: f32,
    pub(super) height: f32,
    /// Size of one interface pixel in screen pixels.
    pub(super) unit: f32,
    pub(super) mouse: (f32, f32),
}

impl Canvas {
    /// Corners in screen pixels, origin at the top left.
    pub(super) fn quad(&mut self, corners: [(f32, f32); 4], color: Color) {
        let v = corners
            .map(|(x, y)| UiVertex { position: [x / self.width * 2.0 - 1.0, 1.0 - y / self.height * 2.0], color });
        self.frame.vertices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }

    /// Like `quad`, with a colour for each corner.
    pub(super) fn shaded(&mut self, corners: [(f32, f32); 4], colors: [Color; 4]) {
        let v: [UiVertex; 4] = std::array::from_fn(|i| {
            let (x, y) = corners[i];
            let position = [x / self.width * 2.0 - 1.0, 1.0 - y / self.height * 2.0];
            UiVertex { position, color: colors[i] }
        });
        self.frame.vertices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }

    pub(super) fn rect(&mut self, r: Rect, color: Color) {
        self.quad([(r.x, r.y), (r.x + r.w, r.y), (r.x + r.w, r.y + r.h), (r.x, r.y + r.h)], color);
    }

    pub(super) fn text_width(text: &str, size: f32) -> f32 {
        (text.chars().count() as f32 * (font::WIDTH + 1) as f32 - 1.0).max(0.0) * size
    }

    pub(super) fn glyphs(&mut self, x: f32, y: f32, size: f32, text: &str, color: Color) {
        for (i, c) in text.chars().enumerate() {
            let left = x + i as f32 * (font::WIDTH + 1) as f32 * size;
            for (row, bits) in font::glyph(c).into_iter().enumerate() {
                for col in 0..font::WIDTH {
                    if bits & (1 << (font::WIDTH - 1 - col)) != 0 {
                        let r = Rect { x: left + col as f32 * size, y: y + row as f32 * size, w: size, h: size };
                        self.rect(r, color);
                    }
                }
            }
        }
    }

    /// Text with a drop shadow, `size` in screen pixels per font pixel.
    pub(super) fn text(&mut self, x: f32, y: f32, size: f32, text: &str, color: Color) {
        self.glyphs(x + size, y + size, size, text, SHADOW);
        self.glyphs(x, y, size, text, color);
    }

    pub(super) fn centered(&mut self, y: f32, size: f32, text: &str, color: Color) {
        let x = ((self.width - Self::text_width(text, size)) / 2.0).round();
        self.text(x, y, size, text, color);
    }

    pub(super) fn button(&mut self, r: Rect, label: &str, action: Action) {
        let hover = r.contains(self.mouse);
        self.rect(r, if hover { BUTTON_HOVER } else { BUTTON });
        self.rect(Rect { y: r.y + r.h - self.unit, h: self.unit, ..r }, SHADOW);
        let size = self.unit;
        let x = r.x + ((r.w - Self::text_width(label, size)) / 2.0).round();
        let y = r.y + ((r.h - font::HEIGHT as f32 * size) / 2.0).round();
        self.text(x, y, size, label, WHITE);
        self.frame.buttons.push((r, action));
    }

    /// Top of a menu row and the left edge of the menu column.
    pub(super) fn row(&self, row: usize) -> (f32, f32) {
        let u = self.unit;
        ((self.width / 2.0 - 90.0 * u).round(), (self.height * 0.24 + row as f32 * 23.0 * u).round())
    }

    pub(super) fn menu_button(&mut self, row: usize, label: &str, action: Action) {
        let (x, y) = self.row(row);
        let r = Rect { x, y, w: 180.0 * self.unit, h: 20.0 * self.unit };
        self.button(r, label, action);
    }

    pub(super) fn heading(&mut self, text: &str) {
        self.centered(self.height * 0.1, self.unit * 3.0, text, WHITE);
    }

    /// The place of entry `i` in a menu of two columns.
    pub(super) fn cell(&self, i: usize) -> Rect {
        let u = self.unit;
        let (_, y) = self.row(i / 2);
        let x = self.width / 2.0 + if i.is_multiple_of(2) { -190.0 * u } else { 10.0 * u };
        Rect { x: x.round(), y, w: 180.0 * u, h: 20.0 * u }
    }

    /// A number with - and + buttons.
    pub(super) fn stepper(&mut self, r: Rect, label: &str, setting: Setting) {
        let u = self.unit;
        self.button(Rect { w: 22.0 * u, ..r }, "-", Action::Adjust(setting, -1));
        self.button(Rect { x: r.x + r.w - 22.0 * u, w: 22.0 * u, ..r }, "+", Action::Adjust(setting, 1));
        let x = r.x + ((r.w - Self::text_width(label, u)) / 2.0).round();
        self.text(x, r.y + 6.5 * u, u, label, WHITE);
    }

    pub(super) fn text_box(&mut self, row: usize, label: &str, value: &str, hint: &str, field: Field, focus: Field) {
        let u = self.unit;
        let (x, y) = self.row(row);
        let r = Rect { x, y, w: 180.0 * u, h: 20.0 * u };
        let active = field == focus;
        self.rect(r, if active { ACCENT } else { SLOT });
        self.rect(Rect { x: r.x + u, y: r.y + u, w: r.w - 2.0 * u, h: r.h - 2.0 * u }, PANEL);
        self.text(x - Self::text_width(label, u) - 8.0 * u, y + 6.5 * u, u, label, WHITE);
        if value.is_empty() && !active {
            self.text(x + 6.0 * u, y + 6.5 * u, u, hint, DIM);
        } else {
            let shown = if active { format!("{value}_") } else { value.to_string() };
            self.text(x + 6.0 * u, y + 6.5 * u, u, &shown, WHITE);
        }
        self.frame.buttons.push((r, Action::Focus(field)));
    }
}
