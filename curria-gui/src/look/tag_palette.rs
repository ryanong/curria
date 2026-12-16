use super::Rgb;

/// In the order tags are created. The first four are the design's colours for
/// FLOWING, LYRICAL, STILL and STACATO, the order the existing library holds them in.
/// Each one after is the colour furthest from those before it (in OKLab) that
/// still reads at 4.5:1 on the player and is not mistaken for the accent.
const PALETTE: [Rgb; 24] = [
    0xa48bff, 0xe3a9c8, 0xcbb799, 0xe04fb8, 0x4da424, 0xec672a, 0x4df09b, 0x1899c5, //
    0xaa7d8f, 0x26dafe, 0xa88822, 0xa3c003, 0x26c397, 0xef82e7, 0xf97898, 0x6b9881, //
    0x5285f8, 0xa1b8fb, 0xf99532, 0xc9e84c, 0x2fb5f2, 0xc6916f, 0x79dabf, 0x8891c7,
];

pub fn tag_colour(created_nth: usize) -> Rgb {
    PALETTE[created_nth % PALETTE.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_dozen_tags_each_have_their_own_colour() {
        let colours: std::collections::HashSet<_> = (0..24).map(tag_colour).collect();

        assert_eq!(colours.len(), 24);
    }

    #[test]
    fn colours_repeat_after_the_last() {
        assert_eq!(tag_colour(24), tag_colour(0));
    }
}
