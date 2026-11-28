use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use serde::{Deserialize, Serialize};

pub const CHUNK: usize = 256;
pub const SCALE: f32 = 2.;
pub const WORLD_SIZE: IVec2 = ivec2(10, 10);

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    Air = 0,
    Solid = 1,
}
impl Material {
    pub fn to_color(self) -> [u8; 4] {
        match self {
            Material::Air => [0, 0, 0, 0],
            Material::Solid => [200, 200, 200, 255],
        }
    }
}

pub struct Chunk {
    pub pixels: Vec<Material>,
    pub image_handle: Handle<Image>,
    pub dirty_mesh: bool,
    pub dirty_update: bool,
}

impl Chunk {
    pub fn new(images: &mut Assets<Image>) -> Self {
        let size = Extent3d {
            width: CHUNK as u32,
            height: CHUNK as u32,
            depth_or_array_layers: 1,
        };
        let image = Image::new_fill(
            size,
            TextureDimension::D2,
            &[0, 0, 0, 0],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        Self {
            pixels: vec![Material::Air; CHUNK * CHUNK],
            image_handle: images.add(image),
            dirty_mesh: true,
            dirty_update: false,
        }
    }
    pub fn get(self, x: usize, y: usize) -> Material {
        self.pixels[y * CHUNK + x]
    }
    pub fn set(&mut self, x: usize, y: usize, material: Material) {
        let idx = y * CHUNK + x;
        self.pixels[idx] = material;
    }
    pub fn update_mesh(&mut self, images: &mut Assets<Image>) {
        if !self.dirty_mesh {
            return;
        }
        let Some(mut image) = images.get_mut(&self.image_handle) else {
            return;
        };
        let Some(data) = image.data.as_mut() else {
            return;
        };
        for y in 0..CHUNK {
            for x in 0..CHUNK {
                let mat = self.pixels[y * CHUNK + x];
                let byte_offset = (y * CHUNK + x) * 4;
                data[byte_offset..byte_offset + 4].copy_from_slice(&mat.to_color());
            }
        }
        self.dirty_mesh = false;
    }
}
#[derive(Resource, Default)]
pub struct GameWorld {
    pub chunks: HashMap<IVec2, Chunk>,
    pub entities: HashMap<IVec2, Entity>,
}
pub fn create_chunk(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    world: &mut GameWorld,
    coord: IVec2,
) {
    let mut chunk = Chunk::new(images);
    chunk.pixels[1] = Material::Solid;
    chunk.update_mesh(images);
    let chunk_world_size = CHUNK as f32 * SCALE;
    let pos = Vec3::new(
        (coord.x as f32 + 0.5) * chunk_world_size,
        (coord.y as f32 + 0.5) * chunk_world_size,
        0.,
    );
    let entity = commands
        .spawn((
            Sprite {
                image: chunk.image_handle.clone(),
                custom_size: Some(Vec2::splat(chunk_world_size)),
                ..default()
            },
            Transform::from_translation(pos),
        ))
        .id();

    world.chunks.insert(coord, chunk);
    world.entities.insert(coord, entity);
}

pub fn sync_chunks_system(mut world: ResMut<GameWorld>, mut images: ResMut<Assets<Image>>) {
    for chunk in world.chunks.values_mut() {
        chunk.update_mesh(&mut images);
    }
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut world: ResMut<GameWorld>,
) {
    for y in 0..WORLD_SIZE.y {
        for x in 0..WORLD_SIZE.x {
            create_chunk(&mut commands, &mut images, &mut world, ivec2(x, y));
        }
    }
}
