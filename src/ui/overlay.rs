//! What creeps in from the edges of the screen: frost, heat and water.

use super::canvas::Canvas;
use super::*;

impl Canvas {
    /// A band round the screen, `color` at the edge and clear `depth` in.
    fn vignette(&mut self, depth: f32, color: Color) {
        let (w, h) = (self.width, self.height);
        let clear = [color[0], color[1], color[2], 0];
        let outer = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
        let inner = [(depth, depth), (w - depth, depth), (w - depth, h - depth), (depth, h - depth)];
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.shaded([outer[i], outer[j], inner[j], inner[i]], [color, color, clear, clear]);
        }
    }

    /// A point on the border for `t` in 0..1, and the direction inward.
    fn border(&self, t: f32) -> ((f32, f32), (f32, f32)) {
        let (w, h) = (self.width, self.height);
        let along = t * 2.0 * (w + h);
        if along < w {
            ((along, 0.0), (0.0, 1.0))
        } else if along < w + h {
            ((w, along - w), (-1.0, 0.0))
        } else if along < 2.0 * w + h {
            ((w - (along - w - h), h), (0.0, -1.0))
        } else {
            ((0.0, h - (along - 2.0 * w - h)), (1.0, 0.0))
        }
    }

    /// Ice growing in from the edges; `strength` is 0..1.
    pub(super) fn frost(&mut self, strength: f32) {
        if strength <= 0.0 {
            return;
        }
        let size = self.width.min(self.height);
        self.vignette(size * (0.08 + 0.2 * strength), [196, 228, 255, (190.0 * strength) as u8]);
        for i in 0..260 {
            let h = noise::hash(0xF205, i, 0, 0);
            let r = |shift: u32| ((h >> shift) % 1000) as f32 / 1000.0;
            let ((x, y), (ix, iy)) = self.border((i as f32 + r(0)) / 260.0);
            let long = size * (0.02 + 0.16 * r(10) * r(10)) * strength;
            let thick = self.unit * (1.5 + 4.0 * r(20)) * strength;
            // Leaning a little, as crystals do.
            let lean = (r(30) - 0.5) * long;
            let tip = (x + ix * long - iy * lean, y + iy * long + ix * lean);
            let base = [(x - iy * thick, y + ix * thick), (x + iy * thick, y - ix * thick)];
            let alpha = (210.0 * strength) as u8;
            let white = [235, 246, 255, alpha];
            self.shaded([base[0], tip, tip, base[1]], [white, [190, 224, 255, 0], [190, 224, 255, 0], white]);
            // A side branch halfway up.
            let half = ((x + tip.0) / 2.0, (y + tip.1) / 2.0);
            let branch = (half.0 + (ix - iy) * long * 0.22, half.1 + (iy + ix) * long * 0.22);
            let fine = self.unit;
            self.quad(
                [half, branch, branch, (half.0 + iy * fine, half.1 - ix * fine)],
                [224, 242, 255, alpha / 2 + 30],
            );
        }
    }

    /// A shimmering orange haze.
    pub(super) fn heat(&mut self, strength: f32, time: f32) {
        if strength <= 0.0 {
            return;
        }
        let size = self.width.min(self.height);
        let pulse = 0.85 + 0.15 * (time * 2.2).sin();
        self.vignette(size * 0.3, [255, 132, 32, (150.0 * strength * pulse) as u8]);
        // Waves of hot air rising along the bottom.
        for i in 0..48 {
            let h = noise::hash(0x4EA7, i, 0, 0);
            let r = |shift: u32| ((h >> shift) % 1000) as f32 / 1000.0;
            let rise = (time * (0.25 + 0.3 * r(0)) + r(10)).rem_euclid(1.0);
            let x = self.width * r(20) + (time * 3.0 + i as f32).sin() * 6.0 * self.unit;
            let y = self.height * (1.0 - 0.3 * rise);
            let alpha = (90.0 * strength * (1.0 - rise)) as u8;
            let (w, t) = ((10.0 + 24.0 * r(30)) * self.unit, 2.0 * self.unit);
            self.rect(Rect { x, y, w, h: t }, [255, 196, 120, alpha]);
        }
    }

    /// Drops running down near the edges after a soaking.
    pub(super) fn droplets(&mut self, wet: f32, time: f32) {
        if wet <= 0.05 {
            return;
        }
        for i in 0..36 {
            let h = noise::hash(0xD809, i, 0, 0);
            let r = |shift: u32| ((h >> shift) % 1000) as f32 / 1000.0;
            // Kept to the sides, out of the way of the view.
            let side = 0.02 + 0.17 * r(0);
            let x = self.width * if i % 2 == 0 { side } else { 1.0 - side };
            let fall = (time * (0.05 + 0.09 * r(10)) + r(20)).rem_euclid(1.0);
            let y = self.height * fall;
            let size = (2.0 + 3.0 * r(30)) * self.unit;
            let alpha = (130.0 * wet * (1.0 - fall * 0.6)) as u8;
            self.rect(Rect { x, y, w: size, h: size * 1.4 }, [120, 180, 236, alpha]);
            self.rect(Rect { x, y: y - size * 1.8, w: size * 0.4, h: size * 1.8 }, [150, 200, 244, alpha / 2]);
            self.rect(Rect { x: x + size * 0.2, y: y + size * 0.2, w: size * 0.3, h: size * 0.3 }, [255; 4]);
        }
    }
}
