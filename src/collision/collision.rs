use bevy::prelude::*;

use crate::collision::aabb::move_and_collide;

pub struct CollisionPlugin;
impl Plugin for CollisionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, move_and_collide);
    }
}
