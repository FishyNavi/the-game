use bevy::prelude::*;
use std::{default, f32::consts::FRAC_1_SQRT_2, time::Duration};

use crate::collision::aabb::Collider;
use crate::ui::cutscene::Cutscene;
use crate::ui::dialogue::Dialogue;
use crate::world::chunk::GameWorld;

const MAX_SPEED: f32 = 300.0;
const ACCELERATION: f32 = 1500.0;
const CLIMB_SPEED: f32 = 100.0;
const FRICTION: f32 = 1000.0;
const CLIMB_DELAY: f32 = 0.2;
const GRAVITY: f32 = 1500.0;
const TERMINAL_VELOCITY: f32 = 600.0;
const JUMP_SPEED: f32 = 650.0;
const COYOTE_TIME: f32 = 0.1;
const JUMP_BUFFER: f32 = 0.1;

const MANTLE_SPEED: f32 = 200.0;
const MANTLE_TIME: f32 = 0.6;
const MANTLE_PUSH_SPEED: f32 = 180.0;
const MANTLE_PUSH_TIME: f32 = 0.2;

const RUN_FALL_GRACE: f32 = 0.12;
const FALLING_ANIM_DELAY: f32 = 1.;

const PLAYER_SIZE: Vec2 = Vec2::new(49.0, 64.0);

#[derive(Component, Default)]
pub struct Player {
    on_ground: bool,
    wall_timer: f32,
    touching_wall: bool,
    wall_dir: f32,
    climbing: bool,
    climb_timer: f32,
    mantle: f32,
    mantle_push: f32,
    coyote_timer: f32,
    jump_buffer: f32,
    airborne_timer: f32,
}

#[derive(Component, Default)]
pub struct Velocity(pub Vec2);

pub struct PlayerPlugin;
impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup);
        app.add_systems(
            Update,
            (
                update,
                handle_player_input,
                apply_gravity.run_if(check_gravity),
            )
                .chain(),
        );
        app.add_systems(
            Update,
            (
                update_player_animation,
                on_player_anim_state_changed,
                update_animations,
            )
                .chain(),
        );
    }
}
fn check_gravity(player: Single<&Player>) -> bool {
    !player.climbing && player.mantle <= 0.0 && player.mantle_push <= 0.0
}
fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let texture = asset_server.load("sprites/sprite.png");
    let layout = TextureAtlasLayout::from_grid(UVec2::splat(32), 8, 5, None, None);
    let layout = texture_atlas_layouts.add(layout);
    let state = PlayerAnimState::Idle;
    let config = state.config();
    let index = config.first;

    commands.spawn((
        Sprite {
            image: texture.clone(),
            texture_atlas: Some(TextureAtlas { layout, index }),
            ..default()
        },
        state,
        config,
        Transform::from_xyz(500., 2700., 1.).with_scale(Vec3::new(2.0, 2.0, 1.0)),
        Player::default(),
        Velocity::default(),
        Collider::new(PLAYER_SIZE),
    ));
}

fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
    let diff = target - current;
    if diff.abs() <= max_delta {
        target
    } else {
        current + diff.signum() * max_delta
    }
}

fn update_player_animation(
    input: Res<ButtonInput<KeyCode>>,
    query: Single<(&Velocity, &Player, &mut Sprite, &mut PlayerAnimState)>,
) {
    let (vel, player, mut sprite, mut state) = query.into_inner();

    if player.climbing {
        if player.wall_dir == -1.0 {
            sprite.flip_x = true;
        } else if player.wall_dir == 1.0 {
            sprite.flip_x = false;
        }
    } else if vel.0.x < -0.1 {
        sprite.flip_x = true;
    } else if vel.0.x > 0.1 {
        sprite.flip_x = false;
    }

    let pressing_toward_wall = player.wall_dir != 0.0
        && ((player.wall_dir < 0.0 && input.pressed(KeyCode::KeyA))
            || (player.wall_dir > 0.0 && input.pressed(KeyCode::KeyD)));

    let holding_ground_anim =
        !player.on_ground && vel.0.y <= 0.0 && player.airborne_timer < RUN_FALL_GRACE;

    let next_state = if player.climbing {
        if vel.0.y > 0.0 {
            PlayerAnimState::ClimbingUp
        } else if vel.0.y < 0.0 {
            PlayerAnimState::ClimbingDown
        } else {
            PlayerAnimState::Climbing
        }
    } else if !player.on_ground && player.touching_wall && vel.0.y <= 0.0 && pressing_toward_wall {
        PlayerAnimState::SlidingWall
    } else if !player.on_ground && player.airborne_timer >= FALLING_ANIM_DELAY {
        PlayerAnimState::Falling
    } else if !player.on_ground && !holding_ground_anim {
        PlayerAnimState::Jumping
    } else if vel.0.x.abs() > 1.0 {
        PlayerAnimState::Run
    } else {
        PlayerAnimState::Idle
    };

    state.set_if_neq(next_state);
}

pub fn handle_player_input(
    input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    player: Single<(&Collider, &mut Velocity, &mut Player, &mut Transform)>,
    dialogue: Res<Dialogue>,
    cutscene: Res<Cutscene>,
    world: Res<GameWorld>,
) {
    const WALL_REACH: f32 = 6.0;
    const WALL_PROBE_HEIGHT: f32 = 4.0;
    const WALL_PROBE_OFFSETS: [f32; 3] = [-18.0, 0.0, 18.0];

    let (col, mut vel, mut player, tf) = player.into_inner();
    let dt = time.delta_secs().min(1.0 / 20.0);
    let pos = tf.translation.truncate();
    let locked = dialogue.is_active() || cutscene.active();

    let (h, mut v, grab) = if locked {
        (0.0, 0.0, false)
    } else {
        let horizontal = (if input.pressed(KeyCode::KeyD) {
            1.0
        } else {
            0.0
        }) - (if input.pressed(KeyCode::KeyA) {
            1.0
        } else {
            0.0
        });
        let vertical = (if input.pressed(KeyCode::KeyW) {
            1.0
        } else {
            0.0
        }) - (if input.pressed(KeyCode::KeyS) {
            1.0
        } else {
            0.0
        });
        (horizontal, vertical, input.pressed(KeyCode::KeyC))
    };

    let rate = if h == 0.0 { FRICTION } else { ACCELERATION };
    vel.0.x = move_toward(vel.0.x, h * MAX_SPEED, rate * dt);

    if player.on_ground {
        player.coyote_timer = COYOTE_TIME;
        player.airborne_timer = 0.0;
    } else {
        player.coyote_timer = (player.coyote_timer - dt).max(0.0);
        player.airborne_timer += dt;
    }

    if input.just_pressed(KeyCode::Space) && !locked {
        player.jump_buffer = JUMP_BUFFER;
    } else {
        player.jump_buffer = (player.jump_buffer - dt).max(0.0);
    }

    player.wall_timer = (player.wall_timer - dt).max(0.0);
    player.climb_timer = (player.climb_timer - dt).max(0.0);

    let probe_size = Vec2::new(col.size.x, WALL_PROBE_HEIGHT);

    let wall_samples = |dir: IVec2, y_offset: f32| -> usize {
        WALL_PROBE_OFFSETS
            .iter()
            .filter(|&&sample_y| {
                let center = pos + Vec2::new(0.0, y_offset + sample_y);
                world
                    .check_wall(center, probe_size, dir, WALL_REACH)
                    .is_some()
            })
            .count()
    };

    let left_wall = wall_samples(ivec2(-1, 0), 0.0) >= 2;
    let right_wall = wall_samples(ivec2(1, 0), 0.0) >= 2;

    let wall_dir = match (left_wall, right_wall) {
        (true, false) => -1.0,
        (false, true) => 1.0,
        (true, true) if player.climbing => player.wall_dir,
        (true, true) if h != 0.0 => h,
        (true, true) if player.wall_dir != 0.0 => player.wall_dir,
        _ => 0.0,
    };

    let was_climbing = player.climbing;
    player.climbing = grab
        && wall_dir != 0.0
        && player.climb_timer <= 0.0
        && player.mantle <= 0.0
        && player.mantle_push <= 0.0;

    if player.climbing {
        player.wall_dir = wall_dir;
        let wants_up = v > 0.0;

        let wall_above = wall_samples(ivec2(wall_dir as i32, 0), 18.0) >= 2;
        let wall_below = wall_samples(ivec2(wall_dir as i32, 0), -18.0) >= 2;

        if (v > 0.0 && !wall_above) || (v < 0.0 && !wall_below) {
            v = 0.0;
        }
        vel.0.x = if !was_climbing { -wall_dir * 80.0 } else { 0.0 };
        vel.0.y = v * CLIMB_SPEED;

        if wants_up && (h == wall_dir || h == 0.0) && !wall_above {
            player.mantle = MANTLE_TIME;
            player.mantle_push = 0.0;
            player.climbing = false;
            player.climb_timer = CLIMB_DELAY;
        }
    } else if was_climbing {
        vel.0.y = 0.;
    }

    if player.mantle > 0.0 {
        player.mantle = (player.mantle - dt).max(0.0);

        let mantle_wall = wall_samples(ivec2(player.wall_dir as i32, 0), 0.0) >= 1;
        if mantle_wall && player.mantle > 0.0 {
            vel.0.x = 0.0;
            vel.0.y = MANTLE_SPEED;
        } else {
            player.mantle = 0.0;
            player.mantle_push = MANTLE_PUSH_TIME;
        }
    }

    if player.mantle_push > 0.0 {
        player.mantle_push = (player.mantle_push - dt).max(0.0);
        vel.0.x = player.wall_dir * MANTLE_PUSH_SPEED;
        vel.0.y = MANTLE_SPEED;
    }

    if player.jump_buffer > 0.0 {
        if player.coyote_timer > 0.0 {
            vel.0.y = JUMP_SPEED;
            player.jump_buffer = 0.;
            player.coyote_timer = 0.;
            player.on_ground = false;
            player.airborne_timer = 0.0;
            player.climbing = false;
            player.mantle = 0.0;
            player.mantle_push = 0.0;
        } else if player.wall_timer > 0.0 || player.climbing {
            let jump_wall_dir = if wall_dir != 0.0 {
                wall_dir
            } else {
                player.wall_dir
            };

            vel.0.x = -jump_wall_dir * JUMP_SPEED * FRAC_1_SQRT_2;
            vel.0.y = JUMP_SPEED * FRAC_1_SQRT_2;

            player.jump_buffer = 0.0;
            player.wall_timer = 0.0;
            player.climbing = false;
            player.mantle = 0.0;
            player.mantle_push = 0.0;
            player.climb_timer = CLIMB_DELAY;
        }
    }
}

fn apply_gravity(
    input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    player_query: Single<(&mut Velocity, &Player)>,
) {
    let (mut vel, player) = player_query.into_inner();
    let pressing_toward_wall = player.wall_dir != 0.0
        && ((player.wall_dir < 0.0 && input.pressed(KeyCode::KeyA))
            || (player.wall_dir > 0.0 && input.pressed(KeyCode::KeyD)));
    let sliding_wall =
        !player.on_ground && player.touching_wall && vel.0.y <= 0.0 && pressing_toward_wall;

    let mult = if vel.0.y < 0. {
        1.2
    } else if vel.0.y > 0. && !input.pressed(KeyCode::Space) {
        2.5
    } else {
        1.
    };
    let tvel = if sliding_wall {
        -TERMINAL_VELOCITY / 4.
    } else {
        -TERMINAL_VELOCITY
    };
    vel.0.y = (vel.0.y - GRAVITY * mult * time.delta_secs().min(1. / 60.)).max(tvel);
}

// pub fn near_wall(tf: &Transform, solids: &Query<(&Transform, &Collider), Without<Player>>) -> f32 {
//     for dir in [-1., 1.] {
//         let ctf = tf.translation.truncate() + Vec2::new(dir * 10., 0.);
//         for (stf, col) in solids {
//             let spos = stf.translation.truncate();
//             if box_overlaps(ctf, PLAYER_SIZE - Vec2::new(0., 44.), spos, col.size) {
//                 return dir;
//             }
//         }
//     }
//     0.
// }

pub fn update(player: Single<(&mut Player, &Collider)>) {
    let (mut player, col) = player.into_inner();
    player.on_ground = col.on_ground;
    player.touching_wall = col.wall != 0.0;

    // remember the last wall seen, for wall jumps after leaving contact
    if player.touching_wall {
        player.wall_dir = col.wall;
        player.wall_timer = 0.2;
    }
}
// fn check_slope(vel: &Velocity, tr_a: Vec2, tr_b: Vec2, tf_b: Vec2) -> Option<f32> {
//     for dy in 1..MAX_SLOPE {
//         let check_pos = tr_a + Vec2::new(0., dy as f32);
//         if box_overlaps(check_pos, PLAYER_SIZE, tr_b, tf_b) {}
//     }
//     None
// }
// pub fn move_and_collide(
//     time: Res<Time>,
//     player: Single<(&mut Velocity, &mut Player, &mut Transform)>,
//     solids: Query<(&Transform, &Collider), Without<Player>>,
// ) {
//     let (mut vel, mut player, mut tf) = player.into_inner();
//     let dt = time.delta_secs();

//     player.touching_wall = false;
//     tf.translation.x += vel.0.x * dt;
//     for (stf, col) in &solids {
//         let spos = stf.translation.truncate();
//         if box_overlaps(tf.translation.truncate(), PLAYER_SIZE, spos, col.0) {
//             let dir = vel.0.x.signum();
//             if vel.0.x > 0. {
//                 tf.translation.x = spos.x - col.size.x / 2. - PLAYER_SIZE.x / 2.;
//             } else if vel.0.x < 0. {
//                 tf.translation.x = spos.x + col.size.x / 2. + PLAYER_SIZE.x / 2.;
//             }
//             if vel.0.x != 0. {
//                 player.touching_wall = true;
//                 player.wall_dir = dir;
//                 player.wall_timer = 0.2;
//             }
//             vel.0.x = 0.;
//         }
//     }
//     tf.translation.y += vel.0.y * dt;
//     player.on_ground = false;
//     for (stf, col) in &solids {
//         let spos = stf.translation.truncate();
//         if box_overlaps(tf.translation.truncate(), PLAYER_SIZE, spos, col.0) {
//             if vel.0.y < 0. {
//                 tf.translation.y = spos.y + col.0.y / 2. + PLAYER_SIZE.y / 2.;
//                 player.on_ground = true;
//             } else if vel.0.y > 0. {
//                 tf.translation.y = spos.y - col.0.y / 2. - PLAYER_SIZE.y / 2.;
//             }
//             vel.0.y = 0.;
//         }
//     }
// }
#[derive(Component)]
struct AnimationConfig {
    first: usize,
    last: usize,
    timer: Timer,
    looping: bool,
    backwards: bool,
    paused: bool,
}

impl AnimationConfig {
    fn new(
        first: usize,
        last: usize,
        fps: u8,
        looping: bool,
        backwards: bool,
        paused: bool,
    ) -> Self {
        Self {
            first: first,
            last: last,
            timer: Self::timer_from_fps(fps),
            looping,
            backwards,
            paused,
        }
    }

    fn timer_from_fps(fps: u8) -> Timer {
        Timer::new(
            Duration::from_secs_f32(1.0 / (fps as f32)),
            TimerMode::Repeating,
        )
    }
}
#[derive(Component, PartialEq, Eq, Clone, Copy, Debug, Default)]
enum PlayerAnimState {
    #[default]
    Idle,
    Run,
    Jumping,
    Falling,
    SlidingWall,
    Climbing,
    ClimbingUp,
    ClimbingDown,
}
impl PlayerAnimState {
    fn config(&self) -> AnimationConfig {
        match self {
            PlayerAnimState::Idle => AnimationConfig::new(0, 7, 8, true, false, false),
            PlayerAnimState::Run => AnimationConfig::new(8, 15, 12, true, false, false),
            PlayerAnimState::Jumping => AnimationConfig::new(16, 16, 1, true, false, true),
            PlayerAnimState::Falling => AnimationConfig::new(16, 23, 8, true, false, false),
            PlayerAnimState::ClimbingUp => AnimationConfig::new(24, 31, 8, true, false, false),
            PlayerAnimState::ClimbingDown => AnimationConfig::new(24, 31, 8, true, true, false),
            PlayerAnimState::Climbing => AnimationConfig::new(24, 31, 1, true, false, true),
            PlayerAnimState::SlidingWall => AnimationConfig::new(32, 32, 1, true, false, false),
        }
    }
}
fn on_player_anim_state_changed(
    query: Single<(&PlayerAnimState, &mut AnimationConfig, &mut Sprite), Changed<PlayerAnimState>>,
) {
    let (state, mut config, mut sprite) = query.into_inner();
    *config = state.config();
    if let Some(atlas) = &mut sprite.texture_atlas
        && !(config.first..=config.last).contains(&atlas.index)
    {
        atlas.index = config.first
    }
}

fn update_animations(time: Res<Time>, query: Query<(&mut AnimationConfig, &mut Sprite)>) {
    for (mut config, mut sprite) in query {
        if config.paused {
            continue;
        }
        config.timer.tick(time.delta());
        if config.timer.just_finished()
            && let Some(atlas) = &mut sprite.texture_atlas
        {
            if !config.backwards {
                if atlas.index == config.last {
                    if config.looping {
                        atlas.index = config.first
                    }
                } else {
                    atlas.index += 1;
                }
            } else {
                if atlas.index == config.first {
                    if config.looping {
                        atlas.index = config.last
                    }
                } else {
                    atlas.index -= 1;
                }
            }
        }
    }
}
