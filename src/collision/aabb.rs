use crate::{
    player::player::Velocity,
    world::chunk::{GameWorld, SCALE},
};
use bevy::prelude::*;

/// Tallest ledge / slope step (in pixels) that is walked up without jumping.
const STEP_UP_PX: i32 = 2;

/// Does a box (centre + half size, world units) overlap any solid pixel?
fn overlaps_solid(world: &GameWorld, center: Vec2, half: Vec2) -> bool {
    const EPS: f32 = 0.01;
    let px = |v: f32| (v / SCALE).floor() as i32;
    let (x0, x1) = (px(center.x - half.x + EPS), px(center.x + half.x - EPS));
    let (y0, y1) = (px(center.y - half.y + EPS), px(center.y + half.y - EPS));
    (x0..=x1).any(|x| (y0..=y1).any(|y| world.is_solid(ivec2(x, y))))
}

fn climb_slope(world: &GameWorld, start: Vec2, half: Vec2, dx: f32) -> Option<Vec2> {
    let mut pos = start;
    let n = (dx.abs() / SCALE).ceil().max(1.) as i32;
    let sub = dx / n as f32;
    for _ in 0..n {
        let x = pos.x + sub;
        let mut moved = false;
        for k in 0..=STEP_UP_PX {
            let y = pos.y + k as f32 * SCALE;
            if !overlaps_solid(world, vec2(pos.x, y), half)
                && !overlaps_solid(world, vec2(x, y), half)
            {
                pos = vec2(x, y);
                moved = true;
                break;
            }
        }
        if !moved {
            return None;
        }
    }
    Some(pos)
}

#[derive(Component)]
pub struct Collider {
    pub size: Vec2,
    pub on_ground: bool,
    pub wall: f32,
}
impl Collider {
    pub fn new(size: Vec2) -> Self {
        Self {
            size,
            on_ground: false,
            wall: 0.0,
        }
    }
}

pub fn move_and_collide(
    world: Res<GameWorld>,
    time: Res<Time>,
    mut entity: Query<(&mut Collider, &mut Velocity, &mut Transform)>,
) {
    const EPS: f32 = 0.01;
    let dt = time.delta_secs();
    let px = |v: f32| (v / SCALE).floor() as i32;

    for (mut collider, mut vel, mut tf) in &mut entity {
        let half = collider.size * 0.5;
        let mut pos = tf.translation.truncate();

        // x
        let dx = vel.0.x * dt;
        if dx != 0.0 {
            let dir = if dx > 0.0 { 1 } else { -1 };
            let d = dir as f32;
            let new_x = pos.x + dx;

            let y0 = px(pos.y - half.y + EPS);
            let y1 = px(pos.y + half.y - EPS);

            let cur = px(pos.x + d * half.x - d * EPS);
            let tgt = px(new_x + d * half.x - d * EPS);

            let mut hit = None;
            let mut c = cur;
            while c != tgt {
                c += dir;
                if (y0..=y1).any(|y| world.is_solid(ivec2(c, y))) {
                    hit = Some(c);
                    break;
                }
            }

            let climbed = match hit {
                Some(_) if collider.on_ground => climb_slope(&world, pos, half, dx),
                _ => None,
            };
            if let Some(p) = climbed {
                pos = p;
            }

            match hit.filter(|_| climbed.is_none()) {
                Some(c) => {
                    pos.x = if dir > 0 {
                        collider.wall = 1.;
                        c as f32 * SCALE - half.x
                    } else {
                        collider.wall = -1.;
                        (c + 1) as f32 * SCALE + half.x
                    };
                    vel.0.x = 0.0;
                }
                None => {
                    collider.wall = 0.;
                    pos.x = new_x
                }
            }
        }

        // y
        let dy = vel.0.y * dt;
        if dy != 0.0 {
            let dir = if dy > 0.0 { 1 } else { -1 };
            let d = dir as f32;
            let new_y = pos.y + dy;

            let x0 = px(pos.x - half.x + EPS);
            let x1 = px(pos.x + half.x - EPS);

            let cur = px(pos.y + d * half.y - d * EPS);
            let tgt = px(new_y + d * half.y - d * EPS);

            let mut hit = None;
            let mut r = cur;
            while r != tgt {
                r += dir;
                if (x0..=x1).any(|x| world.is_solid(ivec2(x, r))) {
                    hit = Some(r);
                    break;
                }
            }

            match hit {
                Some(r) => {
                    pos.y = if dir > 0 {
                        r as f32 * SCALE - half.y
                    } else {
                        collider.on_ground = true;
                        (r + 1) as f32 * SCALE + half.y
                    };
                    vel.0.y = 0.0;
                }
                None => {
                    collider.on_ground = false;
                    pos.y = new_y;
                }
            }
        }

        tf.translation.x = pos.x;
        tf.translation.y = pos.y;
    }
}
