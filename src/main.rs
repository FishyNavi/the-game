use bevy::prelude::*;
pub mod camera;
pub mod collision;
pub mod objects;
pub mod player;
pub mod ui;
pub mod world;

use crate::camera::camera::CameraPlugin;
use crate::collision::collision::CollisionPlugin;
use crate::objects::interactable::InteractionPlugin;
use crate::player::player::PlayerPlugin;
use crate::ui::cutscene::CutscenePlugin;
use crate::ui::dialogue::DialoguePlugin;
use crate::world::world::WorldPlugin;

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins.set(ImagePlugin::default_nearest()),
        PlayerPlugin,
        InteractionPlugin,
        DialoguePlugin,
        CutscenePlugin,
        CameraPlugin,
        WorldPlugin,
        CollisionPlugin,
    ));
    app.run();
}
