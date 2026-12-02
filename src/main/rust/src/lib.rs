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
            let Some(active_layer) = engine.layer_manager.get_active_layer_mut() else {
                return false;
            };
            if !active_layer.is_visible() {
                return false;
            }

            // Tüm layer_manager'ı sıfırlamadan doğrudan aktif katmanı arka plan rengine boya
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

            engine
                .layer_manager
                .render(pixel_buffer, buffer_len(width, height));
            true
        }
    })
}
