//! The day outside as the city sees it, in the measures of the stations.
use glam::{Vec3, vec3};

/// What the city's own lighting says about this moment. Directions have x east, y north, z up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct City {
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// Light of the sky and of the ground on open surfaces, and of the sun (at night the moon).
    pub sky: Vec3,
    pub ground: Vec3,
    pub sun: Vec3,
    pub to_sun: Vec3,
    pub exposure: f32,
    pub dark: f32,
    /// How much of a view 150 m away the fog takes.
    pub haze: f32,
    /// The grade over the finished picture: shadows, lights, saturation, contrast.
    pub shadow: Vec3,
    pub light: Vec3,
    pub sat: f32,
    pub contrast: f32,
    pub glow: bool,
    /// Water and snow lying on the street, 0 to 1.
    pub wet: f32,
    pub snow: f32,
}
impl Default for City {
    /// A clear noon in June.
    fn default() -> Self {
        Self {
            zenith: vec3(0.085, 0.158, 0.354), horizon: vec3(0.372, 0.526, 0.742),
            sky: vec3(0.691, 0.844, 1.205), ground: vec3(0.335, 0.286, 0.196), sun: vec3(3.114, 2.791, 2.228),
            to_sun: vec3(0.35, -0.42, 0.84).normalize(), exposure: 0.9, dark: 0., haze: 0.,
            shadow: vec3(0.98, 1., 1.029), light: vec3(1.016, 1., 0.984), sat: 1.02, contrast: 0.09, glow: true, wet: 0., snow: 0.,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub city: City,
    /// Falls through an opening onto what sees nothing but sky.
    pub share: Vec3,
    /// Exposure of an eye used to the street.
    pub street: f32,
    /// From the city's light to the station's, whose lamps are measured by an eye indoors.
    pub scale: f32,
}
impl Default for Day {
    fn default() -> Self {
        Self::new(City::default())
    }
}
impl Day {
    pub fn new(city: City) -> Self {
        // The street's picture and the station's meet at this exposure.
        let eye = 0.17f32 * (0.95f32 / 0.17).powf(city.dark.clamp(0., 1.));
        let exposure = if city.exposure > 0. { city.exposure } else { 0.9 };
        let scale = 0.72 / eye;
        // What the sun adds has been round the houses and the paving first.
        let round = city.sun.lerp(Vec3::splat(city.sun.dot(vec3(0.2126, 0.7152, 0.0722))), 0.6);
        Self { share: (city.sky * 0.6 + round * 0.1) * scale, street: eye * (exposure / 0.9).clamp(0.6, 1.8), scale, city }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_at_the_exit_keeps_the_brightness_of_the_street() {
        let noon = Day::default();
        assert!((noon.share - vec3(3.1, 3.3, 4.)).abs().max_element() < 0.2, "{:?}", noon.share);
        let night = Day::new(City { sky: vec3(0.028, 0.043, 0.106), sun: vec3(0.128, 0.178, 0.321), exposure: 1.07, dark: 1., ..Default::default() });
        assert!(night.share.max_element() < 0.1 && night.street > 0.9);
        // The same share of the city's light reaches the screen by day and by night.
        for d in [noon, night] {
            let seen = d.share * d.street / (d.city.exposure * (d.city.sky * 0.6 + d.city.sun * 0.1));
            assert!((seen.y - 0.8).abs() < 0.03, "{seen:?}");
        }
    }
}
