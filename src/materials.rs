use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ReefMaterial {
    #[uniform(0)]
    pub tint: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub field: Handle<Image>,
}

impl Material for ReefMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wgsl".into()
    }
}

#[derive(Resource)]
pub struct OceanField(pub Handle<Image>);
pub fn bake_field(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(OceanField(images.add(ocean_field())));
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkinMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub field: Handle<Image>,
}
impl Material for SkinMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/skin.wgsl".into()
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        desc: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        Ok(())
    }
}

// A single tile for all water and stone. Bake the expensive cellular search once.
fn hash(p: IVec2, period: i32) -> f32 {
    let q = p.rem_euclid(IVec2::splat(period));
    let mut x = (q.x as u32).wrapping_mul(374761393) ^ (q.y as u32).wrapping_mul(668265263);
    x = (x ^ (x >> 13)).wrapping_mul(1274126177);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}

fn noise(uv: Vec2, period: i32) -> f32 {
    let p = uv * period as f32;
    let base = p.floor().as_ivec2();
    let t = p.fract();
    let s = t * t * (3.0 - 2.0 * t);
    let row = |q| hash(q, period).lerp(hash(q + IVec2::X, period), s.x);
    row(base).lerp(row(base + IVec2::Y), s.y)
}

pub fn ocean_field() -> Image {
    const N: u32 = 256;
    let mut pixels = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let uv = Vec2::new(x as f32, y as f32) / N as f32;
            let grain = noise(uv, 128);
            let fine = noise(uv, 32) * 0.52 + noise(uv, 64) * 0.28 + grain * 0.20;
            let height = noise(uv, 5) * 0.45 + noise(uv, 12) * 0.26 + fine * 0.29;
            let p = uv * 6.0 + 0.6 * Vec2::new(noise(uv, 8), noise(uv, 7));
            let mut d = Vec2::splat(10.0);
            for j in -1..=1 {
                for i in -1..=1 {
                    let cell = p.floor().as_ivec2() + IVec2::new(i, j);
                    let center = cell.as_vec2()
                        + 0.15
                        + 0.7 * Vec2::new(hash(cell, 6), hash(cell + IVec2::new(3, 2), 6));
                    let r = p.distance(center);
                    d = Vec2::new(d.x.min(r), d.y.min(d.x.max(r)));
                }
            }
            let line = 1.0 / (1.0 + 180.0 * (d.y - d.x).powi(2));
            pixels.extend([height, line, fine, grain].map(|c| (c * 255.0) as u8));
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: N,
            height: N,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Thin rim and a small reflected patch of sky on a camera-facing bubble.
pub fn bubble(images: &mut Assets<Image>) -> StandardMaterial {
    let mut data = Vec::new();
    for j in 0..32 {
        for i in 0..32 {
            let p = Vec2::new(i as f32 - 15.5, j as f32 - 15.5) / 15.;
            let edge = (1. - (p.length() - 0.86).abs() * 7.).max(0.);
            let glint = (1. - (p - Vec2::new(-0.38, -0.49)).length() * 3.).max(0.);
            data.extend([177, 236, 255, ((edge * 0.76 + glint) * 255.) as u8]);
        }
    }
    let image = Image::new(
        Extent3d {
            width: 32,
            height: 32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    StandardMaterial {
        base_color_texture: Some(images.add(image)),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        fog_enabled: false,
        ..default()
    }
}
