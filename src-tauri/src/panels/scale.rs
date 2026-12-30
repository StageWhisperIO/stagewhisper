const STEPS_PER_UNIT: f64 = 20.0;
const ROUNDING_SLACK: f64 = 1e-9;

#[derive(Clone, Copy, Debug)]
pub struct ScaleRule {
    pub default_width: f64,
    pub default_height: Option<f64>,
    pub largest: f64,
}

impl ScaleRule {
    pub fn at(&self, width: f64, height: f64) -> f64 {
        let by_width = width / self.default_width;
        let by_height = self
            .default_height
            .map_or(f64::INFINITY, |default| height / default);
        let scale = by_width.min(by_height).clamp(1.0, self.largest);
        (scale * STEPS_PER_UNIT + ROUNDING_SLACK).floor() / STEPS_PER_UNIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: ScaleRule = ScaleRule {
        default_width: 540.0,
        default_height: Some(260.0),
        largest: 1.8,
    };
    const BAR: ScaleRule = ScaleRule {
        default_width: 480.0,
        default_height: None,
        largest: 1.5,
    };

    #[test]
    fn the_default_size_and_anything_smaller_keep_the_normal_scale() {
        assert_eq!(PANEL.at(540.0, 260.0), 1.0);
        assert_eq!(PANEL.at(480.0, 200.0), 1.0);
        assert_eq!(BAR.at(360.0, 48.0), 1.0);
    }

    #[test]
    fn a_panel_made_only_taller_or_only_wider_keeps_its_text_size() {
        assert_eq!(PANEL.at(540.0, 900.0), 1.0);
        assert_eq!(PANEL.at(1200.0, 260.0), 1.0);
    }

    #[test]
    fn a_panel_enlarged_both_ways_grows_with_the_smaller_of_the_two() {
        assert_eq!(PANEL.at(1080.0, 390.0), 1.5);
        assert_eq!(PANEL.at(810.0, 900.0), 1.5);
    }

    #[test]
    fn growth_stops_at_the_limit() {
        assert_eq!(PANEL.at(4000.0, 4000.0), 1.8);
        assert_eq!(BAR.at(4000.0, 48.0), 1.5);
    }

    #[test]
    fn a_bar_grows_with_its_width_alone() {
        assert_eq!(BAR.at(600.0, 48.0), 1.25);
    }

    #[test]
    fn a_few_pixels_do_not_change_the_scale() {
        assert_eq!(PANEL.at(550.0, 266.0), 1.0);
    }

    #[test]
    fn the_scale_never_rounds_up_past_the_room_it_has() {
        let scale = PANEL.at(1000.0, 322.0);
        assert_eq!(scale, 1.2);
        assert!(322.0 / scale >= 260.0);
    }
}
