// Written by assets/roof-fittings/build.py. Per kind: first index and count, near then far.
pub const VERTICES: usize = 10434;
pub const INDICES: usize = 15246;
pub const RANGES: [[[u32; 2]; 2]; 7] = [
    [[0, 9126], [9126, 1500]], // CHIMNEY
    [[10626, 684], [11310, 282]], // WINDOW
    [[11592, 519], [12111, 159]], // DORMER
    [[12270, 954], [13224, 96]], // DISH
    [[13320, 432], [13752, 216]], // WALKWAY
    [[13968, 558], [14526, 120]], // GUARD
    [[14646, 546], [15192, 54]], // GUTTER
];
