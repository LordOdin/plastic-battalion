pub mod math;
pub mod mesh;
pub mod tape;

/// Shared between baked cargo and the delivery animation. Units are centimetres.
pub mod bricks {
    use crate::math::{Vec3, vec3};
    pub const PITCH: f32 = 0.8715;
    pub const PLATE: f32 = PITCH * 0.4;
    pub const BED: Vec3 = vec3(0., 1.25, -1.40);
}
