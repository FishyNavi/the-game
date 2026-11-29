use crate::world::chunk::SCALE;

const fn px(world_units: f32) -> i32 {
    (world_units / SCALE) as i32
}

const BASE_HEIGHT: i32 = px(2400.);
const CLIFF_X: i32 = px(1100.);
const CLIFF_HEIGHT: i32 = px(170.);
const MOUNTAIN_START: i32 = px(1700.);
const MOUNTAIN_LENGTH: i32 = px(2600.);
const MOUNTAIN_HEIGHT: i32 = px(1700.);
const ROCK_LINE: i32 = BASE_HEIGHT + px(700.);
const SNOW_LINE: i32 = BASE_HEIGHT + px(1300.);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Grass,
    Dirt,
    Stone,
    Snow,
}

pub fn height_at(x: i32) -> i32 {
    let xf = x as f32;

    let hills = (noise(xf * SCALE / 300.) - 0.5) * (60. / SCALE)
        + (noise(xf * SCALE / 90.) - 0.5) * (16. / SCALE);

    let bumps = (noise(xf / 4.) - 0.5) * 3.;

    let t = ((xf - MOUNTAIN_START as f32) / MOUNTAIN_LENGTH as f32).clamp(0., 1.);
    let mountain = MOUNTAIN_HEIGHT as f32 * t * t * (3. - 2. * t);

    let cliff = if x >= CLIFF_X { CLIFF_HEIGHT } else { 0 };

    BASE_HEIGHT + cliff + (hills + bumps + mountain).round() as i32
}

pub fn layer_at(x: i32, y: i32) -> Option<Layer> {
    let top = height_at(x);
    if y > top {
        return None;
    }
    let depth = top - y;
    let wobble = (hash(x, 1) % 3) as i32;

    Some(if top > SNOW_LINE {
        if depth < 5 + wobble {
            Layer::Snow
        } else {
            Layer::Stone
        }
    } else if top > ROCK_LINE {
        Layer::Stone
    } else if depth < 3 + wobble {
        Layer::Grass
    } else if depth < 14 + wobble * 2 + (noise(x as f32 / 20.) * 6.) as i32 {
        Layer::Dirt
    } else {
        Layer::Stone
    })
}

pub fn color_at(layer: Layer, x: i32, y: i32) -> [u8; 4] {
    let (r, g, b) = match layer {
        Layer::Grass => (88, 148, 62),
        Layer::Dirt => (121, 85, 58),
        Layer::Stone => (112, 112, 120),
        Layer::Snow => (238, 242, 250),
    };
    let j = (hash(x, y) % 17) as i32 - 8; // -8..=8
    let c = |v: i32| (v + j).clamp(0, 255) as u8;
    [c(r), c(g), c(b), 255]
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

fn rand01(x: i32, y: i32) -> f32 {
    (hash(x, y) & 0xFFFF) as f32 / 65535.
}

fn noise(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let t = f * f * (3. - 2. * f);
    let a = rand01(i as i32, 7);
    let b = rand01(i as i32 + 1, 7);
    a + (b - a) * t
}
