use std::time::Duration;

use bevy::{prelude::*, time::common_conditions::on_timer};

use crate::{
    objects::interactable::spawn_map_objects,
    ui::{cutscene::Step, dialogue::Line},
    world::{
        chunk::{self, GameWorld},
        tilemap::load_map_objects,
    },
};

const PLAYER_FACE: &str = "portraits/player.png";
const NPC_FACE: &str = "portraits/box.png";

pub struct WorldPlugin;
impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (setup, chunk::setup, chunk::auto_save).chain())
            .init_resource::<GameWorld>()
            .add_systems(Update, chunk::sync_chunks_system)
            .add_systems(
                Update,
                chunk::auto_save.run_if(on_timer(Duration::from_mins(1))),
            );
    }
}
fn setup(mut commands: Commands) {
    if let Some(map_obj) = load_map_objects("assets/maps/test.tmx").ok() {
        spawn_map_objects(&mut commands, map_obj);
    };
}

pub fn cutscene_steps_from_id(id: &str, pos: Vec2) -> Vec<Step> {
    match id {
        "guide_walk" => vec![
            Step::Say(vec![
                Line::line(
                    "NPC".to_string(),
                    NPC_FACE.to_string(),
                    "You're very good at platformers, wow".to_string(),
                ),
                Line::line(
                    "NPC".to_string(),
                    NPC_FACE.to_string(),
                    "Come, there is something I need to show you.".to_string(),
                ),
            ]),
            Step::Walk {
                actor: "npc",
                x: pos.x + 320.,
                speed: 100.,
            },
            Step::Wait(0.5),
            Step::Say(vec![Line::line(
                "NPC".to_string(),
                NPC_FACE.to_string(),
                "Follow me".to_string(),
            )]),
        ],
        "end_zone" => vec![
            Step::Fade { to: 1., secs: 1.0 },
            Step::ShowImage("cutscenes/end.png"),
            Step::Fade { to: 0., secs: 1.0 },
            Step::Wait(1.5),
            Step::Say(vec![Line::line(
                "npc".to_string(),
                NPC_FACE.to_string(),
                "There's nothing more to show!".to_string(),
            )]),
            Step::Fade { to: 1., secs: 1.0 },
            Step::HideImage,
            Step::Say(vec![Line::line(
                "Player".to_string(),
                PLAYER_FACE.to_string(),
                "To be continued i guess".to_string(),
            )]),
            Step::Fade { to: 0., secs: 1.0 },
        ],
        "start_zone" => vec![
            Step::Fade { to: 1., secs: 0.0 },
            Step::ShowImage("cutscenes/1.png"),
            Step::Fade { to: 0., secs: 1.0 },
            Step::Wait(1.5),
            Step::Say(vec![Line::line(
                "Player".to_string(),
                PLAYER_FACE.to_string(),
                "That was a long ride".to_string(),
            )]),
            Step::Say(vec![Line::line(
                "Player".to_string(),
                PLAYER_FACE.to_string(),
                "I will follow the road i guess".to_string(),
            )]),
            Step::Say(vec![Line::line(
                "Player".to_string(),
                PLAYER_FACE.to_string(),
                "I know that there's no road, but please ignore it :3".to_string(),
            )]),
            Step::Fade { to: 1., secs: 1.0 },
            Step::HideImage,
            Step::ShowImage("cutscenes/2.png"),
            Step::Fade { to: 0., secs: 1.0 },
            Step::Wait(1.5),
            Step::Say(vec![Line::line(
                "Player".to_string(),
                PLAYER_FACE.to_string(),
                "That's a big forest".to_string(),
            )]),
            Step::Wait(1.5),
            Step::Fade { to: 1., secs: 1.0 },
            Step::Wait(1.5),
            Step::HideImage,
            Step::Fade { to: 0., secs: 1.0 },
        ],
        _ => vec![],
    }
}
// fn solid(commands: &mut Commands, pos: Vec2, size: Vec2, color: Color) {
//     commands.spawn((
//         Sprite::from_color(color, size),
//         Transform::from_translation(pos.extend(0.)),
//         Collider::new(size),
//     ));
// }

// fn spawn_world(mut commands: Commands) {
//     let ground = Color::srgb(0.30, 0.55, 0.25);
//     let stone = Color::srgb(0.45, 0.42, 0.40);
//     solid(
//         &mut commands,
//         Vec2::new(400., -200.),
//         Vec2::new(2400., 40.),
//         ground,
//     );
//     solid(
//         &mut commands,
//         Vec2::new(-815., 0.),
//         Vec2::new(30., 400.),
//         stone,
//     );
//     solid(
//         &mut commands,
//         Vec2::new(1615., 0.),
//         Vec2::new(30., 400.),
//         stone,
//     );
//     solid(
//         &mut commands,
//         Vec2::new(300., -160.),
//         Vec2::new(100., 40.),
//         stone,
//     );
//     solid(
//         &mut commands,
//         Vec2::new(520., -90.),
//         Vec2::new(160., 20.),
//         stone,
//     );
//     solid(
//         &mut commands,
//         Vec2::new(760., -10.),
//         Vec2::new(160., 20.),
//         stone,
//     );
//     solid(
//         &mut commands,
//         Vec2::new(980., -100.),
//         Vec2::new(30., 160.),
//         stone,
//     );
//     solid(
//         &mut commands,
//         Vec2::new(1350., -160.),
//         Vec2::new(500., 40.),
//         ground,
//     );
//     commands.spawn((
//         CutsceneActor("author".to_string()),
//         Sprite::from_color(Color::srgb(0.9, 0.8, 0.2), Vec2::new(32., 48.)),
//         Transform::from_xyz(-250., -156., 0.),
//         Interactable { range: 70. },
//         Talk::from_speaker(
//             "Game author",
//             AUTHOR_FACE,
//             &[
//                 "Hey, you. You're finally awake.",
//                 "A and D to move, Space to jump. ",
//                 "You can also wall jump",
//                 "As you can see stuff is not really finished up here, but it will change, i promise",
//             ],
//         ),
//     ));

//     commands.spawn((
//         CutsceneActor("npc".to_string()),
//         Sprite::from_color(Color::srgb(0.7, 0.4, 0.8), Vec2::new(32., 56.)),
//         Transform::from_xyz(1300., -112., 0.),
//     ));

//     commands.spawn((
//         Transform::from_xyz(1180., -100., 0.),
//         CutsceneZone {
//             size: Vec2::new(80., 240.),
//             steps: vec![
//                 Step::Say(vec![
//                     Line::line("NPC", NPC_FACE, "You're very good at platformers, wow"),
//                     Line::line(
//                         "NPC",
//                         NPC_FACE,
//                         "Come, there is something I need to show you.",
//                     ),
//                 ]),
//                 Step::Walk {
//                     actor: "npc",
//                     x: 1500.,
//                     speed: 100.,
//                 },
//                 Step::Wait(0.5),
//                 Step::Say(vec![Line::line("NPC", NPC_FACE, "Follow me")]),
//                 Step::Run(spawn_zone),
//             ],
//         },
//     ));
// }
// fn spawn_zone(commands: &mut Commands) {
//     commands.spawn((
//         Transform::from_translation((Vec2::new(1180., -100.) + Vec2::new(230., 12.)).extend(0.)),
//         CutsceneZone {
//             size: Vec2::new(80., 240.),
//             steps: vec![
//                 Step::Fade { to: 1., secs: 1.0 },
//                 Step::ShowImage("cutscenes/end.png"),
//                 Step::Fade { to: 0., secs: 1.0 },
//                 Step::Wait(1.5),
//                 Step::Say(vec![Line::line(
//                     "npc",
//                     NPC_FACE,
//                     "There's nothing more to show!",
//                 )]),
//                 Step::Fade { to: 1., secs: 1.0 },
//                 Step::HideImage,
//                 Step::Say(vec![Line::line(
//                     "Player",
//                     PLAYER_FACE,
//                     "To be continued i guess",
//                 )]),
//                 Step::Fade { to: 0., secs: 1.0 },
//             ],
//         },
//     ));
// }
// fn start_intro(mut start: MessageWriter<StartCutscene>) {
//     start.write(StartCutscene(vec![
//         Step::Fade { to: 1., secs: 0.01 },
//         Step::ShowImage("cutscenes/intro.png"),
//         Step::Fade { to: 0., secs: 1.0 },
//         Step::Wait(1.5),
//         Step::Say(vec![Line::line("Player", PLAYER_FACE, "Bark")]),
//         Step::Say(vec![Line::line("Player", PLAYER_FACE, "Where... am I?")]),
//         Step::Fade { to: 1., secs: 1.0 },
//         Step::HideImage,
//         Step::Fade { to: 0., secs: 1.0 },
//         Step::Say(vec![Line::line(
//             "Player",
//             PLAYER_FACE,
//             "I should look around. Maybe someone nearby can help.",
//         )]),
//     ]));
// }
// fn tutotial() {}
