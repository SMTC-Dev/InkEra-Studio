use crate::layer::Layer;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

const MAX_UNDO_STEPS: usize = 20;
const FILE_MAGIC: &[u8; 8] = b"INKPAGE1";
const FILE_VERSION: u32 = 1;

#[derive(Clone)]
struct HistorySnapshot {
    active_layer_index: i32,
    layers_copy: Vec<Layer>,
}

impl Clone for Layer {
    fn clone(&self) -> Self {
        Self::from_parts(
            self.width(),
            self.height(),
            self.get_name().to_string(),
            self.is_visible(),
            self.get_opacity(),
            self.pixels().to_vec(),
        )
    }
}

pub struct LayerManager {
    width: i32,
    height: i32,
    layers: Vec<Layer>,
    active_layer_index: i32,
    undo_stack: VecDeque<HistorySnapshot>,
    redo_stack: VecDeque<HistorySnapshot>,
}

impl LayerManager {
    pub fn new(width: i32, height: i32) -> Self {
        let mut mgr = Self {
            width,
            height,
            layers: Vec::new(),
            active_layer_index: -1,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
        };
        mgr.add_layer("Katman 1".to_string());
        mgr
    }

    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    fn capture_current_state(&self) -> HistorySnapshot {
        HistorySnapshot {
            active_layer_index: self.active_layer_index,
            layers_copy: self.layers.clone(),
        }
    }

    fn restore_from_snapshot(&mut self, snap: HistorySnapshot) {
        self.layers = snap.layers_copy;
        self.active_layer_index = snap.active_layer_index;
        if self.active_layer_index < 0 || self.active_layer_index >= (self.layers.len() as i32) {
            self.active_layer_index = (self.layers.len() as i32) - 1;
        }
    }

    pub fn push_undo_state(&mut self) {
        if self.layers.is_empty() {
            return;
        }
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(self.capture_current_state());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop_back() else {
            return false;
        };
        if self.redo_stack.len() >= MAX_UNDO_STEPS {
            self.redo_stack.pop_front();
        }
        self.redo_stack.push_back(self.capture_current_state());
        self.restore_from_snapshot(prev);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop_back() else {
            return false;
        };
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(self.capture_current_state());
        self.restore_from_snapshot(next);
        true
    }

    pub fn add_layer(&mut self, name: String) -> bool {
        let insert_idx =
            if self.active_layer_index >= 0 && (self.active_layer_index as usize) < self.layers.len() {
                (self.active_layer_index as usize) + 1
            } else {
                self.layers.len()
            };
        self.layers.insert(insert_idx, Layer::new(self.width, self.height, name));
        self.active_layer_index = insert_idx as i32;
        true
    }

    pub fn can_remove_layer(&self, index: i32) -> bool {
        index >= 0 && (index as usize) < self.layers.len() && self.layers.len() > 1
    }

    pub fn remove_layer(&mut self, index: i32) -> bool {
        if !self.can_remove_layer(index) {
            return false;
        }
        let idx = index as usize;
        self.layers.remove(idx);
        if self.active_layer_index > index {
            self.active_layer_index -= 1;
        }
        if self.active_layer_index >= (self.layers.len() as i32) {
            self.active_layer_index = (self.layers.len() as i32) - 1;
        }
        true
    }

    pub fn set_layer_visibility(&mut self, index: i32, visible: bool) -> bool {
        if index < 0 || (index as usize) >= self.layers.len() {
            return false;
        }
        self.layers[index as usize].set_visible(visible);
        true
    }

    pub fn set_layer_name(&mut self, index: i32, new_name: &str) -> bool {
        if index < 0 || (index as usize) >= self.layers.len() || new_name.is_empty() {
            return false;
        }
        if self.layers[index as usize].get_name() == new_name {
            return false;
        }
        self.layers[index as usize].set_name(new_name.to_string());
        true
    }

    pub fn set_layer_opacity(&mut self, index: i32, opacity: f32) -> bool {
        if index < 0 || (index as usize) >= self.layers.len() {
            return false;
        }
        self.layers[index as usize].set_opacity(opacity);
        true
    }

    pub fn can_move_layer(&self, from_index: i32, to_index: i32) -> bool {
        let len = self.layers.len() as i32;
        from_index != to_index && from_index >= 0 && from_index < len && to_index >= 0 && to_index < len
    }

    pub fn move_layer(&mut self, from_index: i32, to_index: i32) -> bool {
        if !self.can_move_layer(from_index, to_index) {
            return false;
        }
        let item = self.layers.remove(from_index as usize);
        self.layers.insert(to_index as usize, item);
        self.active_layer_index = to_index;
        true
    }

    pub fn set_active_layer(&mut self, index: i32) -> bool {
        if index < 0 || (index as usize) >= self.layers.len() {
            return false;
        }
        self.active_layer_index = index;
        true
    }

    pub fn get_active_layer_mut(&mut self) -> Option<&mut Layer> {
        if self.active_layer_index >= 0 && (self.active_layer_index as usize) < self.layers.len() {
            self.layers.get_mut(self.active_layer_index as usize)
        } else {
            None
        }
    }

    pub fn get_layer(&self, index: i32) -> Option<&Layer> {
        if index >= 0 && (index as usize) < self.layers.len() {
            self.layers.get(index as usize)
        } else {
            None
        }
    }

    pub fn get_layer_count(&self) -> i32 {
        self.layers.len() as i32
    }

    pub fn get_active_layer_index(&self) -> i32 {
        self.active_layer_index
    }

    pub fn get_layer_visibility(&self, index: i32) -> bool {
        self.get_layer(index).map_or(false, |l| l.is_visible())
    }

    pub fn get_layer_opacity(&self, index: i32) -> f32 {
        self.get_layer(index).map_or(0.0, |l| l.get_opacity())
    }

    pub fn copy_layer_name(&self, index: i32, output_ptr: *mut u8, buffer_size: i32) -> i32 {
        if output_ptr.is_null() || buffer_size <= 0 {
            return 0;
        }
        let Some(layer) = self.get_layer(index) else {
            return 0;
        };
        let bytes = layer.get_name().as_bytes();
        let max_copy = (buffer_size as usize).saturating_sub(1);
        let copy_len = bytes.len().min(max_copy);

        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), output_ptr, copy_len);
            *output_ptr.add(copy_len) = 0;
        }
        copy_len as i32
    }

    pub fn render(&self, final_buffer: *mut u32, buf_len: usize) {
        self.render_region(final_buffer, buf_len, 0, 0, self.width - 1, self.height - 1);
    }

    pub fn render_region(
        &self,
        final_buffer: *mut u32,
        buf_len: usize,
        mut min_x: i32,
        mut min_y: i32,
        mut max_x: i32,
        mut max_y: i32,
    ) {
        if final_buffer.is_null() || self.width <= 0 || self.height <= 0 {
            return;
        }
        let w = self.width as usize;
        let h = self.height as usize;
        let total = w.saturating_mul(h);
        if buf_len < total {
            return;
        }

        min_x = min_x.max(0);
        min_y = min_y.max(0);
        max_x = max_x.min(self.width - 1);
        max_y = max_y.min(self.height - 1);

        if min_x > max_x || min_y > max_y {
            return;
        }

        let buf_slice = unsafe { std::slice::from_raw_parts_mut(final_buffer, buf_len) };

        for y in (min_y as usize)..=(max_y as usize) {
            let row_offset = y * w;
            for x in (min_x as usize)..=(max_x as usize) {
                buf_slice[row_offset + x] = 0xFFFF_FFFF;
            }
        }

        for layer in &self.layers {
            if !layer.is_visible() {
                continue;
            }
            let layer_opacity = layer.get_opacity().clamp(0.0, 1.0);
            if layer_opacity <= 0.001 {
                continue;
            }
            let opacity_scale = ((layer_opacity * 255.0) + 0.5) as u32;

            for y in (min_y as usize)..=(max_y as usize) {
                let row_offset = y * w;
                for x in (min_x as usize)..=(max_x as usize) {
                    let src = layer.get_pixel(x as i32, y as i32);
                    let src_a = (src >> 24) & 0xFF;
                    if src_a == 0 {
                        continue;
                    }
                    let effective_a = (src_a * opacity_scale) / 255;
                    if effective_a == 0 {
                        continue;
                    }

                    let idx = row_offset + x;
                    if effective_a >= 255 {
                        buf_slice[idx] = 0xFF00_0000 | (src & 0x00FF_FFFF);
                    } else {
                        let dst = buf_slice[idx];
                        let src_r = (src >> 16) & 0xFF;
                        let src_g = (src >> 8) & 0xFF;
                        let src_b = src & 0xFF;

                        let dst_r = (dst >> 16) & 0xFF;
                        let dst_g = (dst >> 8) & 0xFF;
                        let dst_b = dst & 0xFF;

                        let inv_a = 255 - effective_a;
                        let out_r = (src_r * effective_a + dst_r * inv_a) / 255;
                        let out_g = (src_g * effective_a + dst_g * inv_a) / 255;
                        let out_b = (src_b * effective_a + dst_b * inv_a) / 255;

                        buf_slice[idx] = 0xFF00_0000 | (out_r << 16) | (out_g << 8) | out_b;
                    }
                }
            }
        }
    }

    pub fn save_to_file(&self, file_path: &str) -> bool {
        let Ok(mut out) = File::create(Path::new(file_path)) else {
            return false;
        };

        if out.write_all(FILE_MAGIC).is_err() {
            return false;
        }

        let Ok(layer_count_u32) = u32::try_from(self.layers.len()) else {
            return false;
        };

        if write_u32_le(&mut out, FILE_VERSION).is_err()
            || write_u32_le(&mut out, self.width as u32).is_err()
            || write_u32_le(&mut out, self.height as u32).is_err()
            || write_u32_le(&mut out, self.active_layer_index as u32).is_err()
            || write_u32_le(&mut out, layer_count_u32).is_err()
        {
            return false;
        }

        for layer in &self.layers {
            let name_bytes = layer.get_name().as_bytes();
            let Ok(name_len_u32) = u32::try_from(name_bytes.len()) else {
                return false;
            };

            let raw_bytes: Vec<u8> = layer
                .pixels()
                .iter()
                .flat_map(|p| p.to_ne_bytes())
                .collect();

            let Ok(raw_size_u32) = u32::try_from(raw_bytes.len()) else {
                return false;
            };

            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
            if encoder.write_all(&raw_bytes).is_err() {
                return false;
            }
            let Ok(compressed) = encoder.finish() else {
                return false;
            };
            let Ok(compressed_size_u32) = u32::try_from(compressed.len()) else {
                return false;
            };

            let vis_u8: u8 = if layer.is_visible() { 1 } else { 0 };

            if write_u32_le(&mut out, name_len_u32).is_err()
                || out.write_all(&[vis_u8]).is_err()
                || write_float_le(&mut out, layer.get_opacity()).is_err()
                || write_u32_le(&mut out, raw_size_u32).is_err()
                || write_u32_le(&mut out, compressed_size_u32).is_err()
            {
                return false;
            }

            if !name_bytes.is_empty() && out.write_all(name_bytes).is_err() {
                return false;
            }
            if !compressed.is_empty() && out.write_all(&compressed).is_err() {
                return false;
            }
        }

        out.flush().is_ok()
    }

    pub fn load_from_file(&mut self, file_path: &str) -> bool {
        let Ok(mut file) = File::open(Path::new(file_path)) else {
            return false;
        };

        let mut magic = [0u8; 8];
        if file.read_exact(&mut magic).is_err() || &magic != FILE_MAGIC {
            return false;
        }

        let Ok(version) = read_u32_le(&mut file) else { return false; };
        let Ok(file_width) = read_u32_le(&mut file) else { return false; };
        let Ok(file_height) = read_u32_le(&mut file) else { return false; };
        let Ok(file_active_raw) = read_u32_le(&mut file) else { return false; };
        let Ok(file_layer_count) = read_u32_le(&mut file) else { return false; };

        let mut file_active_layer = file_active_raw as i32;

        if version != FILE_VERSION || file_width == 0 || file_height == 0 || file_layer_count == 0 {
            return false;
        }

        let total_pixels = (file_width as u64) * (file_height as u64);
        let total_bytes = total_pixels * (std::mem::size_of::<u32>() as u64);
        if total_bytes > (u32::MAX as u64) {
            return false;
        }

        if file_active_layer < 0 || file_active_layer >= (file_layer_count as i32) {
            file_active_layer = (file_layer_count as i32) - 1;
        }

        let mut loaded_layers = Vec::with_capacity(file_layer_count as usize);

        for _ in 0..file_layer_count {
            let Ok(name_len) = read_u32_le(&mut file) else { return false; };
            let mut vis_buf = [0u8; 1];
            if file.read_exact(&mut vis_buf).is_err() {
                return false;
            }
            let Ok(opacity) = read_float_le(&mut file) else { return false; };
            let Ok(raw_size) = read_u32_le(&mut file) else { return false; };
            let Ok(compressed_size) = read_u32_le(&mut file) else { return false; };

            if name_len > 1024 * 1024 {
                return false;
            }

            let mut name_buf = vec![0u8; name_len as usize];
            if name_len > 0 && file.read_exact(&mut name_buf).is_err() {
                return false;
            }
            let name = String::from_utf8_lossy(&name_buf).into_owned();

            let mut compressed = vec![0u8; compressed_size as usize];
            if compressed_size > 0 && file.read_exact(&mut compressed).is_err() {
                return false;
            }

            if (raw_size as u64) != total_bytes {
                return false;
            }

            let mut decoder = ZlibDecoder::new(&compressed[..]);
            let mut raw_bytes = Vec::with_capacity(raw_size as usize);
            if decoder.read_to_end(&mut raw_bytes).is_err() || raw_bytes.len() != (raw_size as usize) {
                return false;
            }

            let mut pixels = Vec::with_capacity(total_pixels as usize);
            for chunk in raw_bytes.chunks_exact(4) {
                pixels.push(u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }

            loaded_layers.push(Layer::from_parts(
                file_width as i32,
                file_height as i32,
                name,
                vis_buf[0] != 0,
                opacity,
                pixels,
            ));
        }

        self.clear_history();
        self.width = file_width as i32;
        self.height = file_height as i32;
        self.layers = loaded_layers;
        self.active_layer_index = file_active_layer;
        true
    }

    pub fn read_file_dimensions(file_path: &str) -> Option<(i32, i32)> {
        let Ok(mut file) = File::open(Path::new(file_path)) else {
            return None;
        };

        let mut magic = [0u8; 8];
        if file.read_exact(&mut magic).is_err() || &magic != FILE_MAGIC {
            return None;
        }

        let version = read_u32_le(&mut file).ok()?;
        let w = read_u32_le(&mut file).ok()?;
        let h = read_u32_le(&mut file).ok()?;

        if version != FILE_VERSION || w == 0 || h == 0 {
            return None;
        }
        if w > (i32::MAX as u32) || h > (i32::MAX as u32) {
            return None;
        }
        Some((w as i32, h as i32))
    }
}

fn write_u32_le<W: Write>(out: &mut W, val: u32) -> std::io::Result<()> {
    out.write_all(&val.to_le_bytes())
}

fn write_float_le<W: Write>(out: &mut W, val: f32) -> std::io::Result<()> {
    out.write_all(&val.to_bits().to_le_bytes())
}

fn read_u32_le<R: Read>(r: &mut R) -> std::io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_float_le<R: Read>(r: &mut R) -> std::io::Result<f32> {
    let bits = read_u32_le(r)?;
    Ok(f32::from_bits(bits))
}
