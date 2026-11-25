/// One of the six ways a block faces, in the order the game numbers them in block data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Facing {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Facing {
    pub(crate) const ALL: [Self; 6] = [
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
        Self::West,
        Self::East,
    ];

    /// The facing the game reads from a number in block data, any number taken as it takes it.
    pub(crate) fn numbered(number: i32) -> Self {
        Self::ALL[(number % 6).unsigned_abs() as usize]
    }

    /// The facing a blockstate property or a model's face names.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|facing| facing.name() == name)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::North => "north",
            Self::South => "south",
            Self::West => "west",
            Self::East => "east",
        }
    }

    /// The step of one block the way it faces.
    pub(crate) fn normal(self) -> [i32; 3] {
        match self {
            Self::Down => [0, -1, 0],
            Self::Up => [0, 1, 0],
            Self::North => [0, 0, -1],
            Self::South => [0, 0, 1],
            Self::West => [-1, 0, 0],
            Self::East => [1, 0, 0],
        }
    }

    /// The way a side of a model faces once a blockstate has turned the model by `x` and `y` degrees, as the game turns it.
    pub(crate) fn turned(self, x: f32, y: f32) -> Self {
        let [mut nx, mut ny, mut nz] = self.normal();
        for _ in 0..quarter_turns(x) {
            (ny, nz) = (nz, -ny);
        }
        for _ in 0..quarter_turns(y) {
            (nx, nz) = (-nz, nx);
        }
        Self::ALL
            .into_iter()
            .find(|facing| facing.normal() == [nx, ny, nz])
            .unwrap_or(self)
    }

    /// The side a direction points at most, the first of them in the game's order when it points at several alike.
    pub(crate) fn nearest(direction: [f32; 3]) -> Self {
        let mut nearest = Self::Down;
        let mut most = f32::NEG_INFINITY;
        for facing in Self::ALL {
            let [x, y, z] = facing.normal().map(|step| step as f32);
            let toward = direction[0] * x + direction[1] * y + direction[2] * z;
            if toward > most {
                most = toward;
                nearest = facing;
            }
        }
        nearest
    }

    /// The axis it lies along: 0 for x, 1 for y, 2 for z.
    pub(crate) fn axis(self) -> usize {
        match self {
            Self::West | Self::East => 0,
            Self::Down | Self::Up => 1,
            Self::North | Self::South => 2,
        }
    }
}

/// How many quarter turns a blockstate's turn of so many degrees is, 0 to 3.
pub(crate) fn quarter_turns(degrees: f32) -> usize {
    ((degrees / 90.0).round() as i64).rem_euclid(4) as usize
}
