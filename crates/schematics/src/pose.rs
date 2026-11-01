/// A 4 x 4 matrix by columns, as the game's pose stack and the window's `gl-matrix` keep one. Each step applies inside the steps before it, as on the game's pose stack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose([f32; 16]);

impl Pose {
    pub(crate) const IDENTITY: Self = Self([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);

    pub(crate) fn translate(mut self, x: f32, y: f32, z: f32) -> Self {
        for row in 0..4 {
            self.0[12 + row] += self.0[row] * x + self.0[4 + row] * y + self.0[8 + row] * z;
        }
        self
    }

    pub(crate) fn rotate_x(self, degrees: f32) -> Self {
        self.turn(1, 2, degrees)
    }

    pub(crate) fn rotate_y(self, degrees: f32) -> Self {
        self.turn(2, 0, degrees)
    }

    pub(crate) fn rotate_z(self, degrees: f32) -> Self {
        self.turn(0, 1, degrees)
    }

    pub(crate) fn scale(mut self, by: f32) -> Self {
        for value in &mut self.0[..12] {
            *value *= by;
        }
        self
    }

    pub(crate) fn center(self) -> Self {
        self.translate(0.5, 0.5, 0.5)
    }

    pub(crate) fn uncenter(self) -> Self {
        self.translate(-0.5, -0.5, -0.5)
    }

    pub(crate) fn then(self, other: Self) -> Self {
        let mut product = [0.0; 16];
        for column in 0..4 {
            for row in 0..4 {
                product[column * 4 + row] = (0..4)
                    .map(|at| self.0[at * 4 + row] * other.0[column * 4 + at])
                    .sum();
            }
        }
        Self(product)
    }

    pub(crate) fn columns(self) -> [f32; 16] {
        self.0
    }

    /// A right-handed turn in the plane of axes `a` and `b`, `a` toward `b`.
    fn turn(mut self, a: usize, b: usize, degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        for row in 0..4 {
            let along_a = self.0[a * 4 + row];
            let along_b = self.0[b * 4 + row];
            self.0[a * 4 + row] = along_a * cos + along_b * sin;
            self.0[b * 4 + row] = along_b * cos - along_a * sin;
        }
        self
    }

    #[cfg(test)]
    pub(crate) fn apply(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let m = self.0;
        [
            m[0] * x + m[4] * y + m[8] * z + m[12],
            m[1] * x + m[5] * y + m[9] * z + m[13],
            m[2] * x + m[6] * y + m[10] * z + m[14],
        ]
    }
}

/// The turn Create gives a block facing a horizontal direction, in degrees, as its `AngleHelper.horizontalAngle`.
pub(crate) fn horizontal_angle(facing: &str) -> Option<f32> {
    match facing {
        "south" => Some(0.0),
        "west" => Some(-90.0),
        "north" => Some(180.0),
        "east" => Some(-270.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(found: [f32; 3], wanted: [f32; 3]) {
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1e-5, "{found} != {wanted}");
        }
    }

    #[test]
    fn steps_apply_inside_the_steps_before_them() {
        let pose = Pose::IDENTITY.translate(1.0, 0.0, 0.0).rotate_y(90.0);
        near(pose.apply([0.0, 0.0, 1.0]), [2.0, 0.0, 0.0]);
        near(
            Pose::IDENTITY.rotate_x(90.0).apply([0.0, 1.0, 0.0]),
            [0.0, 0.0, 1.0],
        );
        near(
            Pose::IDENTITY.rotate_z(90.0).apply([1.0, 0.0, 0.0]),
            [0.0, 1.0, 0.0],
        );
        near(
            Pose::IDENTITY
                .center()
                .rotate_y(180.0)
                .uncenter()
                .apply([0.0, 0.0, 0.0]),
            [1.0, 0.0, 1.0],
        );
        near(
            Pose::IDENTITY
                .scale(2.0)
                .translate(1.0, 1.0, 1.0)
                .apply([0.0; 3]),
            [2.0, 2.0, 2.0],
        );
        let both = Pose::IDENTITY
            .translate(0.0, 3.0, 0.0)
            .then(Pose::IDENTITY.rotate_z(90.0));
        near(both.apply([1.0, 0.0, 0.0]), [0.0, 4.0, 0.0]);
    }
}
