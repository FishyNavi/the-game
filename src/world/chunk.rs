use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    math::{USizeVec2, usizevec2},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use serde::{Deserialize, Serialize};

use crate::world::terrain::{self, Layer};

pub const CHUNK: usize = 256;
pub const SCALE: f32 = 2.;
pub const WORLD_SIZE: IVec2 = ivec2(10, 10);

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Snow = 4,
}

impl Material {
    pub fn is_solid(self) -> bool {
        !matches!(self, Self::Air)
    }

    pub fn from_layer(layer: Layer) -> Self {
        match layer {
            Layer::Grass => Self::Grass,
            Layer::Dirt => Self::Dirt,
            Layer::Stone => Self::Stone,
            Layer::Snow => Self::Snow,
        }
    }

    pub fn to_layer(self) -> Option<Layer> {
        match self {
            Self::Air => None,
            Self::Grass => Some(Layer::Grass),
            Self::Dirt => Some(Layer::Dirt),
            Self::Stone => Some(Layer::Stone),
            Self::Snow => Some(Layer::Snow),
        }
    }

    pub fn to_color(self) -> [u8; 4] {
        match self {
            Self::Air => [0, 0, 0, 0],
            Self::Grass => [88, 148, 62, 255],
            Self::Dirt => [121, 85, 58, 255],
            Self::Stone => [112, 112, 120, 255],
            Self::Snow => [238, 242, 250, 255],
        }
    }
}

pub struct Chunk {
    pub coord: IVec2,
    pub pixels: Vec<Material>,
    pub colors: Vec<[u8; 4]>,
    pub image_handle: Handle<Image>,
    pub dirty_mesh: bool,
    pub dirty_update: bool,
}

impl Chunk {
    pub fn new(coord: IVec2, images: &mut Assets<Image>) -> Self {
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
            coord,
            pixels: vec![Material::Air; CHUNK * CHUNK],
            colors: vec![[0, 0, 0, 0]; CHUNK * CHUNK],
            image_handle: images.add(image),
            dirty_mesh: true,
            dirty_update: false,
        }
    }

    pub fn get(&self, pos: USizeVec2) -> Material {
        self.pixels[pos.y * CHUNK + pos.x]
    }

    pub fn set(&mut self, pos: USizeVec2, material: Material) {
        let idx = pos.y * CHUNK + pos.x;
        self.pixels[idx] = material;
        let wx = self.coord.x * CHUNK as i32 + pos.x as i32;
        let wy = self.coord.y * CHUNK as i32 + pos.y as i32;
        self.colors[idx] = match material.to_layer() {
            Some(layer) => terrain::color_at(layer, wx, wy),
            None => [0, 0, 0, 0],
        };
        self.dirty_mesh = true;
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
            let img_y = CHUNK - 1 - y;
            for x in 0..CHUNK {
                let src_idx = y * CHUNK + x;
                let dst_byte_offset = (img_y * CHUNK + x) * 4;
                data[dst_byte_offset..dst_byte_offset + 4].copy_from_slice(&self.colors[src_idx]);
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

impl GameWorld {
    pub fn check_wall(&self, center: Vec2, size: Vec2, dir: IVec2, max_dist: f32) -> Option<f32> {
        const EPS: f32 = 0.01;
        let half = size * 0.5;
        let px = |v: f32| (v / SCALE).floor() as i32;
        let lead = |e: f32, d: i32| -> i32 {
            if d > 0 {
                (e / SCALE).ceil() as i32 - 1
            } else {
                (e / SCALE).floor() as i32
            }
        };
        let steps = (max_dist / SCALE).ceil() as i32 + 1;

        if dir.x != 0 {
            let d = dir.x.signum();
            let edge = center.x + d as f32 * half.x;
            let y0 = px(center.y - half.y + EPS);
            let y1 = px(center.y + half.y - EPS);
            let start = lead(edge, d);
            for i in 1..=steps {
                let c = start + d * i;
                if (y0..=y1).any(|y| self.is_solid(ivec2(c, y))) {
                    let wall_edge = if d > 0 {
                        c as f32 * SCALE
                    } else {
                        (c + 1) as f32 * SCALE
                    };
                    let gap = (wall_edge - edge) * d as f32;
                    return (gap <= max_dist).then_some(gap.max(0.0));
                }
            }
        } else if dir.y != 0 {
            let d = dir.y.signum();
            let edge = center.y + d as f32 * half.y;
            let x0 = px(center.x - half.x + EPS);
            let x1 = px(center.x + half.x - EPS);
            let start = lead(edge, d);
            for i in 1..=steps {
                let r = start + d * i;
                if (x0..=x1).any(|x| self.is_solid(ivec2(x, r))) {
                    let wall_edge = if d > 0 {
                        r as f32 * SCALE
                    } else {
                        (r + 1) as f32 * SCALE
                    };
                    let gap = (wall_edge - edge) * d as f32;
                    return (gap <= max_dist).then_some(gap.max(0.0));
                }
            }
        }
        None
    }

    pub fn is_near(&self, center: Vec2, size: Vec2, dir: IVec2, max_dist: f32) -> bool {
        const TOUCH: f32 = 0.05;
        matches!(self.check_wall(center, size, dir, max_dist), Some(g) if g > TOUCH)
    }

    pub fn get_pixel_pos(pos: Vec2) -> (IVec2, IVec2) {
        let global_position = (pos / SCALE).floor().as_ivec2();
        let chunk_size = IVec2::splat(CHUNK as i32);
        let chunk_coord = global_position.div_euclid(chunk_size);
        let local_coord = global_position.rem_euclid(chunk_size);

        (chunk_coord, local_coord)
    }

    pub fn is_solid(&self, p: IVec2) -> bool {
        let cs = IVec2::splat(CHUNK as i32);
        let chunk = p.div_euclid(cs);
        let l = p.rem_euclid(cs);
        self.chunks
            .get(&chunk)
            .is_some_and(|c| c.pixels[l.y as usize * CHUNK + l.x as usize].is_solid())
    }
}

pub fn create_chunk(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    world: &mut GameWorld,
    coord: IVec2,
) {
    let mut chunk = Chunk::new(coord, images);
    generate_chunk(&mut chunk, coord);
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

fn generate_chunk(chunk: &mut Chunk, pos: IVec2) {
    let start_pos = ivec2(pos.x * CHUNK as i32, pos.y * CHUNK as i32);
    for y in 0..CHUNK {
        for x in 0..CHUNK {
            let wx = start_pos.x + x as i32;
            let wy = start_pos.y + y as i32;
            let idx = y * CHUNK + x;

            if let Some(layer) = terrain::layer_at(wx, wy) {
                chunk.pixels[idx] = Material::from_layer(layer);
                chunk.colors[idx] = terrain::color_at(layer, wx, wy);
            } else {
                chunk.pixels[idx] = Material::Air;
                chunk.colors[idx] = [0, 0, 0, 0];
            }
        }
    }
    chunk.dirty_mesh = true;
}
