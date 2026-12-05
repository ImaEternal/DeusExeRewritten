//! Field-of-view geometry, ported from `Misc::CalcFOV`.

pub const DEFAULT_FOV: f32 = 75.0;
const DEFAULT_ASPECT: f32 = 4.0 / 3.0;

/// Widens the horizontal FOV as the aspect ratio grows so the vertical view
/// stays the same. A zero-sized viewport (reported briefly on mode changes)
/// keeps the default instead of producing an infinite angle.
pub fn calc_fov(res_x: u32, res_y: u32, base_fov: f32) -> f32 {
    if res_x == 0 || res_y == 0 {
        return base_fov;
    }
    let aspect = res_x as f32 / res_y as f32;
    let half = 0.5 * base_fov * std::f32::consts::PI / 180.0;
    (half.tan() * (aspect / DEFAULT_ASPECT)).atan() * 2.0 * 180.0 / std::f32::consts::PI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_by_three_is_unchanged() {
        assert!((calc_fov(1024, 768, 75.0) - 75.0).abs() < 0.001);
    }

    #[test]
    fn wide_screens_widen() {
        let fov = calc_fov(1920, 1080, 90.0);
        assert!(fov > 90.0 && fov < 110.0, "got {fov}");
    }

    #[test]
    fn empty_viewport_falls_back() {
        assert_eq!(calc_fov(0, 0, 75.0), 75.0);
    }
}
