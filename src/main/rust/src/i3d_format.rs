use crate::math3d::Vec3;
use crate::mesh_loader::{SilhouetteCandidate, Triangle};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

const MAGIC: &[u8; 4] = b"I3D2";
const VERSION: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct I3dSceneMeta {
    pub rot_x: f32,
    pub rot_y: f32,
    pub rot_z: f32,
    pub scale: f32,
    pub fov_distance: f32,
    pub crease_angle: f32,
    pub grid_spacing: f32,
    pub grid_half_extent: f32,
    pub light_density: f32,
    pub flags: u32, // bit0: show_grid, bit1: show_back_lines, bit2: show_light_surface
    pub aspect_mode: u32, // 0: Serbest, 1: A4 Dikey, 2: A4 Yatay, 3: 16:9
}

impl Default for I3dSceneMeta {
    fn default() -> Self {
        Self {
            rot_x: 0.35,
            rot_y: 0.65,
            rot_z: 0.0,
            scale: 220.0,
            fov_distance: 5.0,
            crease_angle: 35.0,
            grid_spacing: 0.5,
            grid_half_extent: 3.0,
            light_density: 0.5,
            flags: 0b011, // show_grid=1, show_back_lines=1, show_light_surface=0
            aspect_mode: 0,
        }
    }
}

pub struct I3dLoadedScene {
    pub meta: I3dSceneMeta,
    pub triangles: Vec<Triangle>,
    pub edges: Vec<(Vec3, Vec3)>,
    pub silhouette_candidates: Vec<SilhouetteCandidate>,
}

#[inline]
fn write_f32<W: Write>(w: &mut W, v: f32) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

#[inline]
fn write_u32<W: Write>(w: &mut W, v: u32) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

#[inline]
fn write_vec3<W: Write>(w: &mut W, v: Vec3) -> std::io::Result<()> {
    write_f32(w, v.x)?;
    write_f32(w, v.y)?;
    write_f32(w, v.z)
}

#[inline]
fn read_f32<R: Read>(r: &mut R) -> std::io::Result<f32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_le_bytes(b))
}

#[inline]
fn read_u32<R: Read>(r: &mut R) -> std::io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

#[inline]
fn read_u8<R: Read>(r: &mut R) -> std::io::Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

#[inline]
fn read_vec3<R: Read>(r: &mut R) -> std::io::Result<Vec3> {
    Ok(Vec3::new(read_f32(r)?, read_f32(r)?, read_f32(r)?))
}

pub fn save_i3d_file(
    file_path: &str,
    meta: &I3dSceneMeta,
    triangles: &[Triangle],
    edges: &[(Vec3, Vec3)],
    silhouette_candidates: &[SilhouetteCandidate],
) -> Result<(), String> {
    let path = Path::new(file_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
    }

    let file = File::create(path).map_err(|e| format!("Dosya oluşturulamadı: {}", e))?;
    let mut out = BufWriter::new(file);

    // 1. Sıkıştırılmamış sabit başlık (hızlı önizleme/meta okuma için)
    out.write_all(MAGIC).map_err(|e| e.to_string())?;
    write_u32(&mut out, VERSION).map_err(|e| e.to_string())?;

    write_f32(&mut out, meta.rot_x).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.rot_y).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.rot_z).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.scale).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.fov_distance).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.crease_angle).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.grid_spacing).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.grid_half_extent).map_err(|e| e.to_string())?;
    write_f32(&mut out, meta.light_density).map_err(|e| e.to_string())?;
    write_u32(&mut out, meta.flags).map_err(|e| e.to_string())?;
    write_u32(&mut out, meta.aspect_mode).map_err(|e| e.to_string())?;

    // 2. Zlib ile sıkıştırılmış ön-işlenmiş geometri bloğu
    let mut encoder = ZlibEncoder::new(out, Compression::fast());

    write_u32(&mut encoder, triangles.len() as u32).map_err(|e| e.to_string())?;
    for t in triangles {
        write_vec3(&mut encoder, t.a).map_err(|e| e.to_string())?;
        write_vec3(&mut encoder, t.b).map_err(|e| e.to_string())?;
        write_vec3(&mut encoder, t.c).map_err(|e| e.to_string())?;
    }

    write_u32(&mut encoder, edges.len() as u32).map_err(|e| e.to_string())?;
    for &(p0, p1) in edges {
        write_vec3(&mut encoder, p0).map_err(|e| e.to_string())?;
        write_vec3(&mut encoder, p1).map_err(|e| e.to_string())?;
    }

    write_u32(&mut encoder, silhouette_candidates.len() as u32).map_err(|e| e.to_string())?;
    for c in silhouette_candidates {
        write_vec3(&mut encoder, c.p0).map_err(|e| e.to_string())?;
        write_vec3(&mut encoder, c.p1).map_err(|e| e.to_string())?;
        write_vec3(&mut encoder, c.n0).map_err(|e| e.to_string())?;
        match c.n1 {
            Some(n1) => {
                encoder.write_all(&[1u8]).map_err(|e| e.to_string())?;
                write_vec3(&mut encoder, n1).map_err(|e| e.to_string())?;
            }
            None => {
                encoder.write_all(&[0u8]).map_err(|e| e.to_string())?;
            }
        }
    }

    let mut inner = encoder.finish().map_err(|e| e.to_string())?;
    inner.flush().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_i3d_file(file_path: &str) -> Result<I3dLoadedScene, String> {
    let file = File::open(file_path).map_err(|e| format!("Dosya açılamadı: {}", e))?;
    let mut reader = BufReader::new(file);

    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != MAGIC {
        return Err("Geçersiz .i3d formatı (I3D2 bekleniyordu).".to_string());
    }

    let version = read_u32(&mut reader).map_err(|e| e.to_string())?;
    if version != VERSION {
        return Err(format!("Desteklenmeyen .i3d sürümü: {}", version));
    }

    let meta = I3dSceneMeta {
        rot_x: read_f32(&mut reader).map_err(|e| e.to_string())?,
        rot_y: read_f32(&mut reader).map_err(|e| e.to_string())?,
        rot_z: read_f32(&mut reader).map_err(|e| e.to_string())?,
        scale: read_f32(&mut reader).map_err(|e| e.to_string())?,
        fov_distance: read_f32(&mut reader).map_err(|e| e.to_string())?,
        crease_angle: read_f32(&mut reader).map_err(|e| e.to_string())?,
        grid_spacing: read_f32(&mut reader).map_err(|e| e.to_string())?,
        grid_half_extent: read_f32(&mut reader).map_err(|e| e.to_string())?,
        light_density: read_f32(&mut reader).map_err(|e| e.to_string())?,
        flags: read_u32(&mut reader).map_err(|e| e.to_string())?,
        aspect_mode: read_u32(&mut reader).map_err(|e| e.to_string())?,
    };

    let mut decoder = ZlibDecoder::new(reader);

    let tri_count = read_u32(&mut decoder).map_err(|e| e.to_string())? as usize;
    let mut triangles = Vec::with_capacity(tri_count);
    for _ in 0..tri_count {
        triangles.push(Triangle {
            a: read_vec3(&mut decoder).map_err(|e| e.to_string())?,
            b: read_vec3(&mut decoder).map_err(|e| e.to_string())?,
            c: read_vec3(&mut decoder).map_err(|e| e.to_string())?,
        });
    }

    let edge_count = read_u32(&mut decoder).map_err(|e| e.to_string())? as usize;
    let mut edges = Vec::with_capacity(edge_count);
    for _ in 0..edge_count {
        edges.push((
            read_vec3(&mut decoder).map_err(|e| e.to_string())?,
            read_vec3(&mut decoder).map_err(|e| e.to_string())?,
        ));
    }

    let sil_count = read_u32(&mut decoder).map_err(|e| e.to_string())? as usize;
    let mut silhouette_candidates = Vec::with_capacity(sil_count);
    for _ in 0..sil_count {
        let p0 = read_vec3(&mut decoder).map_err(|e| e.to_string())?;
        let p1 = read_vec3(&mut decoder).map_err(|e| e.to_string())?;
        let n0 = read_vec3(&mut decoder).map_err(|e| e.to_string())?;
        let has_n1 = read_u8(&mut decoder).map_err(|e| e.to_string())?;
        let n1 = if has_n1 != 0 {
            Some(read_vec3(&mut decoder).map_err(|e| e.to_string())?)
        } else {
            None
        };
        silhouette_candidates.push(SilhouetteCandidate { p0, p1, n0, n1 });
    }

    Ok(I3dLoadedScene {
        meta,
        triangles,
        edges,
        silhouette_candidates,
    })
}
