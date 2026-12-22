// Written by assets/roof-fittings/build.py. Per kind: first index and count, near then far.
pub const VERTICES: usize = 11370;
pub const INDICES: usize = 16650;
pub const RANGES: [[[u32; 2]; 2]; 8] = [
    [[0, 9246], [9246, 1518]], // CHIMNEY
    [[10764, 684], [11448, 282]], // WINDOW
    [[11730, 519], [12249, 159]], // DORMER
    [[12408, 954], [13362, 96]], // DISH
    [[13458, 432], [13890, 216]], // WALKWAY
    [[14106, 558], [14664, 120]], // GUARD
    [[14784, 546], [15330, 54]], // GUTTER
    [[15384, 1002], [16386, 264]], // AERIAL
];
