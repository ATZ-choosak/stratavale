//! Slots, icons and the heads-up display.

use super::canvas::Canvas;
use super::*;

impl Canvas {
    /// The block seen from above one corner, textured like the real thing,
    /// filling a `size` square. Plants are shown flat.
    pub(super) fn block_icon(&mut self, x: f32, y: f32, size: f32, block: Block) {
        let p = |u: f32, v: f32| (x + u * size, y + v * size);
        if block.is_flat() {
            let n = texture::PLANT_CELLS;
            let step = 1.0 / n as f32;
            for py in 0..n {
                for px in 0..n {
                    let Some([r, g, b]) = texture::flat(block, px, py) else { continue };
                    let (u, v) = (px as f32 * step, (n - 1 - py) as f32 * step);
                    self.quad([p(u, v), p(u + step, v), p(u + step, v + step), p(u, v + step)], [r, g, b, 255]);
                }
            }
            return;
        }
        // Each face: its corner, the step across and down, its normal and shade.
        type Side = ((f32, f32), (f32, f32), (f32, f32), i32, f32);
        const SIDES: [Side; 3] = [
            ((0.0, 0.25), (0.5, -0.25), (0.5, 0.25), 1, 1.0),
            ((0.0, 0.25), (0.5, 0.25), (0.0, 0.5), 0, 0.74),
            ((0.5, 0.5), (0.5, -0.25), (0.0, 0.5), 0, 0.54),
        ];
        let n = texture::FACE_CELLS;
        for (origin, across, down, face_y, shade) in SIDES {
            let at = |i: usize, j: usize| {
                let (i, j) = (i as f32 / n as f32, j as f32 / n as f32);
                p(origin.0 + across.0 * i + down.0 * j, origin.1 + across.1 * i + down.1 * j)
            };
            for j in 0..n {
                for i in 0..n {
                    let [r, g, b] = texture::cube(block, face_y, i, j).map(|c| (c as f32 * shade) as u8);
                    self.quad([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], [r, g, b, 255]);
                }
            }
        }
    }

    pub(super) fn slot(&mut self, r: Rect, content: Option<(Block, Option<u32>)>, marked: bool) {
        let u = self.unit;
        if marked {
            self.rect(Rect { x: r.x - u, y: r.y - u, w: r.w + 2.0 * u, h: r.h + 2.0 * u }, ACCENT);
        }
        self.rect(r, if r.contains(self.mouse) { BUTTON_HOVER } else { SLOT });
        if let Some((block, count)) = content {
            let pad = 3.0 * u;
            self.block_icon(r.x + pad, r.y + pad, r.w - 2.0 * pad, block);
            if let Some(count) = count {
                let label = count.to_string();
                let size = (u / 2.0).max(1.0);
                let x = r.x + r.w - Self::text_width(&label, size) - size * 2.0;
                self.text(x, r.y + r.h - 8.0 * size, size, &label, WHITE);
            }
        }
    }

    /// A row of nine inventory slots starting at `first`.
    pub(super) fn slot_row(
        &mut self,
        y: f32,
        first: usize,
        inventory: &Inventory,
        counts: bool,
        marked: Option<usize>,
    ) {
        let (side, gap) = (24.0 * self.unit, 3.0 * self.unit);
        let left = ((self.width - 9.0 * side - 8.0 * gap) / 2.0).round();
        for i in 0..9 {
            let index = first + i;
            let r = Rect { x: left + i as f32 * (side + gap), y, w: side, h: side };
            let content = inventory.slots[index].map(|s| (s.block, counts.then_some(s.count)));
            self.slot(r, content, marked == Some(index));
            self.frame.buttons.push((r, Action::Slot(index)));
        }
    }

    pub(super) fn crosshair(&mut self) {
        let (cx, cy, u) = ((self.width / 2.0).round(), (self.height / 2.0).round(), self.unit);
        self.rect(Rect { x: cx - 5.0 * u, y: cy - u / 2.0, w: 10.0 * u, h: u }, WHITE);
        self.rect(Rect { x: cx - u / 2.0, y: cy - 5.0 * u, w: u, h: 10.0 * u }, WHITE);
    }

    pub(super) fn bar(&mut self, r: Rect, fraction: f32, color: Color) {
        self.rect(r, SHADOW);
        self.rect(Rect { w: r.w * fraction.clamp(0.0, 1.0), ..r }, color);
    }

    pub(super) fn hud(&mut self, state: &UiState) {
        let u = self.unit;
        let session = state.session;
        let survival = session.mode == Mode::Survival;
        let y = self.height - 30.0 * u;
        let width = 9.0 * 24.0 * u + 8.0 * 3.0 * u;
        let left = ((self.width - width) / 2.0).round();
        self.slot_row(y, 0, &session.inventory, survival, Some(session.inventory.selected));

        if let Some(block) = session.inventory.selected_block() {
            let lift = if survival { 46.0 } else { 14.0 };
            self.centered(y - lift * u, u, block.name(), WHITE);
        }
        if survival {
            let vitals = &session.vitals;
            let row = y - 14.0 * u;
            // Ten hearts, two health each; they shake after a hit.
            let health = vitals.health.ceil() as i32;
            for i in 0..10 {
                let shake = if state.hurt > 0.0 {
                    ((state.hurt * 40.0 + i as f32 * 2.3).sin() * 2.0 * state.hurt).round() * u
                } else {
                    0.0
                };
                let fill = (health - i * 2).clamp(0, 2);
                self.heart(left + i as f32 * 10.0 * u, row + shake, fill);
            }
            // Food on the right, emptying from the middle outward.
            let food = vitals.food.ceil() as i32;
            let first = left + width - 99.0 * u;
            for i in 0..10 {
                let fill = (food - (9 - i) * 2).clamp(0, 2);
                self.drumstick(first + i as f32 * 10.0 * u, row, fill);
            }
            if vitals.air < MAX_AIR {
                let bubbles = vitals.air.ceil() as i32;
                self.text(first - 15.0 * u, row - 9.0 * u, u, "O2", [150, 214, 255, 255]);
                for i in 0..10 {
                    self.bubble(first + i as f32 * 10.0 * u, row - 10.0 * u, i < bubbles);
                }
            }
            let states = [
                (vitals.warmth < -FELT, "Cold", [170, 220, 255, 255]),
                (vitals.warmth > FELT, "Hot", [255, 160, 70, 255]),
                (vitals.wet > 0.3, "Wet", [110, 170, 240, 255]),
                (vitals.food <= HUNGRY, "Hungry", [236, 190, 110, 255]),
            ];
            let mut x = left;
            for (_, name, color) in states.into_iter().filter(|s| s.0) {
                self.text(x, row - 9.0 * u, u, name, color);
                x += Self::text_width(name, u) + 6.0 * u;
            }
        }
    }

    /// `fill`: 0 eaten, 1 half, 2 full.
    pub(super) fn drumstick(&mut self, x: f32, y: f32, fill: i32) {
        const LEG: [&str; 9] = [
            "   ####  ",
            "  #o*oo# ",
            " #o*oooo#",
            " #oooooo#",
            " #ooooo# ",
            "  #ooo#  ",
            " ##b##   ",
            "#bbb#    ",
            "#b##     ",
        ];
        self.sprite(x, y, &LEG, |c, col| {
            let meat = fill == 2 || (fill == 1 && col >= 5);
            match c {
                '#' => Some([44, 22, 12, 255]),
                'b' => Some([236, 228, 208, 255]),
                '*' if meat => Some([242, 180, 112, 255]),
                'o' | '*' => Some(if meat { [182, 100, 48, 255] } else { [70, 52, 44, 220] }),
                _ => None,
            }
        });
    }

    /// Pixel art from rows of characters; each character picks a colour.
    pub(super) fn sprite(&mut self, x: f32, y: f32, rows: &[&str], color_of: impl Fn(char, usize) -> Option<Color>) {
        let u = self.unit;
        for (row, line) in rows.iter().enumerate() {
            for (col, c) in line.chars().enumerate() {
                if let Some(color) = color_of(c, col) {
                    self.rect(Rect { x: x + col as f32 * u, y: y + row as f32 * u, w: u, h: u }, color);
                }
            }
        }
    }

    /// `fill`: 0 empty, 1 half, 2 full.
    pub(super) fn heart(&mut self, x: f32, y: f32, fill: i32) {
        const HEART: [&str; 8] =
            [" ##   ## ", "#oo# #oo#", "#o*oooooo", "#ooooooo#", " #ooooo# ", "  #ooo#  ", "   #o#   ", "    #    "];
        self.sprite(x, y, &HEART, |c, col| {
            let red = fill == 2 || (fill == 1 && col <= 4);
            match c {
                '#' => Some([40, 8, 14, 255]),
                '*' if red => Some([255, 190, 196, 255]),
                'o' | '*' => Some(if red { [226, 44, 60, 255] } else { [70, 44, 52, 220] }),
                _ => None,
            }
        });
    }

    pub(super) fn bubble(&mut self, x: f32, y: f32, full: bool) {
        const BUBBLE: [&str; 9] = [
            "  #####  ",
            " #ooooo# ",
            "#o**oooo#",
            "#o*ooooo#",
            "#ooooooo#",
            "#ooooooo#",
            "#ooooooo#",
            " #ooooo# ",
            "  #####  ",
        ];
        self.sprite(x, y, &BUBBLE, |c, _| match c {
            '#' => Some(if full { [190, 232, 255, 255] } else { [90, 110, 130, 150] }),
            '*' if full => Some([255, 255, 255, 255]),
            'o' if full => Some([64, 156, 226, 220]),
            _ => None,
        });
    }

    /// Red splashes creeping in from the corners; `strength` is 0..1.
    pub(super) fn blood(&mut self, strength: f32) {
        if strength <= 0.0 {
            return;
        }
        let u = self.unit;
        let reach = self.width.min(self.height) * 0.34;
        for corner in 0..4 {
            let (cx, sx) = if corner & 1 == 0 { (0.0, 1.0) } else { (self.width, -1.0) };
            let (cy, sy) = if corner & 2 == 0 { (0.0, 1.0) } else { (self.height, -1.0) };
            for i in 0..90 {
                let h = noise::hash(0xB100D, corner, i, 0);
                let r = |shift: u32| ((h >> shift) % 1000) as f32 / 1000.0;
                // Squared, so the drops crowd into the corner.
                let far = r(0) * r(0);
                let angle = r(10) * std::f32::consts::FRAC_PI_2;
                let size = ((1.0 - far) * (6.0 + 16.0 * r(20)) + 2.0).round() * u;
                let x = cx + sx * angle.cos() * far * reach;
                let y = cy + sy * angle.sin() * far * reach;
                let alpha = (strength * (1.0 - far * 0.7) * 170.0) as u8;
                let shade = 110 + (r(30) * 70.0) as u8;
                self.rect(Rect { x: x - size / 2.0, y: y - size / 2.0, w: size, h: size }, [shade, 4, 8, alpha]);
            }
        }
    }
}
