//! The camera and light matrices, and what they can see.

use super::*;

/// Six planes (xyz = inward normal, w = offset) from a view-projection matrix.
pub(super) fn frustum_planes(m: Mat4) -> [Vec4; 6] {
    let [r0, r1, r2, r3] = [m.row(0), m.row(1), m.row(2), m.row(3)];
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2]
}

/// False only when the box lies entirely outside one plane.
pub(super) fn box_visible(planes: &[Vec4; 6], min: Vec3, max: Vec3) -> bool {
    planes.iter().all(|p| {
        let farthest = Vec3::new(
            if p.x >= 0.0 { max.x } else { min.x },
            if p.y >= 0.0 { max.y } else { min.y },
            if p.z >= 0.0 { max.z } else { min.z },
        );
        p.truncate().dot(farthest) + p.w >= 0.0
    })
}

pub(super) fn projection(fov_degrees: f32, aspect: f32, far: f32) -> Mat4 {
    glam::camera::rh::proj::directx::perspective(fov_degrees.to_radians(), aspect, 0.05, far)
}

pub(super) fn view_projection(view: &View, aspect: f32) -> Mat4 {
    let far = ((view.radius + 3) * SIZE) as f32 + HEIGHT as f32;
    projection(view.fov, aspect, far) * glam::camera::rh::view::look_to_mat4(view.eye, view.direction, Vec3::Y)
}

/// Where a point shows on the screen, from 0 to 1 across and down. None when
/// it is out of view.
pub fn on_screen(view: &View, aspect: f32, point: Vec3) -> Option<(f32, f32)> {
    let at = view_projection(view, aspect) * point.extend(1.0);
    let (x, y) = (at.x / at.w, at.y / at.w);
    (at.w > 0.1 && x.abs() < 1.0 && y.abs() < 1.0).then_some(((x + 1.0) / 2.0, (1.0 - y) / 2.0))
}

/// The sun's orthographic view of the area around the viewer. It moves in
/// whole shadow texels so edges do not crawl while walking.
pub(super) fn light_view_projection(eye: Vec3, light: Vec3, size: u32, reach: f32) -> Mat4 {
    let look = glam::camera::rh::view::look_to_mat4(eye + light * 220.0, -light, Vec3::Z);
    let r = reach;
    let ortho = glam::camera::rh::proj::directx::orthographic(-r, r, -r, r, 1.0, 440.0);
    let matrix = ortho * look;
    let half = size as f32 / 2.0;
    let origin = matrix.project_point3(Vec3::ZERO) * half;
    let snap = (origin.round() - origin) / half;
    Mat4::from_translation(Vec3::new(snap.x, snap.y, 0.0)) * matrix
}

/// The twelve edges of a block, slightly enlarged so they stay visible.
pub(super) fn outline_edges(cell: IVec3) -> [[f32; 3]; 24] {
    let lo = cell.as_vec3() - Vec3::splat(0.003);
    let corner = |i: usize| {
        let pick = |bit: usize, v: f32| v + if i & bit != 0 { 1.006 } else { 0.0 };
        [pick(1, lo.x), pick(2, lo.y), pick(4, lo.z)]
    };
    const EDGES: [(usize, usize); 12] =
        [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    std::array::from_fn(|i| {
        let (a, b) = EDGES[i / 2];
        corner(if i % 2 == 0 { a } else { b })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frustum_keeps_what_is_ahead_and_drops_what_is_behind() {
        let view = View {
            eye: Vec3::new(0.0, 60.0, 0.0),
            direction: Vec3::X,
            underwater: false,
            sight: 40.0,
            masked: false,
            headlamp: false,
            time: 0.0,
            radius: 8,
            fov: 75.0,
            shadows: 3,
            clouds: true,
            torch: None,
            flare: 0.0,
            heat: 0.0,
        };
        let planes = frustum_planes(view_projection(&view, 16.0 / 9.0));
        let visible = |x: f32| box_visible(&planes, Vec3::new(x, 0.0, -8.0), Vec3::new(x + 16.0, 128.0, 8.0));
        assert!(visible(32.0));
        assert!(!visible(-64.0));
    }

    #[test]
    fn the_shadow_map_covers_the_viewer() {
        let eye = Vec3::new(1234.5, 64.0, -987.25);
        let matrix = light_view_projection(eye, Vec3::new(0.3, 0.9, 0.3).normalize(), 2048, 72.0);
        let p = matrix.project_point3(eye);
        assert!(p.x.abs() < 0.01 && p.y.abs() < 0.01 && (0.0..1.0).contains(&p.z), "{p}");
    }
}
