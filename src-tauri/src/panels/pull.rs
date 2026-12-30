#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub right: f64,
    pub down: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub smallest: Extent,
    pub largest: Extent,
}

impl Grip {
    pub fn new(right: i8, down: i8) -> Self {
        Self {
            right: f64::from(right.signum()),
            down: f64::from(down.signum()),
        }
    }

    pub fn holds_top(&self) -> bool {
        self.down < 0.0
    }

    pub fn pull(&self, start: Extent, right: f64, down: f64, limits: &Limits) -> Extent {
        Extent {
            width: within(
                start.width + 2.0 * self.right * right,
                limits.smallest.width,
                limits.largest.width.max(start.width),
            ),
            height: within(
                start.height + self.down * down,
                limits.smallest.height,
                limits.largest.height.max(start.height),
            ),
        }
    }
}

fn within(value: f64, smallest: f64, largest: f64) -> f64 {
    value.min(largest).max(smallest).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Extent = Extent {
        width: 600.0,
        height: 300.0,
    };
    const LIMITS: Limits = Limits {
        smallest: Extent {
            width: 480.0,
            height: 200.0,
        },
        largest: Extent {
            width: 1000.0,
            height: 800.0,
        },
    };

    fn pulled(right: i8, down: i8, by: (f64, f64)) -> (f64, f64) {
        let size = Grip::new(right, down).pull(START, by.0, by.1, &LIMITS);
        (size.width, size.height)
    }

    #[test]
    fn every_corner_grows_when_pulled_outwards() {
        for (right, down) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let outwards = (30.0 * f64::from(right), 40.0 * f64::from(down));
            assert_eq!(pulled(right, down, outwards), (660.0, 340.0));
        }
    }

    #[test]
    fn every_corner_shrinks_when_pushed_inwards() {
        for (right, down) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let inwards = (-30.0 * f64::from(right), -40.0 * f64::from(down));
            assert_eq!(pulled(right, down, inwards), (540.0, 260.0));
        }
    }

    #[test]
    fn an_edge_changes_only_its_own_direction() {
        assert_eq!(pulled(1, 0, (30.0, 40.0)), (660.0, 300.0));
        assert_eq!(pulled(0, 1, (30.0, 40.0)), (600.0, 340.0));
    }

    #[test]
    fn the_size_stays_within_its_limits() {
        assert_eq!(pulled(1, 1, (5000.0, 5000.0)), (1000.0, 800.0));
        assert_eq!(pulled(1, 1, (-5000.0, -5000.0)), (480.0, 200.0));
    }

    #[test]
    fn a_panel_already_larger_than_its_room_does_not_jump() {
        let start = Extent {
            width: 1200.0,
            height: 900.0,
        };
        assert_eq!(Grip::new(1, 1).pull(start, 0.0, 0.0, &LIMITS), start);
    }
}
