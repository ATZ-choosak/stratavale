//! The drawing basics every screen is built from: shapes, text and buttons.

use super::*;
use crate::graphics::icons;

/// The place on the sheet of a vertex that shows none of it.
const PLAIN: [f32; 2] = [-1.0; 2];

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
        let v = corners.map(|(x, y)| UiVertex {
            position: [x / self.width * 2.0 - 1.0, 1.0 - y / self.height * 2.0],
            color,
            uv: PLAIN,
        });
        self.frame.vertices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }

    /// A picture of the block or item, filling a `size` square.
    pub(super) fn block_icon(&mut self, x: f32, y: f32, size: f32, block: Block) {
        let Some((low, high)) = icons::place(block) else { return };
        let corner = |right: bool, down: bool| {
            let (px, py) = (if right { x + size } else { x }, if down { y + size } else { y });
            UiVertex {
                position: [px / self.width * 2.0 - 1.0, 1.0 - py / self.height * 2.0],
                color: [255; 4],
                uv: [if right { high.x } else { low.x }, if down { high.y } else { low.y }],
            }
        };
        let v = [corner(false, false), corner(true, false), corner(true, true), corner(false, true)];
        self.frame.vertices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }

    /// Like `quad`, with a colour for each corner.
    pub(super) fn shaded(&mut self, corners: [(f32, f32); 4], colors: [Color; 4]) {
        let v: [UiVertex; 4] = std::array::from_fn(|i| {
            let (x, y) = corners[i];
            let position = [x / self.width * 2.0 - 1.0, 1.0 - y / self.height * 2.0];
            UiVertex { position, color: colors[i], uv: PLAIN }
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

    /// A rectangle with its corners cut off.
    pub(super) fn cut(&mut self, r: Rect, corner: f32, color: Color) {
        let c = corner.min(r.w / 2.0).min(r.h / 2.0);
        let (right, bottom) = (r.x + r.w, r.y + r.h);
        self.quad([(r.x + c, r.y), (right - c, r.y), (right, r.y + c), (r.x, r.y + c)], color);
        self.rect(Rect { y: r.y + c, h: r.h - 2.0 * c, ..r }, color);
        self.quad([(r.x, bottom - c), (right, bottom - c), (right - c, bottom), (r.x + c, bottom)], color);
    }

    /// A cut-cornered plate with a rim.
    pub(super) fn plate(&mut self, r: Rect, fill: Color, edge: Color) {
        let u = self.unit;
        self.cut(r, 4.0 * u, edge);
        self.cut(Rect { x: r.x + u, y: r.y + u, w: r.w - 2.0 * u, h: r.h - 2.0 * u }, 3.5 * u, fill);
    }

    /// A window: canvas with stitching and a brass pin in each corner.
    pub(super) fn window(&mut self, r: Rect) {
        let u = self.unit;
        self.plate(r, PANEL, EDGE);
        let mut x = r.x + 9.0 * u;
        while x + 4.0 * u < r.x + r.w - 9.0 * u {
            self.rect(Rect { x, y: r.y + 3.0 * u, w: 4.0 * u, h: u }, STITCH);
            self.rect(Rect { x, y: r.y + r.h - 4.0 * u, w: 4.0 * u, h: u }, STITCH);
            x += 8.0 * u;
        }
        for (px, py) in [(3.0, 3.0), (r.w / u - 6.0, 3.0), (3.0, r.h / u - 6.0), (r.w / u - 6.0, r.h / u - 6.0)] {
            self.rect(Rect { x: r.x + px * u, y: r.y + py * u, w: 3.0 * u, h: 3.0 * u }, EDGE);
        }
    }

    /// Three layers of rock, the mark of the game.
    pub(super) fn strata(&mut self, x: f32, y: f32, width: f32) {
        let u = self.unit;
        for (i, color) in [ACCENT, [150, 106, 66, 255], [96, 92, 78, 255]].into_iter().enumerate() {
            let top = y + i as f32 * 3.0 * u;
            let lean = 3.0 * u;
            let w = width - i as f32 * 8.0 * u;
            self.quad([(x + lean, top), (x + w + lean, top), (x + w, top + 2.0 * u), (x, top + 2.0 * u)], color);
        }
    }

    /// Text with a thin shadow, `size` in screen pixels per font pixel.
    pub(super) fn text(&mut self, x: f32, y: f32, size: f32, text: &str, color: Color) {
        let drop = (size * 0.5).max(1.0).round();
        self.glyphs(x + drop, y + drop, size, text, SHADOW);
        self.glyphs(x, y, size, text, color);
    }

    pub(super) fn centered(&mut self, y: f32, size: f32, text: &str, color: Color) {
        let x = ((self.width - Self::text_width(text, size)) / 2.0).round();
        self.text(x, y, size, text, color);
    }

    pub(super) fn button(&mut self, r: Rect, label: &str, action: Action) {
        let u = self.unit;
        let hover = r.contains(self.mouse);
        self.plate(r, if hover { BUTTON_HOVER } else { BUTTON }, if hover { ACCENT } else { EDGE });
        if hover {
            self.rect(Rect { x: r.x + u, y: r.y + 4.0 * u, w: 2.0 * u, h: r.h - 8.0 * u }, ACCENT);
        }
        let x = r.x + ((r.w - Self::text_width(label, u)) / 2.0).round();
        let y = r.y + ((r.h - font::HEIGHT as f32 * u) / 2.0).round();
        self.text(x, y, u, label, WHITE);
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
        let u = self.unit;
        let size = u * 3.0;
        let y = self.height * 0.085;
        let width = Self::text_width(text, size);
        self.centered(y, size, text, WHITE);
        self.strata(((self.width - width) / 2.0).round(), y + 10.0 * size - 4.0 * u, width);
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
        self.plate(r, PANEL, if active { ACCENT } else { EDGE });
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
