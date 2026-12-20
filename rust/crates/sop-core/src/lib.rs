//! Shared coordinates. Keep map/simulation arithmetic double precision until extraction.
pub mod ambulance;
pub mod ambulance_mission;
pub mod fire_mission;
pub mod bike_share;
pub mod birds;
pub mod crash_camera;
pub mod boarding;
pub mod boats;
pub mod brigade;
pub mod buses;
pub mod camera;
pub mod cannon;
pub mod city_identity;
pub mod clock;
pub mod cpu_lease;
pub mod damage;
pub mod driving;
pub mod fetch_mission;
pub mod ferries;
pub mod fire;
pub mod flight;
pub mod follow_camera;
pub mod foot_courier;
pub mod footfall;
pub mod funicular;
pub mod health;
pub mod helicopter;
pub mod interaction;
pub mod lane_assist;
pub mod indicators;
pub mod money;
pub mod mission_car;
pub mod metro_trip;
pub mod rail_ride;
pub mod network;
pub mod physical;
pub mod play;
pub mod player;
pub mod presentation;
pub mod pricing;
pub mod random;
pub mod rollover;
pub mod river;
pub mod routing;
pub mod season;
pub mod signals;
pub mod street_names;
pub mod support;
pub mod source_cutaway;
pub mod taxi_mission;
pub mod tram_mission;
pub mod timetables;
pub mod tour_mission;
pub mod traffic;
pub mod tree_escape;
pub mod two_wheel;
pub mod vehicle;
pub mod weather;
pub mod wreck_mission;
pub fn render_position(east: f64, north: f64, height: f64) -> [f32; 3] {
    [east as f32, height as f32, -north as f32]
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: [f64; 3],
    pub target: [f64; 3],
    pub up: [f64; 3],
    pub fov: f64,
    pub near: f64,
}
impl Camera {
    /// main.ts PerspectiveCamera. Reflections copy the same projection.
    pub const FAR: f64 = 6000.;
    /// Actual renderer projection/view, shared by Camera80 and atmosphere rays.
    /// Keep aspect's existing f32 rounding and the existing finite far policy.
    pub fn matrices(self, aspect: f32) -> (glam::DMat4, glam::DMat4) {
        let view = glam::DMat4::look_at_rh(self.eye.into(), self.target.into(), self.up.into());
        let projection =
            glam::DMat4::perspective_rh(self.fov.to_radians(), aspect as f64, self.near, Self::FAR);
        (projection, view)
    }
    pub fn matrix(self, aspect: f32) -> [[f32; 4]; 4] {
        let (projection, view) = self.matrices(aspect);
        (projection * view).as_mat4().to_cols_array_2d()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn axes() {
        assert_eq!(super::render_position(12.5, 8.0, 6.0), [12.5, 6.0, -8.0]);
    }
}
pub mod crowd;
pub mod person_contact;
pub mod satnav;

pub mod pistol;
pub mod police;
pub mod arrest;

pub mod inspector;

pub mod trams;

pub mod refuse;
pub mod walk_geometry;
