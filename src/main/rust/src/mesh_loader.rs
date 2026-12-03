use crate::layer::Layer;
use crate::math3d::{project_to_canvas, Vec3};
use crate::tool::Pencil;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Triangle {
    pub a: Vec3,
    pub b: Vec3,
    pub c: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct SilhouetteCandidate {
    pub p0: Vec3,
    pub p1: Vec3,
    pub n0: Vec3,
    pub n1: Option<Vec3>,
}

impl Triangle {
    pub fn normal(&self) -> Vec3 {
        let ux = self.b.x - self.a.x;
        let uy = self.b.y - self.a.y;
        let uz = self.b.z - self.a.z;

        let vx = self.c.x - self.a.x;
        let vy = self.c.y - self.a.y;
        let vz = self.c.z - self.a.z;

        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;

        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        if len <= 1e-8 {
            Vec3::new(0.0, 1.0, 0.0)
        } else {
            Vec3::new(nx / len, ny / len, nz / len)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub triangles: Vec<Triangle>,
}

impl MeshData {
    /// Modeli bounding box merkezine taşır ve en büyük ekseni `target_max_extent` olacak şekilde ölçekler.
    pub fn normalize_to_extent(&mut self, target_max_extent: f32) {
        if self.triangles.is_empty() || target_max_extent <= 0.0 {
            return;
        }

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut min_z = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut max_z = f32::NEG_INFINITY;

        for t in &self.triangles {
            for p in [t.a, t.b, t.c] {
                min_x = min_x.min(p.x);
                min_y = min_y.min(p.y);
                min_z = min_z.min(p.z);
                max_x = max_x.max(p.x);
                max_y = max_y.max(p.y);
                max_z = max_z.max(p.z);
            }
        }

        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;
        let cz = (min_z + max_z) * 0.5;

        let span_x = (max_x - min_x).max(0.0);
        let span_y = (max_y - min_y).max(0.0);
        let span_z = (max_z - min_z).max(0.0);
        let max_span = span_x.max(span_y).max(span_z);

        let scale = if max_span > 1e-8 {
            target_max_extent / max_span
        } else {
            1.0
        };

        for t in &mut self.triangles {
            for p in [&mut t.a, &mut t.b, &mut t.c] {
                p.x = (p.x - cx) * scale;
                p.y = (p.y - cy) * scale;
                p.z = (p.z - cz) * scale;
            }
        }
    }

    /// Keskin kenarları (veya açık sınır kenarlarını) çıkarır.
    /// `crease_angle_deg`: İki komşu üçgen normali arasındaki açı bu değerden büyükse kenar eklenir.
    pub fn extract_feature_edges(&self, crease_angle_deg: f32) -> Vec<(Vec3, Vec3)> {
        if self.triangles.is_empty() {
            return Vec::new();
        }

        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        struct QuantKey(i32, i32, i32);

        fn quantize(v: Vec3) -> QuantKey {
            QuantKey(
                (v.x * 10000.0).round() as i32,
                (v.y * 10000.0).round() as i32,
                (v.z * 10000.0).round() as i32,
            )
        }

        type EdgeKey = (QuantKey, QuantKey);
        fn make_edge_key(p0: Vec3, p1: Vec3) -> EdgeKey {
            let k0 = quantize(p0);
            let k1 = quantize(p1);
            if (k0.0, k0.1, k0.2) <= (k1.0, k1.1, k1.2) {
                (k0, k1)
            } else {
                (k1, k0)
            }
        }

        struct EdgeEntry {
            p0: Vec3,
            p1: Vec3,
            normals: Vec<Vec3>,
        }

        let mut map: HashMap<EdgeKey, EdgeEntry> = HashMap::with_capacity(self.triangles.len() * 2);

        for tri in &self.triangles {
            let n = tri.normal();
            let tri_edges = [(tri.a, tri.b), (tri.b, tri.c), (tri.c, tri.a)];
            for (ea, eb) in tri_edges {
                let key = make_edge_key(ea, eb);
                let entry = map.entry(key).or_insert_with(|| EdgeEntry {
                    p0: ea,
                    p1: eb,
                    normals: Vec::with_capacity(2),
                });
                entry.normals.push(n);
            }
        }

        let threshold_rad = crease_angle_deg.clamp(0.0, 180.0).to_radians();
        let cos_threshold = threshold_rad.cos();

        let mut result = Vec::new();
        for entry in map.values() {
            if entry.normals.len() == 1 {
                result.push((entry.p0, entry.p1));
            } else if entry.normals.len() >= 2 {
                let n0 = entry.normals[0];
                let n1 = entry.normals[1];
                let dot = (n0.x * n1.x + n0.y * n1.y + n0.z * n1.z).clamp(-1.0, 1.0);
                if dot < cos_threshold {
                    result.push((entry.p0, entry.p1));
                }
            }
        }

        result
    }

    /// Tek HashMap geçişiyle hem keskin kenarları hem de silüet adaylarını çıkarır.
    pub fn extract_edges_and_silhouette_candidates(
        &self,
        crease_angle_deg: f32,
    ) -> (Vec<(Vec3, Vec3)>, Vec<SilhouetteCandidate>) {
        if self.triangles.is_empty() {
            return (Vec::new(), Vec::new());
        }

        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        struct QuantKey(i32, i32, i32);

        fn quantize(v: Vec3) -> QuantKey {
            QuantKey(
                (v.x * 10000.0).round() as i32,
                (v.y * 10000.0).round() as i32,
                (v.z * 10000.0).round() as i32,
            )
        }

        type EdgeKey = (QuantKey, QuantKey);
        fn make_edge_key(p0: Vec3, p1: Vec3) -> EdgeKey {
            let k0 = quantize(p0);
            let k1 = quantize(p1);
            if (k0.0, k0.1, k0.2) <= (k1.0, k1.1, k1.2) {
                (k0, k1)
            } else {
                (k1, k0)
            }
        }

        struct EdgeEntry {
            p0: Vec3,
            p1: Vec3,
            normals: Vec<Vec3>,
        }

        let mut map: HashMap<EdgeKey, EdgeEntry> = HashMap::with_capacity(self.triangles.len() * 2);

        for tri in &self.triangles {
            let n = tri.normal();
            for (ea, eb) in [(tri.a, tri.b), (tri.b, tri.c), (tri.c, tri.a)] {
                let key = make_edge_key(ea, eb);
                let entry = map.entry(key).or_insert_with(|| EdgeEntry {
                    p0: ea,
                    p1: eb,
                    normals: Vec::with_capacity(2),
                });
                entry.normals.push(n);
            }
        }

        let threshold_rad = crease_angle_deg.clamp(0.0, 180.0).to_radians();
        let cos_threshold = threshold_rad.cos();

        let mut feature_edges = Vec::new();
        let mut candidates = Vec::new();

        for entry in map.values() {
            if entry.normals.len() == 1 {
                feature_edges.push((entry.p0, entry.p1));
                candidates.push(SilhouetteCandidate {
                    p0: entry.p0,
                    p1: entry.p1,
                    n0: entry.normals[0],
                    n1: None,
                });
            } else if entry.normals.len() >= 2 {
                let n0 = entry.normals[0];
                let n1 = entry.normals[1];
                let dot = (n0.x * n1.x + n0.y * n1.y + n0.z * n1.z).clamp(-1.0, 1.0);
                if dot < cos_threshold {
                    feature_edges.push((entry.p0, entry.p1));
                }
                // Tamamen düzlemdeş (coplanar) üçgenler asla silüet oluşturmaz
                if dot < 0.9999 {
                    candidates.push(SilhouetteCandidate {
                        p0: entry.p0,
                        p1: entry.p1,
                        n0,
                        n1: Some(n1),
                    });
                }
            }
        }

        (feature_edges, candidates)
    }
}

/// Ön-hesaplanmış silüet adaylarını HashMap kurmadan tarar ve döndürülmüş silüet kenarlarını `out` içine doldurur.
pub fn fill_rotated_silhouette_edges(
    candidates: &[SilhouetteCandidate],
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    out: &mut Vec<(Vec3, Vec3)>,
) {
    out.clear();
    if candidates.is_empty() {
        return;
    }

    let (sa, ca) = rot_x.sin_cos();
    let (sb, cb) = rot_y.sin_cos();
    let zx = sb;
    let zy = -sa * cb;
    let zz = ca * cb;

    for c in candidates {
        let is_silhouette = match c.n1 {
            None => true,
            Some(n1) => {
                let nz0 = c.n0.x * zx + c.n0.y * zy + c.n0.z * zz;
                let nz1 = n1.x * zx + n1.y * zy + n1.z * zz;
                (nz0 > 1e-6 && nz1 < -1e-6) || (nz0 < -1e-6 && nz1 > 1e-6)
            }
        };

        if is_silhouette {
            out.push((
                c.p0.rotate_xyz_row_order(rot_x, rot_y, rot_z),
                c.p1.rotate_xyz_row_order(rot_x, rot_y, rot_z),
            ));
        }
    }
}

pub fn load_mesh_from_file(file_path: &str) -> Result<MeshData, String> {
    let path = Path::new(file_path);
    let mut file = File::open(path).map_err(|e| format!("Dosya açılamadı: {}", e))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|e| format!("Dosya okunamadı: {}", e))?;

    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "stl" => parse_stl(&bytes),
        "glb" => parse_glb(&bytes),
        "obj" => parse_obj(&bytes),
        _ => {
            if bytes.starts_with(b"glTF") {
                parse_glb(&bytes)
            } else {
                parse_stl(&bytes)
            }
        }
    }
}

fn parse_stl(bytes: &[u8]) -> Result<MeshData, String> {
    if bytes.len() >= 84 {
        let tri_count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        let expected_len = 84usize.saturating_add(tri_count.saturating_mul(50));
        if expected_len == bytes.len() {
            let mut triangles = Vec::with_capacity(tri_count);
            let mut offset = 84usize;
            for _ in 0..tri_count {
                let read_v3 = |off: usize| -> Vec3 {
                    let x = f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
                    let y = f32::from_le_bytes([bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7]]);
                    let z = f32::from_le_bytes([bytes[off + 8], bytes[off + 9], bytes[off + 10], bytes[off + 11]]);
                    Vec3::new(x, y, z)
                };
                let a = read_v3(offset + 12);
                let b = read_v3(offset + 24);
                let c = read_v3(offset + 36);
                triangles.push(Triangle { a, b, c });
                offset += 50;
            }
            return Ok(MeshData { triangles });
        }
    }

    let text = String::from_utf8_lossy(bytes);
    let mut verts: Vec<Vec3> = Vec::new();
    let mut triangles = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("vertex ") {
            let parts: Vec<f32> = rest
                .split_whitespace()
                .filter_map(|tok| tok.parse::<f32>().ok())
                .collect();
            if parts.len() >= 3 {
                verts.push(Vec3::new(parts[0], parts[1], parts[2]));
                if verts.len() == 3 {
                    triangles.push(Triangle {
                        a: verts[0],
                        b: verts[1],
                        c: verts[2],
                    });
                    verts.clear();
                }
            }
        }
    }

    if triangles.is_empty() {
        return Err("STL dosyasında geçerli üçgen bulunamadı.".to_string());
    }
    Ok(MeshData { triangles })
}

fn parse_obj(bytes: &[u8]) -> Result<MeshData, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut positions: Vec<Vec3> = Vec::new();
    let mut triangles: Vec<Triangle> = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("v ") {
            let mut parts = rest.split_whitespace();
            if let (Some(xs), Some(ys), Some(zs)) = (parts.next(), parts.next(), parts.next()) {
                if let (Ok(x), Ok(y), Ok(z)) = (xs.parse::<f32>(), ys.parse::<f32>(), zs.parse::<f32>()) {
                    positions.push(Vec3::new(x, y, z));
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("f ") {
            let mut face_verts: Vec<Vec3> = Vec::new();
            for tok in rest.split_whitespace() {
                let idx_str = tok.split('/').next().unwrap_or("");
                if let Ok(raw_idx) = idx_str.parse::<isize>() {
                    let resolved = if raw_idx > 0 {
                        (raw_idx - 1) as usize
                    } else if raw_idx < 0 {
                        positions.len().saturating_add_signed(raw_idx)
                    } else {
                        continue;
                    };
                    if let Some(&v) = positions.get(resolved) {
                        face_verts.push(v);
                    }
                }
            }
            // Dörtgen veya çokgen yüzeyleri üçgenlere böl (fan triangulation)
            if face_verts.len() >= 3 {
                let v0 = face_verts[0];
                for i in 1..(face_verts.len() - 1) {
                    triangles.push(Triangle {
                        a: v0,
                        b: face_verts[i],
                        c: face_verts[i + 1],
                    });
                }
            }
        }
    }

    if triangles.is_empty() {
        return Err("OBJ dosyasında geçerli üçgen bulunamadı.".to_string());
    }
    Ok(MeshData { triangles })
}

fn parse_glb(bytes: &[u8]) -> Result<MeshData, String> {
    if bytes.len() < 20 {
        return Err("GLB dosyası çok kısa.".to_string());
    }
    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magic != 0x4654_6C67 {
        return Err("Geçersiz GLB magic değeri.".to_string());
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err(format!("Desteklenmeyen GLB sürümü: {}", version));
    }

    let mut pos = 12usize;
    let mut json_str: Option<String> = None;
    let mut bin_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_len = u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let chunk_type = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]);
        pos += 8;
        if pos + chunk_len > bytes.len() {
            break;
        }
        let chunk_data = &bytes[pos..pos + chunk_len];
        pos += chunk_len;

        match chunk_type {
            0x4E4F_534A => {
                let raw = std::str::from_utf8(chunk_data)
                    .map_err(|e| format!("GLB JSON UTF-8 hatası: {}", e))?;
                json_str = Some(raw.trim_end_matches('\0').trim().to_string());
            }
            0x004E_4942 => {
                bin_slice = Some(chunk_data);
            }
            _ => {}
        }
    }

    let json = json_str.ok_or_else(|| "GLB içinde JSON chunk bulunamadı.".to_string())?;
    let bin = bin_slice.ok_or_else(|| "GLB içinde BIN chunk bulunamadı.".to_string())?;

    extract_glb_triangles(&json, bin)
}

fn extract_glb_triangles(json: &str, bin: &[u8]) -> Result<MeshData, String> {
    struct BufferView {
        offset: usize,
        _length: usize,
        byte_stride: usize,
    }
    struct Accessor {
        buffer_view: usize,
        byte_offset: usize,
        component_type: u32,
        count: usize,
    }

    let mut buffer_views: Vec<BufferView> = Vec::new();
    if let Some(bv_pos) = json.find("\"bufferViews\"") {
        if let Some(arr_start) = json[bv_pos..].find('[') {
            let arr_slice = &json[bv_pos + arr_start..];
            if let Some(arr_end) = find_matching_bracket(arr_slice, '[', ']') {
                for obj in split_top_level_objects(&arr_slice[1..arr_end]) {
                    let off = find_usize_field(&obj, "byteOffset").unwrap_or(0);
                    let len = find_usize_field(&obj, "byteLength").unwrap_or(0);
                    let stride = find_usize_field(&obj, "byteStride").unwrap_or(0);
                    buffer_views.push(BufferView {
                        offset: off,
                        _length: len,
                        byte_stride: stride,
                    });
                }
            }
        }
    }

    let mut accessors: Vec<Accessor> = Vec::new();
    if let Some(acc_pos) = json.find("\"accessors\"") {
        if let Some(arr_start) = json[acc_pos..].find('[') {
            let arr_slice = &json[acc_pos + arr_start..];
            if let Some(arr_end) = find_matching_bracket(arr_slice, '[', ']') {
                for obj in split_top_level_objects(&arr_slice[1..arr_end]) {
                    let bv = find_usize_field(&obj, "bufferView").unwrap_or(usize::MAX);
                    let off = find_usize_field(&obj, "byteOffset").unwrap_or(0);
                    let comp = find_usize_field(&obj, "componentType").unwrap_or(0) as u32;
                    let cnt = find_usize_field(&obj, "count").unwrap_or(0);
                    accessors.push(Accessor {
                        buffer_view: bv,
                        byte_offset: off,
                        component_type: comp,
                        count: cnt,
                    });
                }
            }
        }
    }

    // Tüm meshes -> primitives bloklarını sıradan bağımsız oku
    let mut primitives: Vec<(usize, Option<usize>)> = Vec::new();
    if let Some(meshes_pos) = json.find("\"meshes\"") {
        if let Some(m_start) = json[meshes_pos..].find('[') {
            let m_slice = &json[meshes_pos + m_start..];
            if let Some(m_end) = find_matching_bracket(m_slice, '[', ']') {
                for mesh_obj in split_top_level_objects(&m_slice[1..m_end]) {
                    if let Some(p_pos) = mesh_obj.find("\"primitives\"") {
                        if let Some(p_start) = mesh_obj[p_pos..].find('[') {
                            let p_slice = &mesh_obj[p_pos + p_start..];
                            if let Some(p_end) = find_matching_bracket(p_slice, '[', ']') {
                                for prim_obj in split_top_level_objects(&p_slice[1..p_end]) {
                                    if let Some(pos_acc) = find_usize_field(&prim_obj, "POSITION") {
                                        let idx_acc = find_usize_field(&prim_obj, "indices");
                                        primitives.push((pos_acc, idx_acc));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut triangles = Vec::new();

    for (pos_acc_idx, idx_acc_opt) in primitives {
        let Some(pos_acc) = accessors.get(pos_acc_idx) else { continue; };
        let Some(pos_bv) = buffer_views.get(pos_acc.buffer_view) else { continue; };

        let start = pos_bv.offset.saturating_add(pos_acc.byte_offset);
        let vert_stride = if pos_bv.byte_stride >= 12 {
            pos_bv.byte_stride
        } else {
            12
        };

        if pos_acc.count == 0
            || start
                .saturating_add((pos_acc.count - 1).saturating_mul(vert_stride))
                .saturating_add(12)
                > bin.len()
        {
            continue;
        }

        let mut positions = Vec::with_capacity(pos_acc.count);
        for i in 0..pos_acc.count {
            let p = start + i * vert_stride;
            let x = f32::from_le_bytes([bin[p], bin[p + 1], bin[p + 2], bin[p + 3]]);
            let y = f32::from_le_bytes([bin[p + 4], bin[p + 5], bin[p + 6], bin[p + 7]]);
            let z = f32::from_le_bytes([bin[p + 8], bin[p + 9], bin[p + 10], bin[p + 11]]);
            positions.push(Vec3::new(x, y, z));
        }

        if let Some(idx_acc_idx) = idx_acc_opt {
            if let Some(idx_acc) = accessors.get(idx_acc_idx) {
                if let Some(idx_bv) = buffer_views.get(idx_acc.buffer_view) {
                    let i_start = idx_bv.offset.saturating_add(idx_acc.byte_offset);
                    let comp_size = match idx_acc.component_type {
                        5121 => 1usize, // UNSIGNED_BYTE
                        5123 => 2usize, // UNSIGNED_SHORT
                        5125 => 4usize, // UNSIGNED_INT
                        _ => 0usize,
                    };
                    let idx_stride = if idx_bv.byte_stride >= comp_size {
                        idx_bv.byte_stride
                    } else {
                        comp_size
                    };

                    if comp_size > 0
                        && idx_acc.count > 0
                        && i_start
                            .saturating_add((idx_acc.count - 1).saturating_mul(idx_stride))
                            .saturating_add(comp_size)
                            <= bin.len()
                    {
                        let mut indices = Vec::with_capacity(idx_acc.count);
                        for i in 0..idx_acc.count {
                            let off = i_start + i * idx_stride;
                            let val = match idx_acc.component_type {
                                5121 => bin[off] as usize,
                                5123 => u16::from_le_bytes([bin[off], bin[off + 1]]) as usize,
                                5125 => u32::from_le_bytes([
                                    bin[off],
                                    bin[off + 1],
                                    bin[off + 2],
                                    bin[off + 3],
                                ]) as usize,
                                _ => 0,
                            };
                            indices.push(val);
                        }
                        for tri_chunk in indices.chunks_exact(3) {
                            if let (Some(&a), Some(&b), Some(&c)) = (
                                positions.get(tri_chunk[0]),
                                positions.get(tri_chunk[1]),
                                positions.get(tri_chunk[2]),
                            ) {
                                triangles.push(Triangle { a, b, c });
                            }
                        }
                        continue;
                    }
                }
            }
        }

        for tri_chunk in positions.chunks_exact(3) {
            triangles.push(Triangle {
                a: tri_chunk[0],
                b: tri_chunk[1],
                c: tri_chunk[2],
            });
        }
    }

    if triangles.is_empty() {
        return Err("GLB dosyasında üçgen geometrisi bulunamadı.".to_string());
    }
    Ok(MeshData { triangles })
}

fn find_matching_bracket(s: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escape = false;
    for (idx, ch) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && in_str {
            escape = true;
            continue;
        }
        if ch == '"' {
            in_str = !in_str;
            continue;
        }
        if in_str {
            continue;
        }
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn split_top_level_objects(s: &str) -> Vec<String> {
    let mut objs = Vec::new();
    let mut depth = 0usize;
    let mut start: Option<usize> = None;
    let mut in_str = false;
    let mut escape = false;

    for (idx, ch) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && in_str {
            escape = true;
            continue;
        }
        if ch == '"' {
            in_str = !in_str;
            continue;
        }
        if in_str {
            continue;
        }
        if ch == '{' {
            if depth == 0 {
                start = Some(idx);
            }
            depth += 1;
        } else if ch == '}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                if let Some(st) = start.take() {
                    objs.push(s[st..=idx].to_string());
                }
            }
        }
    }
    objs
}

fn find_usize_field(obj: &str, key: &str) -> Option<usize> {
    let pat = format!("\"{}\"", key);
    let pos = obj.find(&pat)?;
    let after = &obj[pos + pat.len()..];
    let colon = after.find(':')?;
    parse_leading_usize(&after[colon + 1..])
}

fn parse_leading_usize(s: &str) -> Option<usize> {
    let digits: String = s
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<usize>().ok()
    }
}

/// Yüklenen mesh'in keskin kenarlarını döndürüp izdüşürerek katmana çizer.
pub fn draw_mesh_guide(
    layer: &mut Layer,
    pencil: &mut Pencil,
    edges: &[(Vec3, Vec3)],
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    pan_x: f32,
    pan_y: f32,
    color_argb: u32,
    stroke_size: i32,
) {
    let w = layer.width();
    let h = layer.height();
    if w <= 0 || h <= 0 || edges.is_empty() {
        return;
    }

    let prev_size = pencil.get_size();
    pencil.set_color(color_argb);
    pencil.set_size(stroke_size.clamp(1, 20));
    pencil.set_pressure(1.0);

    for &(p0, p1) in edges {
        let r0 = p0.rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let r1 = p1.rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let (x0, y0) = project_to_canvas(r0, w, h, scale, fov_distance);
        let (x1, y1) = project_to_canvas(r1, w, h, scale, fov_distance);
        pencil.apply_line(layer, x0 + pan_x, y0 + pan_y, x1 + pan_x, y1 + pan_y, 1.0, 1.0);
    }

    pencil.set_size(prev_size);
}

/// Döndürülmüş uzayda hazır olan dış silüet kenarlarını doğrudan izdüşürüp çizer.
pub fn draw_rotated_edges(
    layer: &mut Layer,
    pencil: &mut Pencil,
    rotated_edges: &[(Vec3, Vec3)],
    scale: f32,
    fov_distance: f32,
    pan_x: f32,
    pan_y: f32,
    color_argb: u32,
    stroke_size: i32,
) {
    let w = layer.width();
    let h = layer.height();
    if w <= 0 || h <= 0 || rotated_edges.is_empty() {
        return;
    }

    let prev_size = pencil.get_size();
    pencil.set_color(color_argb);
    pencil.set_size(stroke_size.clamp(1, 20));
    pencil.set_pressure(1.0);

    for &(r0, r1) in rotated_edges {
        let (x0, y0) = project_to_canvas(r0, w, h, scale, fov_distance);
        let (x1, y1) = project_to_canvas(r1, w, h, scale, fov_distance);
        pencil.apply_line(layer, x0 + pan_x, y0 + pan_y, x1 + pan_x, y1 + pan_y, 1.0, 1.0);
    }

    pencil.set_size(prev_size);
}

/// Zemin düzleminde (y = 0) verilen sıklık ve yarı-genişlikte perspektif ızgarası çizer.
pub fn draw_ground_grid(
    layer: &mut Layer,
    pencil: &mut Pencil,
    half_extent: f32,
    spacing: f32,
    rot_x: f32,
    rot_y: f32,
    rot_z: f32,
    scale: f32,
    fov_distance: f32,
    pan_x: f32,
    pan_y: f32,
    color_argb: u32,
    stroke_size: i32,
) {
    let w = layer.width();
    let h = layer.height();
    if w <= 0 || h <= 0 || spacing <= 0.01 || half_extent <= 0.0 {
        return;
    }

    let prev_size = pencil.get_size();
    pencil.set_color(color_argb);
    pencil.set_size(stroke_size.clamp(1, 8));
    pencil.set_pressure(1.0);

    let steps = (half_extent / spacing).floor() as i32;
    for i in -steps..=steps {
        let coord = (i as f32) * spacing;

        let ax0 = Vec3::new(-half_extent, 0.0, coord).rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let ax1 = Vec3::new(half_extent, 0.0, coord).rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let (x0, y0) = project_to_canvas(ax0, w, h, scale, fov_distance);
        let (x1, y1) = project_to_canvas(ax1, w, h, scale, fov_distance);
        pencil.apply_line(layer, x0 + pan_x, y0 + pan_y, x1 + pan_x, y1 + pan_y, 1.0, 1.0);

        let az0 = Vec3::new(coord, 0.0, -half_extent).rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let az1 = Vec3::new(coord, 0.0, half_extent).rotate_xyz_row_order(rot_x, rot_y, rot_z);
        let (z0x, z0y) = project_to_canvas(az0, w, h, scale, fov_distance);
        let (z1x, z1y) = project_to_canvas(az1, w, h, scale, fov_distance);
        pencil.apply_line(layer, z0x + pan_x, z0y + pan_y, z1x + pan_x, z1y + pan_y, 1.0, 1.0);
    }

    pencil.set_size(prev_size);
}
