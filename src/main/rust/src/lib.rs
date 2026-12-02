mod layer;
mod layer_manager;
mod math3d;
mod mesh_loader;
mod tool;

use crate::layer_manager::LayerManager;
use crate::tool::Pencil;
use std::ffi::{c_char, c_void, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub type InkEraEngineHandle = *mut c_void;

struct InkEraEngine {
    layer_manager: LayerManager,
    pencil: Pencil,
    next_layer_serial: i32,
    guide_edges: Vec<(math3d::Vec3, math3d::Vec3)>,
    guide_triangles: Vec<mesh_loader::Triangle>,
}

impl InkEraEngine {
    fn new(width: i32, height: i32) -> Self {
        let mut pencil = Pencil::new();
        pencil.set_size(6);
        eprintln!(
            "[InkEra][Rust] Engine oluşturuldu: {}x{} (Varsayılan fırça çapı: 6px)",
            width, height
        );
        Self {
            layer_manager: LayerManager::new(width, height),
            pencil,
            next_layer_serial: 2,
            guide_edges: Vec::new(),
            guide_triangles: Vec::new(),
        }
    }

    fn consume_next_layer_serial(&mut self) -> i32 {
        let current_count = self.layer_manager.get_layer_count() + 1;
        self.next_layer_serial = self.next_layer_serial.max(current_count);
        let val = self.next_layer_serial;
        self.next_layer_serial += 1;
        val
    }

    fn reset_canvas(&mut self, width: i32, height: i32) {
        self.layer_manager = LayerManager::new(width, height);
        self.next_layer_serial = 2;
        self.guide_edges.clear();
        self.guide_triangles.clear();
        eprintln!("[InkEra][Rust] Engine canvas sıfırlandı: {}x{}", width, height);
    }

    fn load_page_file(&mut self, file_path: &str) -> bool {
        if file_path.is_empty() {
            eprintln!("[InkEra][Rust][WARN] loadPage: Dosya yolu boş.");
            return false;
        }
        let Some((fw, fh)) = LayerManager::read_file_dimensions(file_path) else {
            eprintln!("[InkEra][Rust][WARN] loadPage: Dosya boyutları okunamadı: {}", file_path);
            return false;
        };
        let mut candidate = LayerManager::new(fw, fh);
        if !candidate.load_from_file(file_path) {
            eprintln!("[InkEra][Rust][WARN] loadPage: Dosya yüklenemedi: {}", file_path);
            return false;
        }
        self.layer_manager = candidate;
        self.next_layer_serial = self.layer_manager.get_layer_count() + 1;
        eprintln!("[InkEra][Rust] Sayfa yüklendi: {} ({}x{})", file_path, fw, fh);
        true
    }
}

fn ffi_guard<R, F: FnOnce() -> R>(default: R, f: F) -> R {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        eprintln!("[InkEra][Rust][ERROR] FFI sınırında beklenmeyen panic yakalandı.");
        default
    })
}

unsafe fn engine_from_handle<'a>(handle: InkEraEngineHandle) -> Option<&'a mut InkEraEngine> {
    if handle.is_null() {
        None
    } else {
        Some(&mut *(handle as *mut InkEraEngine))
    }
}

unsafe fn cstr_to_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok()
}

#[inline]
fn buffer_len(width: i32, height: i32) -> usize {
    (width.max(0) as usize).saturating_mul(height.max(0) as usize)
}

#[inline]
fn scale_argb_intensity(argb: u32, factor: f32) -> u32 {
    let a = (argb >> 24) & 0xFF;
    let r = (((argb >> 16) & 0xFF) as f32 * factor).clamp(0.0, 255.0) as u32;
    let g = (((argb >> 8) & 0xFF) as f32 * factor).clamp(0.0, 255.0) as u32;
    let b = ((argb & 0xFF) as f32 * factor).clamp(0.0, 255.0) as u32;
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Üçgenleri Z-Buffer'a rasterize eder. `shade_surface` true ise görünür yüzeyleri gradyanla boyar.
fn rasterize_triangles_zbuffer(
    layer: &mut layer::Layer,
    zbuf: &mut [f32],
    triangles: &[mesh_loader::Triangle],
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    shade_surface: bool,
    light_density: f32,
    base_color_argb: u32,
) {
    let w = layer.width();
    let h = layer.height();
    if w <= 0 || h <= 0 || triangles.is_empty() {
        return;
    }

    let density = light_density.clamp(0.05, 1.0);
    let lx = 0.45_f32;
    let ly = 0.65_f32;
    let lz = 0.61_f32;
    let llen = (lx * lx + ly * ly + lz * lz).sqrt();
    let (ldx, ldy, ldz) = (lx / llen, ly / llen, lz / llen);

    let pixels = layer.pixels_mut();
    let w_usize = w as usize;

    for tri in triangles {
        let ra = tri.a.rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let rb = tri.b.rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let rc = tri.c.rotate_xyz_row_order(rot_x, rot_y, rot_z);

        // Kameranın arkasına düşen üçgenleri atla
        if fov_distance > 0.0
            && (ra.z >= fov_distance - 0.12
                || rb.z >= fov_distance - 0.12
                || rc.z >= fov_distance - 0.12)
        {
            continue;
        }

        let (ax, ay) = math3d::project_to_canvas(ra, w, h, scale, fov_distance);
        let (bx, by) = math3d::project_to_canvas(rb, w, h, scale, fov_distance);
        let (cx, cy) = math3d::project_to_canvas(rc, w, h, scale, fov_distance);

        let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        if area.abs() < 1e-4 {
            continue;
        }
        let inv_area = 1.0 / area;

        let min_x = ax.min(bx).min(cx).floor().max(0.0) as i32;
        let max_x = ax.max(bx).max(cx).ceil().min((w - 1) as f32) as i32;
        let min_y = ay.min(by).min(cy).floor().max(0.0) as i32;
        let max_y = ay.max(by).max(cy).ceil().min((h - 1) as f32) as i32;

        if min_x > max_x || min_y > max_y {
            continue;
        }

        let shaded_color = if shade_surface {
            let ux = rb.x - ra.x;
            let uy = rb.y - ra.y;
            let uz = rb.z - ra.z;
            let vx = rc.x - ra.x;
            let vy = rc.y - ra.y;
            let vz = rc.z - ra.z;

            let mut nx = uy * vz - uz * vy;
            let mut ny = uz * vx - ux * vz;
            let mut nz = ux * vy - uy * vx;

            // Ters sarımlı üçgenlerde normali kameraya çevir
            if nz < 0.0 {
                nx = -nx;
                ny = -ny;
                nz = -nz;
            }

            let nlen = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
            let ndotl = ((nx / nlen) * ldx + (ny / nlen) * ldy + (nz / nlen) * ldz).max(0.0);
            let shade = (0.14 + 0.72 * ndotl) * density;
            scale_argb_intensity(base_color_argb, shade.clamp(0.10, 0.92))
        } else {
            0
        };

        for py in min_y..=max_y {
            let fy = py as f32 + 0.5;
            let row_off = (py as usize) * w_usize;
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;

                let w0 = ((bx - fx) * (cy - fy) - (by - fy) * (cx - fx)) * inv_area;
                let w1 = ((cx - fx) * (ay - fy) - (cy - fy) * (ax - fx)) * inv_area;
                let w2 = 1.0 - w0 - w1;

                if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                    let z = w0 * ra.z + w1 * rb.z + w2 * rc.z;
                    let idx = row_off + (px as usize);
                    if z > zbuf[idx] {
                        zbuf[idx] = z;
                        if shade_surface {
                            pixels[idx] = shaded_color;
                        }
                    }
                }
            }
        }
    }
}

/// Döndürülmüş 3B kenarları Z-Buffer testinden geçirerek çizer (arkada kalan kısımlar gizlenir).
fn draw_z_tested_edges(
    layer: &mut layer::Layer,
    zbuf: &[f32],
    rotated_edges: &[(math3d::Vec3, math3d::Vec3)],
    scale: f32,
    fov_distance: f32,
    color_argb: u32,
    stroke_size: i32,
) {
    let w = layer.width();
    let h = layer.height();
    if w <= 0 || h <= 0 || rotated_edges.is_empty() {
        return;
    }

    let pixels = layer.pixels_mut();
    let w_usize = w as usize;
    let radius = ((stroke_size - 1) / 2).clamp(0, 3);
    // Çizginin kendi yüzeyinin z değeriyle çakışmaması (z-fighting) için küçük bir derinlik payı
    let z_bias = 0.015_f32;

    for &(r0, r1) in rotated_edges {
        if fov_distance > 0.0
            && (r0.z >= fov_distance - 0.12 || r1.z >= fov_distance - 0.12)
        {
            continue;
        }

        let (x0, y0) = math3d::project_to_canvas(r0, w, h, scale, fov_distance);
        let (x1, y1) = math3d::project_to_canvas(r1, w, h, scale, fov_distance);

        let dx = x1 - x0;
        let dy = y1 - y0;
        let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 2000.0) as i32;
        let inv_steps = 1.0 / (steps as f32);

        for i in 0..=steps {
            let t = (i as f32) * inv_steps;
            let px = (x0 + dx * t).round() as i32;
            let py = (y0 + dy * t).round() as i32;
            if px < 0 || px >= w || py < 0 || py >= h {
                continue;
            }

            let pz = r0.z + (r1.z - r0.z) * t;
            let idx = (py as usize) * w_usize + (px as usize);
            if pz + z_bias >= zbuf[idx] {
                if radius == 0 {
                    pixels[idx] = color_argb;
                } else {
                    for oy in -radius..=radius {
                        let ny = py + oy;
                        if ny < 0 || ny >= h {
                            continue;
                        }
                        let nrow = (ny as usize) * w_usize;
                        for ox in -radius..=radius {
                            let nx = px + ox;
                            if nx >= 0 && nx < w {
                                pixels[nrow + (nx as usize)] = color_argb;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn createEngine(width: i32, height: i32) -> InkEraEngineHandle {
    ffi_guard(std::ptr::null_mut(), || {
        if width <= 0 || height <= 0 {
            eprintln!("[InkEra][Rust][ERROR] createEngine: Geçersiz canvas boyutu.");
            return std::ptr::null_mut();
        }
        let engine = Box::new(InkEraEngine::new(width, height));
        Box::into_raw(engine) as InkEraEngineHandle
    })
}

#[no_mangle]
pub extern "C" fn destroyEngine(engine_handle: InkEraEngineHandle) {
    ffi_guard((), || {
        if engine_handle.is_null() {
            return;
        }
        unsafe {
            let _ = Box::from_raw(engine_handle as *mut InkEraEngine);
        }
        eprintln!("[InkEra][Rust] Engine yok edildi.");
    });
}

#[no_mangle]
pub extern "C" fn beginStrokeSnapshot(engine_handle: InkEraEngineHandle) {
    ffi_guard((), || unsafe {
        if let Some(engine) = engine_from_handle(engine_handle) {
            engine.layer_manager.push_undo_state();
        }
    });
}

#[no_mangle]
pub extern "C" fn undoAction(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            if !engine.layer_manager.undo() {
                return false;
            }
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn redoAction(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            if !engine.layer_manager.redo() {
                return false;
            }
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn clearCanvas(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    color_argb: u32,
) {
    ffi_guard((), || {
        if pixel_buffer.is_null() {
            return;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return;
            };
            engine.reset_canvas(width, height);
            if color_argb != 0xFFFF_FFFF {
                if let Some(layer) = engine.layer_manager.get_active_layer_mut() {
                    layer.pixels_mut().fill(color_argb);
                }
            }
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
        }
    });
}

#[no_mangle]
pub extern "C" fn addNewLayer(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            engine.layer_manager.push_undo_state();
            let layer_name = format!("Katman {}", engine.consume_next_layer_serial());
            if !engine.layer_manager.add_layer(layer_name) {
                return false;
            }
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn setActiveLayer(engine_handle: InkEraEngineHandle, index: i32) -> bool {
    ffi_guard(false, || unsafe {
        let Some(engine) = engine_from_handle(engine_handle) else {
            return false;
        };
        engine.layer_manager.set_active_layer(index)
    })
}

#[no_mangle]
pub extern "C" fn setBrushSize(engine_handle: InkEraEngineHandle, size: i32) {
    ffi_guard((), || unsafe {
        if let Some(engine) = engine_from_handle(engine_handle) {
            if engine.pencil.get_size() != size {
                engine.pencil.set_size(size);
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn getBrushSize(engine_handle: InkEraEngineHandle) -> i32 {
    ffi_guard(1, || unsafe {
        engine_from_handle(engine_handle).map_or(1, |e| e.pencil.get_size())
    })
}

#[no_mangle]
pub extern "C" fn usePencil(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    x0: i32,
    y0: i32,
    pressure_start: f32,
    x1: i32,
    y1: i32,
    pressure_end: f32,
    color_argb: u32,
) {
    ffi_guard((), || {
        if pixel_buffer.is_null() {
            return;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return;
            };
            let brush_half = (engine.pencil.get_size() / 2) + 4;
            let active_vis = engine
                .layer_manager
                .get_active_layer_mut()
                .and_then(|l| if l.is_visible() { Some(l) } else { None });

            let Some(active_layer) = active_vis else {
                return;
            };

            engine.pencil.set_color(color_argb);
            if x0 == x1 && y0 == y1 {
                engine.pencil.set_pressure(pressure_end);
                engine.pencil.apply(active_layer, x1, y1);
            } else {
                engine.pencil.apply_line(
                    active_layer,
                    x0 as f32,
                    y0 as f32,
                    x1 as f32,
                    y1 as f32,
                    pressure_start,
                    pressure_end,
                );
            }

            engine.layer_manager.render_region(
                pixel_buffer,
                buffer_len(width, height),
                x0.min(x1) - brush_half,
                y0.min(y1) - brush_half,
                x0.max(x1) + brush_half,
                y0.max(y1) + brush_half,
            );
        }
    });
}

#[no_mangle]
pub extern "C" fn useEraser(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    x0: i32,
    y0: i32,
    pressure_start: f32,
    x1: i32,
    y1: i32,
    pressure_end: f32,
) {
    usePencil(
        engine_handle,
        pixel_buffer,
        width,
        height,
        x0,
        y0,
        pressure_start,
        x1,
        y1,
        pressure_end,
        0x0000_0000,
    );
}

#[no_mangle]
pub extern "C" fn useBucketFill(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    start_x: i32,
    start_y: i32,
    fill_color_argb: u32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };

            let (lw, lh, target_color) = {
                let Some(layer) = engine.layer_manager.get_active_layer_mut() else {
                    return false;
                };
                if !layer.is_visible() {
                    return false;
                }
                let lw = layer.width();
                let lh = layer.height();
                if start_x < 0 || start_x >= lw || start_y < 0 || start_y >= lh {
                    return false;
                }
                let target = layer.get_pixel(start_x, start_y);
                if target == fill_color_argb {
                    return false;
                }
                (lw, lh, target)
            };

            engine.layer_manager.push_undo_state();

            let (mut min_x, mut max_x, mut min_y, mut max_y) = (start_x, start_x, start_y, start_y);

            if let Some(layer) = engine.layer_manager.get_active_layer_mut() {
                let w_usize = lw as usize;
                let pixels = layer.pixels_mut();
                let mut stack: Vec<(i32, i32)> = Vec::with_capacity(4096);
                stack.push((start_x, start_y));

                while let Some((x, y)) = stack.pop() {
                    let row = (y as usize) * w_usize;
                    let mut lx = x;
                    while lx >= 0 && pixels[row + (lx as usize)] == target_color {
                        pixels[row + (lx as usize)] = fill_color_argb;
                        lx -= 1;
                    }
                    lx += 1;

                    let mut rx = x + 1;
                    while rx < lw && pixels[row + (rx as usize)] == target_color {
                        pixels[row + (rx as usize)] = fill_color_argb;
                        rx += 1;
                    }
                    rx -= 1;

                    min_x = min_x.min(lx);
                    max_x = max_x.max(rx);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);

                    let scan_line = |ny: i32, st: &mut Vec<(i32, i32)>| {
                        let nrow = (ny as usize) * w_usize;
                        let mut in_span = false;
                        for sx in lx..=rx {
                            if pixels[nrow + (sx as usize)] == target_color {
                                if !in_span {
                                    st.push((sx, ny));
                                    in_span = true;
                                }
                            } else {
                                in_span = false;
                            }
                        }
                    };

                    if y > 0 {
                        scan_line(y - 1, &mut stack);
                    }
                    if y + 1 < lh {
                        scan_line(y + 1, &mut stack);
                    }
                }
            }

            engine.layer_manager.render_region(
                pixel_buffer,
                buffer_len(width, height),
                min_x,
                min_y,
                max_x,
                max_y,
            );
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn setLayerVisibility(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    index: i32,
    is_visible: bool,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            if !engine.layer_manager.set_layer_visibility(index, is_visible) {
                return false;
            }
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn setLayerOpacity(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    index: i32,
    opacity: f32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            if !engine.layer_manager.set_layer_opacity(index, opacity) {
                return false;
            }
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn setLayerName(
    engine_handle: InkEraEngineHandle,
    index: i32,
    new_name: *const c_char,
) -> bool {
    ffi_guard(false, || {
        let Some(name_str) = (unsafe { cstr_to_str(new_name) }) else {
            return false;
        };
        if name_str.is_empty() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            let same = engine
                .layer_manager
                .get_layer(index)
                .map_or(true, |l| l.get_name() == name_str);
            if same {
                return false;
            }
            engine.layer_manager.push_undo_state();
            engine.layer_manager.set_layer_name(index, name_str)
        }
    })
}

#[no_mangle]
pub extern "C" fn deleteLayer(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    index: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            if !engine.layer_manager.can_remove_layer(index) {
                return false;
            }
            engine.layer_manager.push_undo_state();
            engine.layer_manager.remove_layer(index);
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn moveLayer(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    from_index: i32,
    to_index: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            if !engine.layer_manager.can_move_layer(from_index, to_index) {
                return false;
            }
            engine.layer_manager.push_undo_state();
            engine.layer_manager.move_layer(from_index, to_index);
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn savePage(engine_handle: InkEraEngineHandle, file_path: *const c_char) -> bool {
    ffi_guard(false, || {
        let Some(path_str) = (unsafe { cstr_to_str(file_path) }) else {
            return false;
        };
        if path_str.is_empty() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            engine.layer_manager.save_to_file(path_str)
        }
    })
}

#[no_mangle]
pub extern "C" fn loadPage(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    file_path: *const c_char,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        let Some(path_str) = (unsafe { cstr_to_str(file_path) }) else {
            return false;
        };
        if path_str.is_empty() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            let Some((fw, fh)) = LayerManager::read_file_dimensions(path_str) else {
                return false;
            };
            if fw != width || fh != height {
                return false;
            }
            if !engine.load_page_file(path_str) {
                return false;
            }
            engine.layer_manager.render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn getPageSize(file_path: *const c_char) -> i64 {
    ffi_guard(0, || {
        let Some(path_str) = (unsafe { cstr_to_str(file_path) }) else {
            return 0;
        };
        if path_str.is_empty() {
            return 0;
        }
        let Some((w, h)) = LayerManager::read_file_dimensions(path_str) else {
            return 0;
        };
        (((w as u32) as i64) << 32) | ((h as u32) as i64)
    })
}

#[no_mangle]
pub extern "C" fn getLayerCount(engine_handle: InkEraEngineHandle) -> i32 {
    ffi_guard(0, || unsafe {
        engine_from_handle(engine_handle).map_or(0, |e| e.layer_manager.get_layer_count())
    })
}

#[no_mangle]
pub extern "C" fn getActiveLayerIndex(engine_handle: InkEraEngineHandle) -> i32 {
    ffi_guard(-1, || unsafe {
        engine_from_handle(engine_handle).map_or(-1, |e| e.layer_manager.get_active_layer_index())
    })
}

#[no_mangle]
pub extern "C" fn getLayerVisibility(engine_handle: InkEraEngineHandle, index: i32) -> bool {
    ffi_guard(false, || unsafe {
        engine_from_handle(engine_handle).map_or(false, |e| e.layer_manager.get_layer_visibility(index))
    })
}

#[no_mangle]
pub extern "C" fn getLayerOpacity(engine_handle: InkEraEngineHandle, index: i32) -> f32 {
    ffi_guard(0.0, || unsafe {
        engine_from_handle(engine_handle).map_or(0.0, |e| e.layer_manager.get_layer_opacity(index))
    })
}

#[no_mangle]
pub extern "C" fn copyLayerName(
    engine_handle: InkEraEngineHandle,
    index: i32,
    output_buffer: *mut u8,
    buffer_size: i32,
) -> i32 {
    ffi_guard(0, || unsafe {
        engine_from_handle(engine_handle)
            .map_or(0, |e| e.layer_manager.copy_layer_name(index, output_buffer, buffer_size))
    })
}

#[no_mangle]
pub extern "C" fn drawWireframeCubeGuide(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    half_size: f32,
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    color_argb: u32,
    stroke_size: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };

            let can_draw = engine
                .layer_manager
                .get_active_layer_mut()
                .map_or(false, |l| l.is_visible());
            if !can_draw {
                return false;
            }

            engine.layer_manager.push_undo_state();

            let Some(active_layer) = engine.layer_manager.get_active_layer_mut() else {
                return false;
            };

            math3d::draw_wireframe_cube(
                active_layer,
                &mut engine.pencil,
                half_size,
                rot_x,
                rot_y,
                rot_z,
                scale,
                fov_distance,
                color_argb,
                stroke_size,
            );

            engine
                .layer_manager
                .render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn loadGuideMesh(
    engine_handle: InkEraEngineHandle,
    file_path: *const c_char,
    crease_angle_deg: f32,
) -> bool {
    ffi_guard(false, || {
        let Some(path_str) = (unsafe { cstr_to_str(file_path) }) else {
            return false;
        };
        if path_str.is_empty() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            match mesh_loader::load_mesh_from_file(path_str) {
                Ok(mut mesh) => {
                    mesh.normalize_to_extent(2.0);
                    let edges = mesh.extract_feature_edges(crease_angle_deg);
                    eprintln!(
                        "[InkEra][Rust] Mesh yüklendi: {} (üçgen: {}, kenar: {})",
                        path_str,
                        mesh.triangles.len(),
                        edges.len()
                    );
                    engine.guide_edges = edges;
                    engine.guide_triangles = mesh.triangles;
                    true
                }
                Err(err) => {
                    eprintln!("[InkEra][Rust][ERROR] Mesh yüklenemedi: {}", err);
                    false
                }
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn renderGuideMesh(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    color_argb: u32,
    stroke_size: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            if engine.guide_edges.is_empty() {
                return false;
            }
            let can_draw = engine
                .layer_manager
                .get_active_layer_mut()
                .map_or(false, |l| l.is_visible());
            if !can_draw {
                return false;
            }

            engine.layer_manager.push_undo_state();
            let edges_copy = engine.guide_edges.clone();
            let Some(active_layer) = engine.layer_manager.get_active_layer_mut() else {
                return false;
            };

            mesh_loader::draw_mesh_guide(
                active_layer,
                &mut engine.pencil,
                &edges_copy,
                rot_x,
                rot_y,
                rot_z,
                scale,
                fov_distance,
                color_argb,
                stroke_size,
            );

            engine
                .layer_manager
                .render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn drawGroundGrid(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    half_extent: f32,
    spacing: f32,
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    color_argb: u32,
    stroke_size: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            let can_draw = engine
                .layer_manager
                .get_active_layer_mut()
                .map_or(false, |l| l.is_visible());
            if !can_draw {
                return false;
            }
            let Some(active_layer) = engine.layer_manager.get_active_layer_mut() else {
                return false;
            };
            mesh_loader::draw_ground_grid(
                active_layer,
                &mut engine.pencil,
                half_extent,
                spacing,
                rot_x,
                rot_y,
                rot_z,
                scale,
                fov_distance,
                color_argb,
                stroke_size,
            );
            engine
                .layer_manager
                .render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}

#[no_mangle]
pub extern "C" fn renderScenePreview(
    engine_handle: InkEraEngineHandle,
    pixel_buffer: *mut u32,
    width: i32,
    height: i32,
    bg_argb: u32,
    show_grid: bool,
    grid_half_extent: f32,
    grid_spacing: f32,
    grid_color_argb: u32,
    show_mesh: bool,
    show_back_lines: bool,
    show_light_surface: bool,
    _light_mode: i32,
    light_density: f32,
    mesh_color_argb: u32,
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    stroke_size: i32,
) -> bool {
    ffi_guard(false, || {
        if pixel_buffer.is_null() {
            return false;
        }
        unsafe {
            let Some(engine) = engine_from_handle(engine_handle) else {
                return false;
            };
            let edges_copy = if show_mesh {
                Some(engine.guide_edges.clone())
            } else {
                None
            };
            let tris_copy = if show_mesh {
                Some(engine.guide_triangles.clone())
            } else {
                None
            };
            let Some(active_layer) = engine.layer_manager.get_active_layer_mut() else {
                return false;
            };
            if !active_layer.is_visible() {
                return false;
            }

            active_layer.pixels_mut().fill(bg_argb);

            if show_grid {
                mesh_loader::draw_ground_grid(
                    active_layer,
                    &mut engine.pencil,
                    grid_half_extent,
                    grid_spacing,
                    rot_x,
                    rot_y,
                    rot_z,
                    scale,
                    fov_distance,
                    grid_color_argb,
                    1,
                );
            }

            if show_mesh {
                if show_back_lines {
                    // Arka çizgiler açık: Z-Buffer olmadan tel kafes + silüet çiz
                    if let Some(ref tris) = tris_copy {
                        if !tris.is_empty() {
                            let silhouette_edges =
                                mesh_loader::extract_rotated_silhouette_edges(tris, rot_x, rot_y, rot_z);
                            mesh_loader::draw_rotated_edges(
                                active_layer,
                                &mut engine.pencil,
                                &silhouette_edges,
                                scale,
                                fov_distance,
                                mesh_color_argb,
                                (stroke_size + 1).clamp(2, 6),
                            );
                        }
                    }
                    if let Some(edges) = edges_copy {
                        if !edges.is_empty() {
                            mesh_loader::draw_mesh_guide(
                                active_layer,
                                &mut engine.pencil,
                                &edges,
                                rot_x,
                                rot_y,
                                rot_z,
                                scale,
                                fov_distance,
                                mesh_color_argb,
                                stroke_size,
                            );
                        }
                    }
                } else {
                    // Arka çizgiler kapalı: Gerçek Z-Buffer derinlik elemesi + opsiyonel Gradyan ışık
                    let mut zbuf = vec![f32::NEG_INFINITY; buffer_len(width, height)];

                    if let Some(ref tris) = tris_copy {
                        if !tris.is_empty() {
                            rasterize_triangles_zbuffer(
                                active_layer,
                                &mut zbuf,
                                tris,
                                rot_x,
                                rot_y,
                                rot_z,
                                scale,
                                fov_distance,
                                show_light_surface,
                                light_density,
                                mesh_color_argb,
                            );

                            let silhouette_edges =
                                mesh_loader::extract_rotated_silhouette_edges(tris, rot_x, rot_y, rot_z);
                            draw_z_tested_edges(
                                active_layer,
                                &zbuf,
                                &silhouette_edges,
                                scale,
                                fov_distance,
                                mesh_color_argb,
                                (stroke_size + 1).clamp(2, 6),
                            );
                        }
                    }

                    if let Some(edges) = edges_copy {
                        if !edges.is_empty() {
                            let rotated_edges: Vec<(math3d::Vec3, math3d::Vec3)> = edges
                                .into_iter()
                                .map(|(p0, p1)| {
                                    (
                                        p0.rotate_xyz_row_order(rot_x, rot_y, rot_z),
                                        p1.rotate_xyz_row_order(rot_x, rot_y, rot_z),
                                    )
                                })
                                .collect();
                            draw_z_tested_edges(
                                active_layer,
                                &zbuf,
                                &rotated_edges,
                                scale,
                                fov_distance,
                                mesh_color_argb,
                                stroke_size,
                            );
                        }
                    }
                }
            }

            engine
                .layer_manager
                .render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}
