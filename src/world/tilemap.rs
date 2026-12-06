use bevy::prelude::*;
use tiled::{LayerType, Loader};

use crate::world::chunk::Material;

pub const TILE: u32 = 8;

#[derive(Clone, Debug)]
pub enum MapObjectKind {
    PlayerSpawn,
    Npc {
        name: String,
        portrait: String,
        lines: Vec<String>,
        range: f32,
    },
    DialogueZone {
        size: Vec2,
        speaker: String,
        portrait: String,
        text: String,
    },
    CutsceneZone {
        size: Vec2,
    },
}

#[derive(Clone, Debug)]
pub struct MapObject {
    pub pos: Vec2,
    pub kind: MapObjectKind,
}

#[derive(Clone, Debug, Default, Component)]
pub struct Tilemap {
    width: u32,
    height: u32,
    tiles: Vec<Material>,
}
impl Tilemap {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            tiles: vec![Material::Air; width as usize * height as usize],
        }
    }
    pub fn size(&self) -> UVec2 {
        uvec2(self.width, self.height)
    }
    fn index_of(&self, tile: UVec2) -> Option<u32> {
        if tile.x < self.width && tile.y < self.height {
            Some(tile.y * self.width + tile.x)
        } else {
            None
        }
    }
    pub fn get(&self, tile: UVec2) -> Material {
        if let Some(idx) = self.index_of(tile) {
            self.tiles[idx as usize]
        } else {
            Material::Air
        }
    }
    pub fn set(&mut self, tile: UVec2, material: Material) -> bool {
        if let Some(idx) = self.index_of(tile) {
            self.tiles[idx as usize] = material;
            true
        } else {
            false
        }
    }
}
pub fn load_tilemap(path: &str) -> Result<Tilemap, tiled::Error> {
    let mut loader = Loader::new();
    let map = loader.load_tmx_map(path)?;
    let width = map.width;
    let height = map.height;
    let mut tilemap = Tilemap::new(width, height);

    for layer in map.layers() {
        let LayerType::Tiles(tile_layer) = layer.layer_type() else {
            continue;
        };

        let layer_w = tile_layer.width().unwrap_or(map.width);
        let layer_h = tile_layer.height().unwrap_or(map.height);

        for y in 0..layer_h {
            for x in 0..layer_w {
                let material = match tile_layer.get_tile(x as i32, y as i32) {
                    Some(tile) => id_to_mat(tile.id()),
                    None => Material::Air,
                };
                tilemap.set(uvec2(x, y), material);
            }
        }
    }
    Ok(tilemap)
}
fn id_to_mat(id: u32) -> Material {
    Material::from_u16(id as u16)
}
