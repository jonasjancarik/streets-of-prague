//! The preview keeps the reference sky in dry weather and from overhead.
use super::{SourceAtmosphereInput, SourceSkyFrame, before_curve, color, mix, srgb, step};
use std::sync::OnceLock;

pub(crate) fn enabled() -> bool {
    static SKYLINE: OnceLock<bool> = OnceLock::new();
    *SKYLINE.get_or_init(|| std::env::var("SOP_SKYLINE_HAZE").as_deref() == Ok("1"))
}

/// Under low rain clouds the city lights up the horizon and the underside of
/// the clouds. Use the same colour for the fog at the end of the street.
/// These are display colours estimated from the Mělnická reference.
pub(super) fn low_clouds(input: SourceAtmosphereInput, frame: &mut SourceSkyFrame) {
    if !input.lighting.street || !input.show_dome {
        return;
    }
    let weather = input.lighting.weather;
    let light = &mut frame.lighting;
    let t = step(input.rain.max(input.storm), 0.1, 0.85)
        * step(weather.cloud, 0.4, 0.95)
        * light.night
        * (1. - weather.flash.clamp(0., 1.));
    if t <= 0. {
        return;
    }

    let sky = &mut frame.atmosphere;
    let horizon = color(0x41321b);
    let tint = |old, rgb| mix(old, before_curve(rgb, light.exposure), t);
    sky.dome.horizon = tint(sky.dome.horizon, horizon);
    sky.dome.zenith = tint(sky.dome.zenith, color(0x171618));
    sky.dome.cloud_base = tint(sky.dome.cloud_base, color(0x2d2512));
    sky.dome.cloud_lit = tint(sky.dome.cloud_lit, color(0x46371c));
    sky.fog.color = sky.dome.horizon;
    sky.haze = mix(sky.haze, horizon.map(srgb), t);
    sky.tint = sky.haze.map(|v| v * (1.1 - 0.3 * light.night));
    sky.plain_background = sky.haze;

    // Indirect fill only. Rain softens the moonlit blue on upper floors.
    // Leave the dark ground and the direct lighting of each shop intact.
    for (i, fill) in [0.19, 0.12, 0.024].into_iter().enumerate() {
        light.hemi_sky[i] += fill * t;
        light.sky_ref[i] += fill * t * 0.012;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput};

    #[test]
    fn wet_street_lights_the_clouds_but_leaves_the_sun_and_road_alone() {
        let input = SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: 22. * 3600.,
                day_of_year: 339.,
                weather: LightingWeather {
                    cloud: 1.,
                    mist: 0.,
                    cover: 0.,
                    flash: 0.,
                },
                street: true,
                real_seconds: 12.,
                curve: true,
            },
            rain: 1.,
            storm: 0.,
            snow: 0.,
            mist_haze: 1.,
            sky_height: 300.,
            eye_reach: 400.,
            show_dome: true,
        };
        let calculate = |input| {
            let frame =
                super::super::base_sky(input, LightTune::SOURCE, GradeTune::SOURCE).unwrap();
            let mut wet = frame;
            low_clouds(input, &mut wet);
            (frame, wet)
        };
        let (original, city) = calculate(input);
        assert!(city.lighting.hemi_sky[0] > original.lighting.hemi_sky[0]);
        assert_eq!(original.lighting.hemi_ground, city.lighting.hemi_ground);
        assert_eq!(original.lighting.sun_radiance, city.lighting.sun_radiance);
        assert_eq!(original.atmosphere.fog.far, city.atmosphere.fog.far);
        assert_eq!(city.atmosphere.fog.color, city.atmosphere.dome.horizon);
        let [r, g, b] = city.atmosphere.dome.horizon;
        assert!(r > g && g > b && b >= 0.);
        let lighting = input.lighting;
        for variant in [
            SourceAtmosphereInput { rain: 0., ..input },
            SourceAtmosphereInput {
                lighting: SourceLightingInput {
                    street: false,
                    ..lighting
                },
                ..input
            },
            SourceAtmosphereInput {
                lighting: SourceLightingInput {
                    sec_of_day: 12. * 3600.,
                    ..lighting
                },
                ..input
            },
            SourceAtmosphereInput {
                lighting: SourceLightingInput {
                    weather: LightingWeather {
                        flash: 1.,
                        ..lighting.weather
                    },
                    ..lighting
                },
                ..input
            },
        ] {
            let (a, b) = calculate(variant);
            assert_eq!(a, b);
        }
    }
}
