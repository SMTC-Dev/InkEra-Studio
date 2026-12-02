use crate::layer::Layer;
use crate::tool::Pencil;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Symbolab çıktısındaki `(i, j, k) * Rx(a) * Ry(b) * Rz(c)` dönüşümü.
    /// `a`, `b`, `c` açıları radyan cinsindendir.
    pub fn rotate_xyz_row_order(self, a: f32, b: f32, c: f32) -> Self {
        let (sa, ca) = a.sin_cos();
        let (sb, cb) = b.sin_cos();
        let (sc, cc) = c.sin_cos();

        let i = self.x;
        let j = self.y;
        let k = self.z;

        let x = i * cb * cc
            + j * (sa * sb * cc + ca * sc)
            + k * (-ca * sb * cc + sa * sc);

        let y = -i * cb * sc
            + j * (ca * cc - sa * sb * sc)
            + k * (sa * cc + ca * sb * sc);

        let z = i * sb - j * sa * cb + k * ca * cb;

        Self { x, y, z }
    }
}

/// Merkezde duran `-half..=+half` boyutlu küpün 8 köşesi ve 12 kenar indeksi
pub fn unit_cube_mesh(half_size: f32) -> ([Vec3; 8], [(usize, usize); 12]) {
    let h = half_size;
    let vertices = [
        Vec3::new(-h, -h, -h), // 0
        Vec3::new( h, -h, -h), // 1
        Vec3::new( h,  h, -h), // 2
        Vec3::new(-h,  h, -h), // 3
        Vec3::new(-h, -h,  h), // 4
        Vec3::new( h, -h,  h), // 5
        Vec3::new( h,  h,  h), // 6
        Vec3::new(-h,  h,  h), // 7
    ];

    let edges = [
        (0, 1), (1, 2), (2, 3), (3, 0), // arka yüz
        (4, 5), (5, 6), (6, 7), (7, 4), // ön yüz
        (0, 4), (1, 5), (2, 6), (3, 7), // derinlik kenarları
    ];

    (vertices, edges)
}

/// 3B noktayı tuval piksel koordinatlarına `(x_px, y_px)` izdüşürür.
/// `fov_distance > 0.0` ise basit perspektif uygular, aksi halde ortografik izdüşüm yapar.
pub fn project_to_canvas(
    point: Vec3,
    canvas_width: i32,
    canvas_height: i32,
    scale: f32,
    fov_distance: f32,
) -> (f32, f32) {
    let perspective_factor = if fov_distance > 0.0 {
        let denom = (fov_distance - point.z).max(0.1);
        fov_distance / denom
    } else {
        1.0
    };

    let cx = (canvas_width as f32) * 0.5;
    let cy = (canvas_height as f32) * 0.5;

    let sx = cx + point.x * scale * perspective_factor;
    let sy = cy - point.y * scale * perspective_factor;
    (sx, sy)
}

/// Döndürülmüş tel kafes küpü verilen katmana `Pencil` kullanarak çizer.
pub fn draw_wireframe_cube(
    layer: &mut Layer,
    pencil: &mut Pencil,
    half_size: f32,
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    color_argb: u32,
    stroke_size: i32,
) {
    let w = layer.width();
    let h = layer.height();
    if w <= 0 || h <= 0 {
        return;
    }

    let prev_size = pencil.get_size();
    pencil.set_color(color_argb);
    pencil.set_size(stroke_size);
    pencil.set_pressure(1.0);

    let (vertices, edges) = unit_cube_mesh(half_size);
    let projected: [(f32, f32); 8] = vertices.map(|v| {
        let rotated = v.rotate_xyz_row_order(rot_x, rot_y, rot_z);
        project_to_canvas(rotated, w, h, scale, fov_distance)
    });

    for (a, b) in edges {
        let (x0, y0) = projected[a];
        let (x1, y1) = projected[b];
        pencil.apply_line(layer, x0, y0, x1, y1, 1.0, 1.0);
    }

    pencil.set_size(prev_size);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn assert_vec3_approx(a: Vec3, b: Vec3, eps: f32) {
        assert!(
            (a.x - b.x).abs() <= eps
                && (a.y - b.y).abs() <= eps
                && (a.z - b.z).abs() <= eps,
            "Beklenen: {:?}, Bulunan: {:?}",
            b,
            a
        );
    }

    #[test]
    fn identity_rotation_keeps_vector_unchanged() {
        let v = Vec3::new(1.5, -2.25, 4.0);
        let r = v.rotate_xyz_row_order(0.0, 0.0, 0.0);
        assert_vec3_approx(r, v, 1e-6);
    }

    #[test]
    fn single_axis_rotations_match_expected_values() {
        let eps = 1e-5;

        let vx = Vec3::new(1.0, 2.0, 3.0).rotate_xyz_row_order(FRAC_PI_2, 0.0, 0.0);
        assert_vec3_approx(vx, Vec3::new(1.0, 3.0, -2.0), eps);

        let vy = Vec3::new(1.0, 2.0, 3.0).rotate_xyz_row_order(0.0, FRAC_PI_2, 0.0);
        assert_vec3_approx(vy, Vec3::new(-3.0, 2.0, 1.0), eps);

        let vz = Vec3::new(1.0, 2.0, 3.0).rotate_xyz_row_order(0.0, 0.0, FRAC_PI_2);
        assert_vec3_approx(vz, Vec3::new(2.0, -1.0, 3.0), eps);
    }

    #[test]
    fn unit_cube_has_8_vertices_and_12_edges() {
        let (verts, edges) = unit_cube_mesh(1.0);
        assert_eq!(verts.len(), 8);
        assert_eq!(edges.len(), 12);
    }

    #[test]
    fn project_to_canvas_centers_origin() {
        let (x, y) = project_to_canvas(Vec3::new(0.0, 0.0, 0.0), 800, 600, 100.0, 5.0);
        assert!((x - 400.0).abs() < 1e-5);
        assert!((y - 300.0).abs() < 1e-5);
    }

    #[test]
    fn draw_wireframe_cube_writes_pixels_to_layer() {
        let mut layer = Layer::new(256, 256, "Guide".to_string());
        let mut pencil = Pencil::new();

        draw_wireframe_cube(
            &mut layer,
            &mut pencil,
            1.0,
            0.4,
            0.7,
            0.2,
            60.0,
            5.0,
            0xFFFF_8800,
            3,
        );

        let painted_count = layer.pixels().iter().filter(|&&px| px != 0x0000_0000).count();
        assert!(painted_count > 0, "Küp kenarları katmanda piksel üretmeli");
    }
}
