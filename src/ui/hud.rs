//! Slots, icons and the heads-up display.

use super::canvas::Canvas;
use super::*;
use crate::game::vehicles::Craft;
use crate::game::{DOZE, NAP_FADE, NAP_WATCH};
use crate::graphics::{fx, model};
use glam::Vec3;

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
        if let Some(shape) = fx::shape_of(block) {
            self.model_icon(x, y, size, &shape);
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
                    let [r, g, b] = texture::cube(block, face_y, i, j, n).map(|c| (c as f32 * shade) as u8);
                    self.quad([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], [r, g, b, 255]);
                }
            }
        }
    }

    /// A model seen from the same corner as the cube icons, sized to fit.
    fn model_icon(&mut self, x: f32, y: f32, size: f32, shape: &[(&model::Part, Vec3)]) {
        let library = model::get();
        let flat = |p: Vec3| ((p.x - p.z) * 0.5, (p.x + p.z) * 0.25 - p.y * 0.5);
        // Small pieces of each face with how near they are, to paint far to near.
        let mut pieces = Vec::new();
        for &(part, offset) in shape {
            for face in &part.faces {
                let normal = face.normal();
                if normal.x + normal.y + normal.z <= 0.001 || face.corners.len() < 3 {
                    continue;
                }
                let n = normal.abs();
                let shade = (n.x * 0.54 + n.y + n.z * 0.74) / (n.x + n.y + n.z);
                // Four corners are cut into the texels they show.
                let square = face.corners.len() == 4;
                let cells = |a: usize, b: usize| {
                    let texels = (face.uv[b] - face.uv[a]).length().round() as usize;
                    if square { texels.clamp(1, 16) } else { 1 }
                };
                let (across, down) = if square { (cells(0, 1), cells(1, 2)) } else { (1, 1) };
                for j in 0..down {
                    for i in 0..across {
                        let spot = |i: f32, j: f32| {
                            let (s, t) = (i / across as f32, j / down as f32);
                            let c = &face.corners;
                            let (top, bottom) = if square {
                                (c[0].lerp(c[1], s), c[3].lerp(c[2], s))
                            } else {
                                (c[0].lerp(c[1], s), c[2].lerp(c[1], s))
                            };
                            top.lerp(bottom, t) + offset
                        };
                        let uv = if square {
                            let (s, t) = ((i as f32 + 0.5) / across as f32, (j as f32 + 0.5) / down as f32);
                            face.uv[0].lerp(face.uv[1], s).lerp(face.uv[3].lerp(face.uv[2], s), t)
                        } else {
                            (face.uv[0] + face.uv[1] + face.uv[2]) / 3.0
                        };
                        let at = (uv.y as u32 * library.width + uv.x as u32) as usize * 4;
                        let Some(&[r, g, b, a]) = library.pixels.get(at..at + 4) else { continue };
                        if a < 128 {
                            continue;
                        }
                        let (i, j) = (i as f32, j as f32);
                        let corners = [spot(i, j), spot(i + 1.0, j), spot(i + 1.0, j + 1.0), spot(i, j + 1.0)];
                        let near: f32 = corners.iter().map(|p| p.x + p.y + p.z).sum();
                        let color = [r, g, b].map(|c| (c as f32 * shade) as u8);
                        pieces.push((near, corners.map(flat), color));
                    }
                }
            }
        }
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut low, mut high) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for &(u, v) in pieces.iter().flat_map(|p| &p.1) {
            low = (low.0.min(u), low.1.min(v));
            high = (high.0.max(u), high.1.max(v));
        }
        let scale = size / (high.0 - low.0).max(high.1 - low.1).max(0.01);
        let middle = ((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0);
        for (_, corners, [r, g, b]) in pieces {
            let corners = corners
                .map(|(u, v)| (x + size / 2.0 + (u - middle.0) * scale, y + size / 2.0 + (v - middle.1) * scale));
            self.quad(corners, [r, g, b, 255]);
        }
    }

    pub(super) fn slot(&mut self, r: Rect, content: Option<(Block, Option<u32>)>, marked: bool) {
        let u = self.unit;
        let hover = r.contains(self.mouse);
        let fill = if hover { BUTTON_HOVER } else { SLOT };
        self.plate(r, fill, if marked { ACCENT } else { [92, 80, 54, 255] });
        if marked {
            self.rect(Rect { x: r.x + 4.0 * u, y: r.y + r.h, w: r.w - 8.0 * u, h: 2.0 * u }, ACCENT);
        }
        if let Some((block, count)) = content {
            let pad = 3.0 * u;
            self.block_icon(r.x + pad, r.y + pad, r.w - 2.0 * pad, block);
            if let Some(count) = count.filter(|&n| n > 1) {
                let label = count.to_string();
                let size = (u / 2.0).max(1.0);
                let x = r.x + r.w - Self::text_width(&label, size) - size * 4.0;
                self.text(x, r.y + r.h - 10.0 * size, size, &label, WHITE);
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
        self.rect(Rect { x: cx - u, y: cy - u, w: 2.0 * u, h: 2.0 * u }, WHITE);
        for (dx, dy, w, h) in
            [(-7.0, -0.5, 3.0, 1.0), (4.0, -0.5, 3.0, 1.0), (-0.5, -7.0, 1.0, 3.0), (-0.5, 4.0, 1.0, 3.0)]
        {
            self.rect(Rect { x: cx + dx * u, y: cy + dy * u, w: w * u, h: h * u }, [234, 226, 206, 170]);
        }
    }

    pub(super) fn bar(&mut self, r: Rect, fraction: f32, color: Color) {
        self.rect(r, SHADOW);
        self.rect(Rect { w: r.w * fraction.clamp(0.0, 1.0), ..r }, color);
    }

    pub(super) fn hud(&mut self, state: &UiState) {
        let u = self.unit;
        let session = state.session;
        let survival = session.mode == Mode::Survival;
        // Eyes opening after a night asleep.
        let asleep = session.nap.map_or(0.0, |n| ((n.age - NAP_WATCH) / NAP_FADE).clamp(0.0, 1.0));
        let dim = asleep.max(session.doze / DOZE);
        if dim > 0.0 {
            let dark = (dim * 255.0) as u8;
            self.rect(Rect { x: 0.0, y: 0.0, w: self.width, h: self.height }, [6, 6, 14, dark]);
        }
        let y = self.height - 30.0 * u;
        let width = 9.0 * 24.0 * u + 8.0 * 3.0 * u;
        let left = ((self.width - width) / 2.0).round();
        // The belt the pouches hang from.
        self.plate(
            Rect { x: left - 5.0 * u, y: y - 4.0 * u, w: width + 10.0 * u, h: 32.0 * u },
            [46, 34, 22, 225],
            EDGE,
        );
        self.slot_row(y, 0, &session.inventory, survival, Some(session.inventory.selected));
        for (i, slot) in session.inventory.slots.iter().take(HOTBAR).enumerate() {
            let x = left + i as f32 * 27.0 * u;
            self.glyphs(x + 3.0 * u, y + 2.0 * u, (u / 2.0).max(1.0), &(i + 1).to_string(), DIM);
            if slot.is_some_and(|s| s.block == Block::WateringCan) && survival {
                let gauge = Rect { x: x + 4.0 * u, y: y + 19.0 * u, w: 16.0 * u, h: 2.0 * u };
                self.bar(gauge, session.can_water as f32 / CAN_HOLDS as f32, [96, 160, 196, 255]);
            }
        }

        if let Some(block) = session.inventory.selected_block() {
            let ammunition = match block {
                Block::Bow => Some((Block::Arrow, "arrows")),
                Block::Musket => Some((Block::Bullet, "balls")),
                _ => None,
            };
            let label = match ammunition {
                Some((item, called)) if survival => {
                    format!("{} - {} {called}", block.name(), session.inventory.count(item))
                }
                _ => block.name().to_string(),
            };
            self.centered(y - 14.0 * u, u, &label, WHITE);
            // Under the crosshair: how far the bow is drawn, or the loading.
            let progress = match block {
                Block::Bow if session.draw > 0.0 => Some(session.draw / DRAW_SECONDS),
                Block::Musket if session.reload > 0.0 => Some(1.0 - session.reload / RELOAD_SECONDS),
                _ => None,
            };
            if let Some(progress) = progress {
                let gauge = Rect {
                    x: (self.width / 2.0 - 16.0 * u).round(),
                    y: (self.height / 2.0 + 10.0 * u).round(),
                    w: 32.0 * u,
                    h: 2.0 * u,
                };
                self.bar(gauge, progress, if progress >= 1.0 { ACCENT } else { WHITE });
            }
        }
        if let Some(vehicle) = session.riding.and_then(|i| session.vehicles.get(i)) {
            let state = match vehicle.kind {
                _ if vehicle.health <= 0.0 => " - broken, mend with planks",
                Craft::Cart if !vehicle.ox => " - no cow",
                _ => "",
            };
            let line = format!(
                "{} {:.0}/{:.0}{state} - Shift to get off",
                vehicle.kind.name(),
                vehicle.health,
                vehicle.kind.strength()
            );
            self.centered(y - 26.0 * u, u, &line, DIM);
        }
        if survival {
            self.vitals_card(state);
        }
    }

    /// Health, food and breath as labelled gauges in the lower left corner.
    fn vitals_card(&mut self, state: &UiState) {
        let u = self.unit;
        let vitals = &state.session.vitals;
        let mut gauges = vec![
            ("HEALTH", vitals.health / 20.0, [178, 66, 48, 255]),
            ("FOOD", vitals.food / MAX_FOOD, [196, 144, 60, 255]),
        ];
        if vitals.air < MAX_AIR {
            gauges.push(("BREATH", vitals.air / MAX_AIR, [96, 150, 180, 255]));
        }
        let rows = gauges.len() as f32;
        let shake = if state.hurt > 0.0 { ((state.hurt * 40.0).sin() * 2.0 * state.hurt).round() * u } else { 0.0 };
        let card = Rect {
            x: 5.0 * u + shake,
            y: self.height - (rows * 13.0 + 11.0) * u,
            w: 124.0 * u,
            h: (rows * 13.0 + 6.0) * u,
        };
        // Below the belt on a narrow screen, so it stays clear of it.
        let belt = (self.width - 250.0 * u) / 2.0;
        let lift = if card.x + card.w > belt { 34.0 * u } else { 0.0 };
        let card = Rect { y: card.y - lift, ..card };
        self.plate(card, PANEL, EDGE);
        for (i, (name, fraction, color)) in gauges.into_iter().enumerate() {
            let row = card.y + (5.0 + i as f32 * 13.0) * u;
            let small = (u / 2.0).max(1.0);
            self.text(card.x + 6.0 * u, row + 2.0 * u, small, name, DIM);
            // Ten notches that empty from the right.
            for notch in 0..10 {
                let x = card.x + (40.0 + notch as f32 * 7.8) * u;
                let part = (fraction * 10.0 - notch as f32).clamp(0.0, 1.0);
                let lean = 2.0 * u;
                let slice = |w: f32| [(x + lean, row), (x + lean + w, row), (x + w, row + 8.0 * u), (x, row + 8.0 * u)];
                self.quad(slice(6.0 * u), [14, 12, 8, 210]);
                if part > 0.0 {
                    self.quad(slice(6.0 * u * part), color);
                }
            }
        }
        let states = [
            (vitals.warmth < -FELT, "COLD", [160, 200, 224, 255]),
            (vitals.warmth > FELT, "HOT", [232, 138, 60, 255]),
            (vitals.wet > 0.3, "WET", [110, 160, 200, 255]),
            (vitals.food <= HUNGRY, "HUNGRY", [212, 164, 92, 255]),
        ];
        let mut x = card.x;
        for (_, name, color) in states.into_iter().filter(|s| s.0) {
            let w = Self::text_width(name, u) + 8.0 * u;
            self.plate(Rect { x, y: card.y - 14.0 * u, w, h: 12.0 * u }, PANEL, color);
            self.text(x + 4.0 * u, card.y - 11.5 * u, u, name, color);
            x += w + 3.0 * u;
        }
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
