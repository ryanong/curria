use super::Rgb;

pub const INTENSITY_FROM: f32 = 10.0;
pub const INTENSITY_TO: f32 = 85.0;

const STOPS: [Rgb; 5] = [0x3f78d8, 0x3fb5a8, 0xa8cf5a, 0xf5c542, 0xf2564a];

pub fn intensity_colour(intensity: f32) -> Rgb {
    let spread = (intensity.clamp(INTENSITY_FROM, INTENSITY_TO) - INTENSITY_FROM)
        / (INTENSITY_TO - INTENSITY_FROM);
    let along = spread * (STOPS.len() - 1) as f32;
    let lower = (along.floor() as usize).min(STOPS.len() - 2);
    blend(STOPS[lower], STOPS[lower + 1], along - lower as f32)
}

fn blend(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    let channel = |shift: u32| {
        let (from, to) = (
            ((from >> shift) & 0xff) as f32,
            ((to >> shift) & 0xff) as f32,
        );
        (from + (to - from) * amount).round() as u32
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_intensity_gives_an_equal_colour() {
        assert_eq!(intensity_colour(42.0), intensity_colour(42.0));
    }

    #[test]
    fn the_calmest_intensity_is_blue() {
        assert_eq!(intensity_colour(10.0), 0x3f78d8);
    }

    #[test]
    fn the_most_intense_is_red() {
        assert_eq!(intensity_colour(85.0), 0xf2564a);
    }

    #[test]
    fn the_stops_fall_evenly_between_calm_and_intense() {
        assert_eq!(intensity_colour(28.75), 0x3fb5a8);
        assert_eq!(intensity_colour(47.5), 0xa8cf5a);
        assert_eq!(intensity_colour(66.25), 0xf5c542);
    }

    #[test]
    fn below_the_range_stays_blue_and_above_it_stays_red() {
        assert_eq!(intensity_colour(0.0), intensity_colour(10.0));
        assert_eq!(intensity_colour(100.0), intensity_colour(85.0));
    }

    #[test]
    fn between_two_stops_the_colour_is_between_them() {
        let halfway = intensity_colour(19.375);

        assert_eq!(halfway, 0x3f97c0);
    }
}
