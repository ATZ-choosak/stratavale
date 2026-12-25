//! The lines that show what the wrench has coupled.

use super::*;

/// The couplings made with the wrench, and the part it has hold of.
pub fn couplings(out: &mut Vec<FxVertex>, links: &[(IVec3, IVec3)], held: Option<IVec3>, time: f32) {
    let middle = |p: IVec3| p.as_vec3() + Vec3::splat(0.5);
    for &(a, b) in links {
        // Over the top, so it can be followed across a deck.
        let (from, to) = (middle(a), middle(b));
        let high = Vec3::Y * (from.y.max(to.y) + 0.8);
        let path = [from, from * Vec3::new(1.0, 0.0, 1.0) + high, to * Vec3::new(1.0, 0.0, 1.0) + high, to];
        for pair in path.windows(2) {
            let along = (pair[1] - pair[0]).normalize_or_zero();
            let wide = if along.y.abs() > 0.9 { Vec3::X } else { along.cross(Vec3::Y) } * 0.025;
            let (p, q) = (pair[0], pair[1]);
            quad(out, [p - wide, q - wide, q + wide, p + wide], [255, 190, 60, 230], 0.0, 0.0);
        }
    }
    if let Some(at) = held {
        let pulse = 0.54 + (time * 6.0).sin() * 0.03;
        let c = middle(at) + Vec3::Y * pulse;
        let corners = [c - Vec3::X * 0.5, c - Vec3::Z * 0.5, c + Vec3::X * 0.5, c + Vec3::Z * 0.5];
        quad(out, corners, [255, 190, 60, 140], 0.0, 0.0);
    }
}
