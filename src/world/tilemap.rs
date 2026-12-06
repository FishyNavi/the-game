use bevy::prelude::*;
use tiled::{LayerType, Loader, ObjectShape, PropertyValue};

use crate::world::chunk::{Material, SCALE};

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
        id: String,
    },
}

#[derive(Clone, Debug)]
pub struct MapObject {
    pub pos: Vec2,
    pub kind: MapObjectKind,
}

pub fn load_map_objects(path: &str) -> Result<Vec<MapObject>, tiled::Error> {
    let mut loader = Loader::new();
    let map = loader.load_tmx_map(path)?;
    let height = (map.height * TILE) as f32;
    let mut objects = Vec::new();

    for layer in map.layers() {
        let LayerType::Objects(object_layer) = layer.layer_type() else {
            continue;
        };
        for obj in object_layer.objects() {
            let (ox, oy, size) = match &obj.shape {
                ObjectShape::Point { .. } => (obj.x, obj.y, Vec2::ZERO),
                ObjectShape::Rect { width, height, .. } => (
                    obj.x + *width * 0.5,
                    obj.y + *height * 0.5,
                    Vec2::new(*width, *height),
                ),
                _ => (obj.x, obj.y, Vec2::ZERO),
            };

            let pos = Vec2::new(ox * SCALE, (height - oy) * SCALE);
            let kind = obj
                .properties
                .get("kind")
                .and_then(|val| match val {
                    PropertyValue::StringValue(s) => Some(s.as_str()),
                    _ => None,
                })
                .unwrap_or(obj.user_type.as_str());
            let get_key = |key: &str| -> String {
                obj.properties
                    .get(key)
                    .and_then(|val| match val {
                        PropertyValue::StringValue(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or("default".to_string())
            };
            match kind {
                "player" => {
                    objects.push(MapObject {
                        pos,
                        kind: MapObjectKind::PlayerSpawn,
                    });
                }
                "npc" => {
                    let name = if obj.name.is_empty() {
                        get_key("name")
                    } else {
                        obj.name.clone()
                    };
                    let raw_text = get_key("text");
                    let mut lines: Vec<String> = raw_text
                        .split('|')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();

                    if lines.is_empty() && !raw_text.is_empty() {
                        lines.push(raw_text);
                    }

                    objects.push(MapObject {
                        pos,
                        kind: MapObjectKind::Npc {
                            name,
                            portrait: get_key("portrait"),
                            lines,
                            range: 70.0,
                        },
                    });
                }
                "dialogue_zone" => {
                    objects.push(MapObject {
                        pos,
                        kind: MapObjectKind::DialogueZone {
                            size: size * SCALE,
                            speaker: get_key("speaker"),
                            portrait: get_key("portrait"),
                            text: get_key("text"),
                        },
                    });
                }
                "cutscene_zone" => {
                    objects.push(MapObject {
                        pos,
                        kind: MapObjectKind::CutsceneZone {
                            size: size * SCALE,
                            id: get_key("cutscene"),
                        },
                    });
                }
                _ => {}
            }
        }
    }
    Ok(objects)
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
