//! Game textures (DDS inside WTA/WTP/WTB) as Bevy `Image`s.
//!
//! Block-compressed DDS (DXT1/3/5 = BC1/2/3, BC4/5) are uploaded as-is with
//! every mip level present in the file when the device supports BC and the
//! top level is a whole number of 4x4 blocks; otherwise the top level is
//! decoded on the CPU to RGBA8 (`MGRR_NO_BC=1` forces this, as in
//! `mgrr-render`). Albedo textures use the `*Srgb` formats, everything else
//! (normal maps, UI) the linear ones.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::renderer::RenderDevice;
use mgrr_formats::dds::{Dds, DdsFormat};
use mgrr_formats::wta::TextureSet;
use std::collections::HashMap;

/// Sampler of model textures: repeat, trilinear, 16x anisotropic (the
/// viewer's `material` sampler).
pub fn model_sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    })
}

/// Sampler of effect / UI textures: clamp, trilinear.
pub fn clamp_sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        address_mode_w: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    })
}

fn bc_format(f: DdsFormat, srgb: bool) -> Option<TextureFormat> {
    use TextureFormat as T;
    Some(match (f, srgb) {
        (DdsFormat::Dxt1, false) => T::Bc1RgbaUnorm,
        (DdsFormat::Dxt1, true) => T::Bc1RgbaUnormSrgb,
        (DdsFormat::Dxt3, false) => T::Bc2RgbaUnorm,
        (DdsFormat::Dxt3, true) => T::Bc2RgbaUnormSrgb,
        (DdsFormat::Dxt5, false) => T::Bc3RgbaUnorm,
        (DdsFormat::Dxt5, true) => T::Bc3RgbaUnormSrgb,
        (DdsFormat::Bc4, _) => T::Bc4RUnorm,
        (DdsFormat::Bc5, _) => T::Bc5RgUnorm,
        _ => return None,
    })
}

/// Whether BC textures can be sampled directly (and are not disabled with
/// `MGRR_NO_BC`).
pub fn bc_supported(device: Option<&RenderDevice>) -> bool {
    device.is_some_and(|d| d.features().contains(bevy::render::settings::WgpuFeatures::TEXTURE_COMPRESSION_BC))
        && std::env::var_os("MGRR_NO_BC").is_none()
}

/// A DDS as a Bevy image (GPU-only copy), `None` for cube maps and formats
/// we can neither upload nor decode.
pub fn dds_image(dds: &Dds, srgb: bool, bc: bool, sampler: ImageSampler) -> Option<Image> {
    if dds.cubemap || dds.width == 0 || dds.height == 0 {
        return None;
    }
    let size = Extent3d { width: dds.width, height: dds.height, depth_or_array_layers: 1 };
    let format = bc_format(dds.format, srgb).filter(|_| bc && dds.width.is_multiple_of(4) && dds.height.is_multiple_of(4));
    let mut image = if let Some(format) = format {
        // Only levels fully present in the payload (small mips are stored
        // at their block-rounded size, which is what wgpu expects).
        let max_mips = 32 - dds.width.max(dds.height).leading_zeros();
        let mut data = Vec::new();
        let mut levels = 0;
        for l in 0..dds.mip_count.min(max_mips) {
            match dds.level(l) {
                Some(d) => {
                    data.extend_from_slice(d);
                    levels += 1;
                }
                None => break,
            }
        }
        if levels == 0 {
            return cpu_image(dds, srgb, size, sampler);
        }
        let mut image = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
        image.texture_descriptor.mip_level_count = levels;
        image.data = Some(data);
        image
    } else {
        return cpu_image(dds, srgb, size, sampler);
    };
    image.sampler = sampler;
    Some(image)
}

/// A cube-map DDS (6 faces, each with its mip chain, in the file's
/// face-major order = wgpu's layer-major upload order) as a cube `Image`.
/// BC formats (the stages' cube maps), or 32-bit ones turned into RGBA (the
/// effect models' reflection cubes are B8G8R8A8).
pub fn dds_cube_image(dds: &Dds, srgb: bool, bc: bool, sampler: ImageSampler) -> Option<Image> {
    use bevy::render::render_resource::{TextureViewDescriptor, TextureViewDimension};
    if !dds.cubemap || dds.width == 0 || dds.width != dds.height {
        return None;
    }
    if matches!(dds.format, DdsFormat::Bgra8 | DdsFormat::Bgrx8 | DdsFormat::Rgba8) {
        let max_mips = 32 - dds.width.leading_zeros();
        let mips = dds.mip_count.clamp(1, max_mips);
        let face_bytes: usize = (0..mips).map(|l| ((dds.width >> l).max(1) as usize).pow(2) * 4).sum();
        let src = dds.payload.get(..face_bytes * 6)?;
        let mut data = Vec::with_capacity(src.len());
        for p in src.as_chunks::<4>().0 {
            data.extend_from_slice(&match dds.format {
                DdsFormat::Rgba8 => *p,
                DdsFormat::Bgrx8 => [p[2], p[1], p[0], 255],
                _ => [p[2], p[1], p[0], p[3]],
            });
        }
        let size = Extent3d { width: dds.width, height: dds.height, depth_or_array_layers: 6 };
        let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
        let mut image = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
        image.texture_descriptor.mip_level_count = mips;
        image.data = Some(data);
        image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
        image.sampler = sampler;
        return Some(image);
    }
    if !bc || !dds.width.is_multiple_of(4) {
        return None;
    }
    let format = bc_format(dds.format, srgb)?;
    let max_mips = 32 - dds.width.leading_zeros();
    let mips = dds.mip_count.clamp(1, max_mips);
    let block = dds.format.block_bytes()?;
    let level_bytes = |l: u32| -> usize {
        let w = (dds.width >> l).max(1).div_ceil(4) as usize;
        w * w * block
    };
    let face_bytes: usize = (0..mips).map(level_bytes).sum();
    if dds.payload.len() < face_bytes * 6 {
        return None;
    }
    let size = Extent3d { width: dds.width, height: dds.height, depth_or_array_layers: 6 };
    let mut image = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = mips;
    image.data = Some(dds.payload[..face_bytes * 6].to_vec());
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image.sampler = sampler;
    Some(image)
}

fn cpu_image(dds: &Dds, srgb: bool, size: Extent3d, sampler: ImageSampler) -> Option<Image> {
    // 24-bit textures (`pre_texture.wtb`'s spec-power LUTs `0da7bff1` /
    // `50e2db38`, ...) stay unloaded as before `Bgr8` decoding existed: with
    // them the pa10 hair turns pink (2026-10-13), which needs the material
    // group to check the LUT use first. Only the final pass's noise texture
    // decodes them (`render::filter::NoiseTexture`).
    if dds.format == DdsFormat::Bgr8 {
        return None;
    }
    let rgba = dds.decode_rgba8()?;
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let mut image = Image::new(size, TextureDimension::D2, rgba, format, RenderAssetUsages::RENDER_WORLD);
    image.sampler = sampler;
    Some(image)
}

/// A 1x1 image of one colour.
pub fn solid_image(rgba: [u8; 4], srgb: bool) -> Image {
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let mut image = Image::new(Extent3d::default(), TextureDimension::D2, rgba.to_vec(), format, RenderAssetUsages::RENDER_WORLD);
    image.sampler = model_sampler();
    image
}

/// Upload counters (logs, docs).
#[derive(Debug, Default, Clone, Copy)]
pub struct TextureStats {
    pub bc: usize,
    pub cpu: usize,
    pub failed: usize,
}

/// Model textures shared between models (a stage's pieces reference the same
/// room / common WTBs), keyed by (WTA texture id, sRGB) — the
/// `mgrr_render::TextureLibrary` of the Bevy port.
#[derive(Resource)]
pub struct TextureCache {
    map: HashMap<(u32, bool), Option<Handle<Image>>>,
    cubes: HashMap<u32, Option<Handle<Image>>>,
    /// Missing albedo (shared refs, cube maps): white.
    pub white: Handle<Image>,
    /// White, linear (translated shaders sample every texture raw).
    pub white_linear: Handle<Image>,
    /// Black, linear.
    pub black_linear: Handle<Image>,
    /// Missing normal map: flat (128, 128, 255).
    pub flat_normal: Handle<Image>,
    /// Missing cube map: mid grey, 1x1 per face.
    pub grey_cube: Handle<Image>,
    pub bc: bool,
    pub stats: TextureStats,
}

/// A 1x1 cube map of one colour.
fn solid_cube(rgba: [u8; 4]) -> Image {
    use bevy::render::render_resource::{TextureViewDescriptor, TextureViewDimension};
    let size = Extent3d { width: 1, height: 1, depth_or_array_layers: 6 };
    let data: Vec<u8> = (0..6).flat_map(|_| rgba).collect();
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image.sampler = model_sampler();
    image
}

impl TextureCache {
    pub fn new(images: &mut Assets<Image>, bc: bool) -> Self {
        TextureCache {
            map: HashMap::new(),
            cubes: HashMap::new(),
            white: images.add(solid_image([255; 4], true)),
            white_linear: images.add(solid_image([255; 4], false)),
            black_linear: images.add(solid_image([0, 0, 0, 255], false)),
            flat_normal: images.add(solid_image([128, 128, 255, 255], false)),
            grey_cube: images.add(solid_cube([128, 128, 128, 255])),
            bc,
            stats: TextureStats::default(),
        }
    }

    /// Texture `id` from the first set that has it, uploaded once.
    pub fn get(&mut self, images: &mut Assets<Image>, sets: &[&TextureSet], id: u32, srgb: bool) -> Option<Handle<Image>> {
        if let Some(h) = self.map.get(&(id, srgb)) {
            return h.clone();
        }
        // A texture none of these sets holds is not cached as missing: a
        // later model may bring it (the Custom Body's helmet `pl1014` uses
        // the sheath `pl1013`'s atlas; caching the miss turned the sheath
        // white).
        let found = sets.iter().find_map(|s| s.get(id));
        if found.is_none() {
            self.stats.failed += 1;
            return None;
        }
        let image = found.and_then(|t| {
            let dds = Dds::parse(t.dds).ok()?;
            dds_image(&dds, srgb, self.bc, model_sampler())
        });
        let h = match image {
            Some(img) => {
                if img.texture_descriptor.format.is_compressed() {
                    self.stats.bc += 1;
                } else {
                    self.stats.cpu += 1;
                }
                Some(images.add(img))
            }
            None => {
                self.stats.failed += 1;
                None
            }
        };
        self.map.insert((id, srgb), h.clone());
        h
    }

    /// Cube map `id` from the first set that has it (BC only).
    pub fn get_cube(&mut self, images: &mut Assets<Image>, sets: &[&TextureSet], id: u32) -> Option<Handle<Image>> {
        if let Some(h) = self.cubes.get(&id) {
            return h.clone();
        }
        let image = sets.iter().find_map(|s| s.get(id)).and_then(|t| {
            let dds = Dds::parse(t.dds).ok()?;
            dds_cube_image(&dds, false, self.bc, model_sampler())
        });
        let h = image.map(|i| images.add(i));
        self.cubes.insert(id, h.clone());
        h
    }

    /// Distinct textures uploaded.
    pub fn uploaded(&self) -> usize {
        self.map.values().filter(|v| v.is_some()).count()
    }

    /// Drops every cached texture (stage unload).
    pub fn clear(&mut self) {
        self.map.clear();
        self.cubes.clear();
        self.stats = TextureStats::default();
    }
}
