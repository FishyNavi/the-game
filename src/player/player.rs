use bevy::prelude::*;
use std::{f32::consts::FRAC_1_SQRT_2, time::Duration};

use crate::collision::aabb::Collider;
use crate::ui::cutscene::Cutscene;
use crate::ui::dialogue::Dialogue;
use crate::world::chunk::GameWorld;

const MAX_SPEED: f32 = 300.0;
const ACCELERATION: f32 = 1500.0;
const FRICTION: f32 = 1000.0;
const GRAVITY: f32 = 1500.0;
const TERMINAL_VELOCITY: f32 = 600.0;
const JUMP_SPEED: f32 = 650.0;
const COYOTE_TIME: f32 = 0.1;
const JUMP_BUFFER: f32 = 0.1;
const MAX_DT: f32 = 1.0 / 20.0;

const WALL_COYOTE: f32 = 0.2;
const WALL_REACH: f32 = 6.0; // Probe depth
const WALL_PROBE_HEIGHT: f32 = 4.0;
const WALL_PROBE_OFFSETS: [f32; 3] = [-18.0, 0.0, 18.0];
const WALL_END_CHECK: f32 = 18.0; // Used to check walls below and above
const CLIMB_SPEED: f32 = 100.0;
const CLIMB_DELAY: f32 = 0.2;
const GRAB_NUDGE: f32 = 80.0;
const MANTLE_SPEED: f32 = 200.0; // Y speed
const MANTLE_TIME: f32 = 0.6;
const MANTLE_PUSH_SPEED: f32 = 180.0; // X speed
const MANTLE_PUSH_TIME: f32 = 0.2;

const RUN_FALL_GRACE: f32 = 0.12; // Small delay before changing the animation

const PLAYER_SIZE: Vec2 = Vec2::new(49.0, 64.0);

// -----------------------------------
// ###     Rewrite counter: 3      ###
// -----------------------------------

#[derive(Component, Default)]
pub struct Player {
    state: PlayerState, // "State of truth"
    prev_state: PlayerState,
    timers: PlayerTimers,

    // Surrounding stuff
    near_wall: f32,
    last_wall: f32,
    wall_above: bool,
    wall_below: bool,
    wall_hits: usize,
}

impl Player {
    fn pressing_wall(&self, h: f32) -> bool {
        self.near_wall != 0.0 && h == self.near_wall
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum PlayerState {
    #[default]
    Idle,
    Walking,
    Jumping,
    Falling,
    SlidingWall,
    StartedClimbing,
    Climbing,
    Mantling,
}

impl PlayerState {
    // Small helper because it's used quite a a bit
    fn climbing(self) -> bool {
        matches!(self, PlayerState::StartedClimbing | PlayerState::Climbing)
    }
}

#[derive(Default)]
struct PlayerTimers {
    coyote: f32,
    jump_buffer: f32,
    wall_grace: f32,
    climb_lock: f32,
    airborne: f32,
    mantle: f32,
}

#[derive(Resource, Default)]
struct Controls {
    h: f32,
    v: f32,
    grab: bool,
    jump: bool,
    jump_held: bool,
}

#[derive(Component, Default)]
pub struct Velocity(pub Vec2);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerSet;

pub struct PlayerPlugin;
impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controls>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    handle_input,
                    check_surroundings,
                    tick_timers,
                    update_player_state,
                    move_horizontal,
                    climb,
                    mantle,
                    jump,
                    apply_gravity.run_if(check_gravity),
                )
                    .chain()
                    .in_set(PlayerSet),
            )
            .add_systems(
                Update,
                (
                    update_player_animation,
                    on_player_anim_state_changed,
                    update_animations,
                )
                    .chain()
                    .after(PlayerSet),
            );
    }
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

fn axis(input: &ButtonInput<KeyCode>, negative: KeyCode, positive: KeyCode) -> f32 {
    f32::from(input.pressed(positive)) - f32::from(input.pressed(negative))
}

fn handle_input(
    input: Res<ButtonInput<KeyCode>>,
    dialogue: Res<Dialogue>,
    cutscene: Res<Cutscene>,
    mut controls: ResMut<Controls>,
) {
    *controls = if dialogue.is_active() || cutscene.active() {
        Controls::default()
    } else {
        Controls {
            h: axis(&input, KeyCode::KeyA, KeyCode::KeyD),
            v: axis(&input, KeyCode::KeyS, KeyCode::KeyW),
            grab: input.pressed(KeyCode::KeyC),
            jump: input.just_pressed(KeyCode::Space),
            jump_held: input.pressed(KeyCode::Space),
        }
    };
}

fn check_surroundings(
    controls: Res<Controls>,
    world: Res<GameWorld>,
    player: Single<(&Collider, &Transform, &mut Player)>,
) {
    let (col, tf, mut player) = player.into_inner();
    let pos = tf.translation.truncate();
    let probe_size = Vec2::new(col.size.x, WALL_PROBE_HEIGHT);

    // Probe by offsetting the player up and down
    let hits = |side: f32, dy: f32| -> usize {
        WALL_PROBE_OFFSETS
            .iter()
            .filter(|&&oy| {
                let center = pos + Vec2::new(0.0, dy + oy);
                world
                    .check_wall(center, probe_size, ivec2(side as i32, 0), WALL_REACH)
                    .is_some()
            })
            .count()
    };

    let left = hits(-1.0, 0.0);
    let right = hits(1.0, 0.0);

    // >=2 tells if there's actually a wall and not small pixel ledge
    player.near_wall = match (left >= 2, right >= 2) {
        (true, false) => -1.0,
        (false, true) => 1.0,
        (true, true) if player.state.climbing() => player.last_wall, // Keep
        (true, true) if controls.h != 0.0 => controls.h, // Set to the way the player is going
        (true, true) => player.last_wall,                // Keep
        _ => 0.0,
    };
    if player.near_wall != 0.0 {
        player.last_wall = player.near_wall;
    }

    // Used in mantle
    player.wall_hits = match player.last_wall {
        w if w < 0.0 => left,
        w if w > 0.0 => right,
        _ => 0,
    };

    let side = player.near_wall;
    player.wall_above = side != 0.0 && hits(side, WALL_END_CHECK) >= 2;
    player.wall_below = side != 0.0 && hits(side, -WALL_END_CHECK) >= 2;
}

fn tick_timers(time: Res<Time>, controls: Res<Controls>, player: Single<(&Collider, &mut Player)>) {
    let (col, mut player) = player.into_inner();
    let dt = time.delta_secs().min(MAX_DT);
    let pressing_wall = player.pressing_wall(controls.h);
    let t = &mut player.timers;

    if col.on_ground {
        t.coyote = COYOTE_TIME;
        t.airborne = 0.0;
    } else {
        t.coyote = (t.coyote - dt).max(0.0);
        t.airborne += dt;
    }
    t.jump_buffer = if controls.jump {
        JUMP_BUFFER
    } else {
        (t.jump_buffer - dt).max(0.0)
    };
    t.wall_grace = if pressing_wall {
        WALL_COYOTE
    } else {
        (t.wall_grace - dt).max(0.0)
    };
    t.climb_lock = (t.climb_lock - dt).max(0.0);
    t.mantle = (t.mantle - dt).max(0.0);
}

// Update the truth state of the player
fn update_player_state(controls: Res<Controls>, data: Single<(&Collider, &Velocity, &mut Player)>) {
    let (col, vel, mut player) = data.into_inner();
    let (h, v) = (controls.h, controls.v);

    let was_climbing = player.state.climbing();
    player.prev_state = player.state;

    let wants_climb = controls.grab
        && player.near_wall != 0.0
        && player.timers.climb_lock <= 0.0
        && player.timers.mantle <= 0.0;

    // Start mantle if the player holds toward the wall
    if wants_climb && v > 0.0 && !player.wall_above && (h == player.near_wall) {
        player.timers.mantle = MANTLE_TIME;
    } else if h == 0. {
        // Jump vertically
    }

    let airborne = !col.on_ground;
    let falling = vel.0.y <= -100.0; // Small treshhold so its always false when on ground
    player.state = if player.timers.mantle > 0.0 {
        PlayerState::Mantling
    } else if wants_climb {
        if was_climbing {
            PlayerState::Climbing
        } else {
            PlayerState::StartedClimbing
        }
    } else if airborne && falling && player.pressing_wall(h) {
        PlayerState::SlidingWall
    } else if airborne && falling && player.timers.airborne > RUN_FALL_GRACE {
        PlayerState::Falling
    } else if airborne && player.timers.airborne > RUN_FALL_GRACE {
        PlayerState::Jumping
    } else if vel.0.x.abs() > 1.0 && !player.pressing_wall(h) {
        PlayerState::Walking
    } else {
        PlayerState::Idle
    };
}

fn move_horizontal(
    time: Res<Time>,
    controls: Res<Controls>,
    mut vel: Single<&mut Velocity, With<Player>>,
) {
    let dt = time.delta_secs().min(MAX_DT);
    let rate = if controls.h == 0.0 {
        FRICTION
    } else {
        ACCELERATION
    };
    vel.0.x = move_toward(vel.0.x, controls.h * MAX_SPEED, rate * dt);
}

fn climb(controls: Res<Controls>, player: Single<(&Player, &mut Velocity)>) {
    let (player, mut vel) = player.into_inner();

    if player.state.climbing() {
        let blocked =
            (controls.v > 0.0 && !player.wall_above) || (controls.v < 0.0 && !player.wall_below);
        vel.0.x = if player.state == PlayerState::StartedClimbing {
            player.near_wall * GRAB_NUDGE // Push player so he doesn't climb air
        } else {
            0.0
        };
        vel.0.y = if blocked {
            0.0
        } else {
            controls.v * CLIMB_SPEED
        };
    }
}

fn mantle(player: Single<(&mut Player, &mut Velocity)>) {
    let (mut player, mut vel) = player.into_inner();
    if player.timers.mantle <= 0.0 {
        return;
    }
    vel.0.y = MANTLE_SPEED;
    if player.wall_hits >= 1 {
        // Don't push when near wall
        vel.0.x = 0.0;
    } else {
        vel.0.x = player.last_wall * MANTLE_PUSH_SPEED;
        player.timers.mantle = player.timers.mantle.min(MANTLE_PUSH_TIME); // Push on x only for some time so its more consistent
    }
}

fn jump(player: Single<(&mut Player, &mut Velocity)>, controls: Res<Controls>) {
    let (mut player, mut vel) = player.into_inner();
    if player.timers.jump_buffer <= 0.0 {
        return;
    }

    if player.timers.coyote > 0.0 {
        vel.0.y = JUMP_SPEED;
        player.timers.coyote = 0.0;
        player.timers.airborne = 0.0;
    } else if player.timers.wall_grace > 0.0 || player.state.climbing() {
        if controls.h == 0. {
            vel.0.y = JUMP_SPEED;
        } else {
            vel.0.x = -player.last_wall * JUMP_SPEED * FRAC_1_SQRT_2;
            vel.0.y = JUMP_SPEED * FRAC_1_SQRT_2;
        }
        player.timers.wall_grace = 0.0;
    } else {
        return;
    }

    player.timers.climb_lock = CLIMB_DELAY; // Set it outside the if, so it also sets when jumping from ground
    player.timers.jump_buffer = 0.0;
    player.timers.mantle = 0.0;
}

fn check_gravity(player: Single<&Player>) -> bool {
    !(player.state.climbing() || player.state == PlayerState::Mantling)
}

fn apply_gravity(
    controls: Res<Controls>,
    time: Res<Time>,
    player_query: Single<(&mut Velocity, &Player)>,
) {
    let (mut vel, player) = player_query.into_inner();

    // Why make it complicated?
    let mult = if vel.0.y > 0.0 && !controls.jump_held {
        1.5
    } else {
        1.
    };
    let tvel = if player.state == PlayerState::SlidingWall {
        TERMINAL_VELOCITY / 4.
    } else {
        TERMINAL_VELOCITY
    };
    vel.0.y = (vel.0.y - GRAVITY * mult * time.delta_secs().min(1.0 / 60.0)).max(-tvel);
}

fn anim_for(state: PlayerState, vel_y: f32) -> PlayerAnimState {
    match state {
        PlayerState::Idle => PlayerAnimState::Idle,
        PlayerState::Walking => PlayerAnimState::Run,
        PlayerState::Jumping => PlayerAnimState::Jumping,
        PlayerState::Falling => PlayerAnimState::Falling,
        PlayerState::SlidingWall => PlayerAnimState::SlidingWall,
        PlayerState::StartedClimbing | PlayerState::Climbing | PlayerState::Mantling => {
            if vel_y > 0.0 {
                PlayerAnimState::ClimbingUp
            } else if vel_y < 0.0 {
                PlayerAnimState::ClimbingDown
            } else {
                PlayerAnimState::Climbing
            }
        }
    }
}

fn update_player_animation(query: Single<(&Velocity, &Player, &mut Sprite, &mut PlayerAnimState)>) {
    let (vel, player, mut sprite, mut anim) = query.into_inner();
    let facing = if player.state.climbing() || player.state == PlayerState::Mantling {
        player.last_wall
    } else {
        vel.0.x
    };
    if facing < -0.1 {
        sprite.flip_x = true;
    } else if facing > 0.1 {
        sprite.flip_x = false;
    }

    anim.set_if_neq(anim_for(player.state, vel.0.y));
}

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
    // TODO: Get rid of those bools
    fn new(
        first: usize,
        last: usize,
        fps: u8,
        looping: bool,
        backwards: bool,
        paused: bool,
    ) -> Self {
        Self {
            first,
            last,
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
            } else if atlas.index == config.first {
                if config.looping {
                    atlas.index = config.last
                }
            } else {
                atlas.index -= 1;
            }
        }
    }
}
