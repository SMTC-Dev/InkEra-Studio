use crate::layer::Layer;

pub struct Pencil {
    color: u32,
    size: i32,
    current_pressure: f32,
    dist_accumulator: f32,
    hardness: f32,
    spacing_ratio: f32,
    opacity: f32,
    min_size_ratio: f32,
    grain: f32,
}

#[inline]
fn pixel_grain_noise(x: i32, y: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393))
        .wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

impl Pencil {
    pub fn new() -> Self {
        Self {
            color: 0xFF00_0000,
            size: 6,
            current_pressure: 1.0,
            dist_accumulator: 0.0,
            hardness: 0.92,
            spacing_ratio: 0.10,
            opacity: 1.0,
            min_size_ratio: 0.15,
            grain: 0.0,
        }
    }

    #[inline]
    pub fn set_color(&mut self, c: u32) {
        self.color = c;
    }

    #[inline]
    pub fn set_size(&mut self, s: i32) {
        self.size = s.clamp(1, 200);
    }

    #[inline]
    pub fn get_size(&self) -> i32 {
        self.size
    }

    #[inline]
    pub fn set_pressure(&mut self, p: f32) {
        self.current_pressure = p.clamp(0.0, 1.0);
    }

    #[inline]
    pub fn set_params(
        &mut self,
        hardness: f32,
        spacing_ratio: f32,
        opacity: f32,
        min_size_ratio: f32,
        grain: f32,
    ) {
        self.hardness = hardness.clamp(0.05, 1.0);
        self.spacing_ratio = spacing_ratio.clamp(0.04, 1.0);
        self.opacity = opacity.clamp(0.05, 1.0);
        self.min_size_ratio = min_size_ratio.clamp(0.05, 1.0);
        self.grain = grain.clamp(0.0, 1.0);
    }

    pub fn apply(&mut self, layer: &mut Layer, cx: i32, cy: i32) {
        let effective_pressure =
            self.min_size_ratio + (1.0 - self.min_size_ratio) * self.current_pressure;
        let dynamic_size = ((self.size as f32) * effective_pressure).max(1.0);
        let radius = dynamic_size / 2.0;

        if radius <= 0.5 {
            if self.color != 0x0000_0000 {
                layer.set_pixel(cx, cy, self.color);
            } else {
                layer.set_pixel(cx, cy, 0x0000_0000);
            }
            return;
        }

        let int_radius = radius.ceil() as i32;
        let r2 = radius * radius;
        let inner_r = radius * self.hardness;
        let feather_span = (radius - inner_r).max(1.0);

        let src_color = self.color;
        let src_base_a = (((src_color >> 24) & 0xFF) as f32) * self.opacity;
        let src_r = ((src_color >> 16) & 0xFF) as f32;
        let src_g = ((src_color >> 8) & 0xFF) as f32;
        let src_b = (src_color & 0xFF) as f32;
        let is_eraser = src_color == 0x0000_0000;

        for dy in -int_radius..=int_radius {
            for dx in -int_radius..=int_radius {
                let dist_sq = (dx * dx + dy * dy) as f32;
                if dist_sq <= r2 {
                    let dist = dist_sq.sqrt();
                    let mut alpha_factor = if dist <= inner_r {
                        1.0_f32
                    } else {
                        ((radius - dist) / feather_span).clamp(0.0, 1.0)
                    };

                    // Yumuşak fırça geçişi (smoothstep)
                    if self.hardness < 0.9 && alpha_factor > 0.0 && alpha_factor < 1.0 {
                        alpha_factor = alpha_factor * alpha_factor * (3.0 - 2.0 * alpha_factor);
                    }

                    let px = cx + dx;
                    let py = cy + dy;

                    // Kurşun kalem / kömür kağıt dokusu (grain)
                    if self.grain > 0.01 {
                        let n = pixel_grain_noise(px, py);
                        alpha_factor *= 1.0 - self.grain * (1.0 - n);
                    }

                    if alpha_factor > 0.015 {
                        let existing = layer.get_pixel(px, py);
                        let dst_a = (existing >> 24) & 0xFF;

                        if is_eraser {
                            if dst_a > 0 {
                                let erase_strength = (alpha_factor * self.opacity).clamp(0.0, 1.0);
                                let new_a_f = (dst_a as f32) * (1.0 - erase_strength);
                                let mut new_a = new_a_f.clamp(0.0, 255.0) as u32;
                                if new_a < 5 {
                                    new_a = 0;
                                }
                                layer.set_pixel(px, py, (new_a << 24) | (existing & 0x00FF_FFFF));
                            }
                        } else {
                            let applied_a = ((src_base_a * alpha_factor) as u32).min(255);
                            if applied_a > 0 {
                                let src_rgb = src_color & 0x00FF_FFFF;
                                if dst_a == 0 {
                                    layer.set_pixel(px, py, (applied_a << 24) | src_rgb);
                                } else {
                                    let dst_r = ((existing >> 16) & 0xFF) as f32;
                                    let dst_g = ((existing >> 8) & 0xFF) as f32;
                                    let dst_b = (existing & 0xFF) as f32;

                                    let s_a = (applied_a as f32) / 255.0;
                                    let d_a = (dst_a as f32) / 255.0;
                                    let out_a = s_a + d_a * (1.0 - s_a);

                                    if out_a > 0.0 {
                                        let inv_sa = 1.0 - s_a;
                                        let final_r = (((src_r * s_a + dst_r * d_a * inv_sa) / out_a) as u32).min(255);
                                        let final_g = (((src_g * s_a + dst_g * d_a * inv_sa) / out_a) as u32).min(255);
                                        let final_b = (((src_b * s_a + dst_b * d_a * inv_sa) / out_a) as u32).min(255);
                                        let final_a = ((out_a * 255.0) as u32).min(255);

                                        layer.set_pixel(
                                            px,
                                            py,
                                            (final_a << 24) | (final_r << 16) | (final_g << 8) | final_b,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn apply_line(
        &mut self,
        layer: &mut Layer,
        mut x0: f32,
        mut y0: f32,
        x1: f32,
        y1: f32,
        mut pressure_start: f32,
        pressure_end: f32,
    ) {
        let mut dx = x1 - x0;
        let mut dy = y1 - y0;
        let mut total_dist = dx.hypot(dy);

        if total_dist == 0.0 {
            self.set_pressure(pressure_end);
            self.apply(layer, x0.round() as i32, y0.round() as i32);
            self.dist_accumulator = 0.0;
            return;
        }

        let avg_p = (pressure_start + pressure_end) * 0.5;
        let eff_p = self.min_size_ratio + (1.0 - self.min_size_ratio) * avg_p;
        let current_size = (self.size as f32) * eff_p;
        let spacing = (current_size * self.spacing_ratio).max(0.5);

        let mut distance_to_next_stamp = spacing - self.dist_accumulator;

        while distance_to_next_stamp <= total_dist {
            let t = distance_to_next_stamp / total_dist;

            let px = x0 + t * dx;
            let py = y0 + t * dy;
            let pp = pressure_start + t * (pressure_end - pressure_start);

            self.set_pressure(pp);
            self.apply(layer, px.round() as i32, py.round() as i32);

            self.dist_accumulator = 0.0;
            total_dist -= distance_to_next_stamp;

            x0 = px;
            y0 = py;
            pressure_start = pp;
            dx = x1 - x0;
            dy = y1 - y0;

            distance_to_next_stamp = spacing;
        }

        self.dist_accumulator += total_dist;
    }
}
