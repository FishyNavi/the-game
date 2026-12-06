use std::{collections::HashMap, error::Error, fs, path::PathBuf};

use bevy::{
    asset::RenderAssetUsages,
    math::USizeVec2,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bincode;
use serde::{Deserialize, Serialize};
use serde_json;

use crate::world::terrain::{self, Layer};
use crate::world::tilemap::{TILE, Tilemap, load_tilemap};
pub const CHUNK: usize = 256;
pub const SCALE: f32 = 2.;
pub const WORLD_SIZE: IVec2 = ivec2(10, 10);

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WorldId(String);

impl WorldId {
    pub fn new(id: String) -> Self {
        Self(id)
    }
    pub fn dir(&self) -> PathBuf {
        PathBuf::from("saves").join(&self.0)
    }

    pub fn chunks_dir(&self) -> PathBuf {
        self.dir().join("chunks")
    }

    pub fn chunks_path(&self, coord: IVec2) -> PathBuf {
        self.chunks_dir()
            .join(format!("{}_{}.bin", coord.x, coord.y))
    }

    pub fn meta_path(&self) -> PathBuf {
        self.dir().join("meta.json")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldMeta {
    pub name: String,
    pub seed: u64,
}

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

    pub fn from_u16(x: u16) -> Self {
        match x {
            1 => Self::Grass,
            2 => Self::Dirt,
            3 => Self::Stone,
            4 => Self::Snow,
            _ => Self::Air,
        }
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChunkMem {
    pub coord: IVec2,
    pub pixels: Vec<u16>,
}

pub struct Chunk {
    pub coord: IVec2,
    pub pixels: Vec<Material>,
    pub colors: Vec<[u8; 4]>,
    pub image_handle: Handle<Image>,
    pub dirty_mesh: bool,
    pub dirty_update: bool,
    pub dirty_save: bool,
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
            dirty_save: false,
        }
    }
    pub fn fill_tile(&mut self, pos: UVec2, mat: Material) {
        for dy in 0..TILE {
            for dx in 0..TILE {
                let x = pos.x + dx;
                let y = pos.y + dy;
                // Check just in case
                if x < CHUNK as u32 && y < CHUNK as u32 {
                    self.set(uvec2(x, y), mat);
                }
            }
        }
    }

    pub fn get(&self, pos: USizeVec2) -> Material {
        self.pixels[pos.y * CHUNK + pos.x]
    }

    pub fn set(&mut self, pos: UVec2, material: Material) {
        let idx = pos.y as usize * CHUNK + pos.x as usize;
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
    pub fn convert_to_memory(&self) -> ChunkMem {
        ChunkMem {
            coord: self.coord,
            pixels: self.pixels.iter().map(|p| *p as u16).collect(),
        }
    }
    pub fn from_memory(mem_chunk: ChunkMem, images: &mut Assets<Image>) -> Self {
        let mut chunk = Self::new(mem_chunk.coord, images);
        let (start_x, start_y) = (mem_chunk.coord * CHUNK as i32).into(); // Why not?

        let len = CHUNK * CHUNK;

        for idx in 0..len {
            let raw = mem_chunk.pixels.get(idx).copied().unwrap_or(0);
            let mat = Material::from_u16(raw);

            let x = (idx % CHUNK) as i32;
            let y = (idx / CHUNK) as i32;
            let wx = start_x + x;
            let wy = start_y + y;

            let color = match mat.to_layer() {
                Some(layer) => terrain::color_at(layer, wx, wy),
                None => [0, 0, 0, 0],
            };

            chunk.pixels[idx] = mat;
            chunk.colors[idx] = color;
        }

        chunk.dirty_mesh = true;
        chunk
    }
}
fn save_chunk(world: &GameWorld, coord: IVec2) -> Result<(), Box<dyn Error>> {
    // it's better to do this than passing it as a variable, right?
    let Some(id) = &world.world_id else {
        return Ok(());
    };
    let Some(chunk) = world.chunks.get(&coord) else {
        return Ok(());
    };
    if !chunk.dirty_save {
        return Ok(());
    }

    fs::create_dir_all(id.chunks_dir())?;
    let mem = chunk.convert_to_memory();
    let bytes = bincode::serialize(&mem)?;
    fs::write(id.chunks_path(coord), bytes)?;

    Ok(())
}

pub fn save_world(world: &GameWorld) -> Result<(), Box<dyn Error>> {
    let Some(id) = &world.world_id else {
        return Ok(());
    };

    fs::create_dir_all(id.chunks_dir())?;

    if let Some(meta) = &world.world_meta {
        let meta_json = serde_json::to_string_pretty(meta)?;
        fs::write(id.meta_path(), meta_json)?;
    }
    for coord in world.chunks.keys() {
        save_chunk(world, *coord)?;
    }

    Ok(())
}

#[derive(Resource, Default)]
pub struct GameWorld {
    pub chunks: HashMap<IVec2, Chunk>,
    pub entities: HashMap<IVec2, Entity>,

    pub world_id: Option<WorldId>,
    pub world_meta: Option<WorldMeta>,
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

    pub fn is_solid(&self, p: IVec2) -> bool {
        let cs = IVec2::splat(CHUNK as i32);
        let chunk = p.div_euclid(cs);
        let l = p.rem_euclid(cs);
        self.chunks
            .get(&chunk)
            .is_some_and(|c| c.pixels[l.y as usize * CHUNK + l.x as usize].is_solid())
    }
    pub fn cleanup(&mut self, commands: &mut Commands) {
        for (_, entity) in self.entities.drain() {
            if let Ok(mut e) = commands.get_spawned_entity(entity) {
                e.despawn();
            }
        }
        self.chunks.clear();
    }
}
pub fn get_pixel_pos(pos: Vec2) -> (IVec2, IVec2) {
    let global_position = (pos / SCALE).floor().as_ivec2();
    let chunk_size = IVec2::splat(CHUNK as i32);
    let chunk_coord = global_position.div_euclid(chunk_size);
    let local_coord = global_position.rem_euclid(chunk_size);

    (chunk_coord, local_coord)
}
fn spawn_chunk(commands: &mut Commands, world: &mut GameWorld, chunk: Chunk) {
    let coord = chunk.coord;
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
pub fn generate_chunk_from_tilemap(chunk: &mut Chunk, tilemap: &Tilemap, coord: IVec2) {
    let tiles = CHUNK as u32 / TILE;
    let map_h = tilemap.size().y;

    for ty in 0..tiles {
        for tx in 0..tiles {
            let x = coord.x as u32 * tiles + tx;
            let world_ty = coord.y as u32 * tiles + ty;
            let y = map_h.saturating_sub(1).saturating_sub(world_ty); // flip
            let mat = tilemap.get(uvec2(x, y));

            let start_pos = uvec2(tx * TILE, ty * TILE);
            chunk.fill_tile(start_pos, mat);
        }
    }
    chunk.dirty_mesh = true;
    chunk.dirty_save = true;
}
pub fn create_chunk(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    world: &mut GameWorld,
    coord: IVec2,
    tilemap: Option<&Tilemap>,
) {
    let mut chunk = Chunk::new(coord, images);
    if let Some(tilemap) = tilemap {
        generate_chunk_from_tilemap(&mut chunk, &tilemap, coord);
    } else {
        generate_chunk(&mut chunk, coord);
        print!("AAAAAAAAAAAAAAAA");
    }
    chunk.update_mesh(images);
    spawn_chunk(commands, world, chunk);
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
    let default_id = WorldId::new("world_1".to_string());
    if default_id.meta_path().exists() {
        let _ = load_world(&mut commands, &mut images, &mut world, default_id, None);
    } else {
        let _ = create_and_load_world(
            &mut commands,
            &mut images,
            &mut world,
            "world_1".to_string(),
            "Default World".to_string(),
            12345,
            Some("assets/maps/test.tmx".to_string()),
        );
    }
}
pub fn create_and_load_world(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    world: &mut GameWorld,
    id: String,
    name: String,
    seed: u64,
    tilemap: Option<String>, // Here it is a path, but further down it is Tilmap struct
) -> Result<(), Box<dyn std::error::Error>> {
    let world_id = WorldId::new(id);
    let meta = WorldMeta {
        name: name.into(),
        seed,
    };

    let tilemap = if let Some(path) = tilemap {
        match load_tilemap(&path) {
            Ok(tilemap) => Some(tilemap),
            Err(e) => {
                info!("{}", e.to_string());
                None
            }
        }
    } else {
        None
    };

    fs::create_dir_all(world_id.chunks_dir())?;
    let meta_json = serde_json::to_string_pretty(&meta)?;
    fs::write(world_id.meta_path(), meta_json)?;

    load_world(commands, images, world, world_id, tilemap.as_ref())
}
fn load_world(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    world: &mut GameWorld,
    id: WorldId,
    tilemap: Option<&Tilemap>,
) -> Result<(), Box<dyn Error>> {
    let str = fs::read_to_string(id.meta_path())?;
    let meta: WorldMeta = serde_json::from_str(&str)?;

    world.cleanup(commands);
    world.world_id = Some(id.clone());
    world.world_meta = Some(meta);

    for y in 0..WORLD_SIZE.y {
        for x in 0..WORLD_SIZE.x {
            let chunk_path = id.chunks_path(ivec2(x, y));
            if chunk_path.exists() {
                let bytes = fs::read(&chunk_path)?;
                let mem: ChunkMem = bincode::deserialize(&bytes)?;
                let mut chunk = Chunk::from_memory(mem, images);

                chunk.update_mesh(images);
                spawn_chunk(commands, world, chunk);
            } else {
                create_chunk(commands, images, world, ivec2(x, y), tilemap);
            }
        }
    }
    Ok(())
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
    chunk.dirty_save = true;
    chunk.dirty_mesh = true;
}

pub fn auto_save(world: Res<GameWorld>) {
    let _ = save_world(&world); // Kindly ignore
    info!("Saved chunks");
}
