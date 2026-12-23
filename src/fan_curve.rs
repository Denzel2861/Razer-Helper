//! Software temperature-driven fan curve engine.
//!
//! Uses live sensor temperatures (CPU, GPU, or the hotter of the two) and maps them through an
//! 8-point piecewise-linear curve to Razer manual fan RPM (2000–5500 RPM in 100 RPM steps), with
//! configurable hysteresis so the fan does not hunt up and down around a single degree.

pub const CURVE_POINTS: usize = 8;
pub const MIN_TEMP_C: u8 = 30;
pub const MAX_TEMP_C: u8 = 100;
pub const MIN_RPM: u16 = 2000;
pub const MAX_RPM: u16 = 5500;
pub const RPM_STEP: u16 = 100;

/// Which temperature drives the fan curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CurveSource {
    /// Hotter of CPU and GPU (safest default).
    #[default]
    MaxCpuGpu,
    Cpu,
    Gpu,
}

impl CurveSource {
    pub const ALL: [CurveSource; 3] = [CurveSource::MaxCpuGpu, CurveSource::Cpu, CurveSource::Gpu];

    pub fn label(self) -> &'static str {
        match self {
            CurveSource::MaxCpuGpu => "Max (CPU / GPU)",
            CurveSource::Cpu => "CPU",
            CurveSource::Gpu => "GPU",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            CurveSource::MaxCpuGpu => "max",
            CurveSource::Cpu => "cpu",
            CurveSource::Gpu => "gpu",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s.trim() {
            "cpu" => CurveSource::Cpu,
            "gpu" => CurveSource::Gpu,
            _ => CurveSource::MaxCpuGpu,
        }
    }
}

/// Built-in starting curves (one-click presets in the curve editor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurvePreset {
    Silent,
    Balanced,
    Performance,
}

impl CurvePreset {
    pub fn label(self) -> &'static str {
        match self {
            CurvePreset::Silent => "Silent",
            CurvePreset::Balanced => "Balanced",
            CurvePreset::Performance => "Performance",
        }
    }

    pub fn points(self) -> [(u8, u16); CURVE_POINTS] {
        match self {
            CurvePreset::Silent => [
                (40, 2000),
                (50, 2100),
                (60, 2400),
                (70, 2800),
                (78, 3300),
                (84, 3900),
                (90, 4500),
                (95, 5200),
            ],
            CurvePreset::Balanced => [
                (40, 2000),
                (50, 2400),
                (60, 2900),
                (70, 3500),
                (76, 4000),
                (82, 4500),
                (88, 5000),
                (94, 5500),
            ],
            CurvePreset::Performance => [
                (38, 2300),
                (48, 2800),
                (58, 3400),
                (66, 4000),
                (74, 4600),
                (80, 5100),
                (86, 5400),
                (92, 5500),
            ],
        }
    }
}

/// 8-point temperature -> RPM curve with hysteresis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanCurve {
    pub points: [(u8, u16); CURVE_POINTS],
    pub hysteresis_c: u8,
    pub source: CurveSource,
}

impl Default for FanCurve {
    fn default() -> Self {
        Self {
            points: CurvePreset::Balanced.points(),
            hysteresis_c: 3,
            source: CurveSource::MaxCpuGpu,
        }
    }
}

pub fn snap_rpm(rpm: u16) -> u16 {
    let clamped = rpm.clamp(MIN_RPM, MAX_RPM);
    let stepped = ((clamped as u32 + RPM_STEP as u32 / 2) / RPM_STEP as u32) * RPM_STEP as u32;
    (stepped as u16).clamp(MIN_RPM, MAX_RPM)
}

impl FanCurve {
    /// Ensures temperatures are strictly increasing within `MIN_TEMP_C..=MAX_TEMP_C` and RPMs are
    /// valid 100 RPM steps within `MIN_RPM..=MAX_RPM`.
    pub fn normalize(&mut self) {
        self.points.sort_by_key(|(t, _)| *t);
        for i in 0..CURVE_POINTS {
            let min_t = if i == 0 {
                MIN_TEMP_C
            } else {
                self.points[i - 1].0.saturating_add(2)
            };
            let max_t = MAX_TEMP_C.saturating_sub(((CURVE_POINTS - 1 - i) * 2) as u8);
            self.points[i].0 = self.points[i].0.clamp(min_t, max_t.max(min_t));
            self.points[i].1 = snap_rpm(self.points[i].1);
        }
        self.hysteresis_c = self.hysteresis_c.clamp(0, 10);
    }

    /// Raw piecewise-linear target RPM for `temp_c` (without hysteresis).
    pub fn rpm_for_temp(&self, temp_c: f32) -> u16 {
        if !temp_c.is_finite() {
            return MIN_RPM;
        }
        if temp_c <= self.points[0].0 as f32 {
            return snap_rpm(self.points[0].1);
        }
        let last = self.points[CURVE_POINTS - 1];
        if temp_c >= last.0 as f32 {
            return snap_rpm(last.1);
        }
        for pair in self.points.windows(2) {
            let (t0, r0) = pair[0];
            let (t1, r1) = pair[1];
            if temp_c <= t1 as f32 {
                let span = (t1 as f32 - t0 as f32).max(1.0);
                let frac = ((temp_c - t0 as f32) / span).clamp(0.0, 1.0);
                let rpm = r0 as f32 + (r1 as f32 - r0 as f32) * frac;
                return snap_rpm(rpm.round() as u16);
            }
        }
        snap_rpm(last.1)
    }

    /// Evaluates the target RPM with hysteresis:
    /// - Ramping **up** always responds immediately (keeps hardware safe).
    /// - Ramping **down** requires the temperature to drop by at least `hysteresis_c` below
    ///   `last_applied_temp` before lowering the fan speed.
    pub fn evaluate_with_hysteresis(
        &self,
        temp_c: f32,
        last_applied_temp: Option<f32>,
        last_applied_rpm: Option<u16>,
    ) -> Option<u16> {
        let target = self.rpm_for_temp(temp_c);
        match (last_applied_rpm, last_applied_temp) {
            (None, _) => Some(target),
            (Some(prev_rpm), _) if target > prev_rpm => Some(target),
            (Some(prev_rpm), _) if target == prev_rpm => None,
            (Some(_prev_rpm), Some(prev_temp)) => {
                if prev_temp - temp_c >= self.hysteresis_c as f32 {
                    Some(target)
                } else {
                    None
                }
            }
            (Some(_), None) => Some(target),
        }
    }

    /// Picks the driving temperature from live sensor readings according to `self.source`.
    pub fn pick_temp(&self, cpu_temp: Option<f32>, gpu_temp: Option<f32>) -> Option<f32> {
        match self.source {
            CurveSource::Cpu => cpu_temp,
            CurveSource::Gpu => gpu_temp,
            CurveSource::MaxCpuGpu => match (cpu_temp, gpu_temp) {
                (Some(c), Some(g)) => Some(c.max(g)),
                (Some(c), None) => Some(c),
                (None, Some(g)) => Some(g),
                (None, None) => None,
            },
        }
    }

    pub fn encode(&self) -> String {
        self.points
            .iter()
            .map(|(t, r)| format!("{}:{}", t, r))
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn decode(text: &str) -> Option<[(u8, u16); CURVE_POINTS]> {
        let parsed: Vec<(u8, u16)> = text
            .split(',')
            .filter_map(|item| {
                let (t, r) = item.trim().split_once(':')?;
                let temp = t.trim().parse::<u8>().ok()?;
                let rpm = r.trim().parse::<u16>().ok()?;
                Some((temp, rpm))
            })
            .collect();
        if parsed.len() != CURVE_POINTS {
            return None;
        }
        let mut out = [(40u8, 2000u16); CURVE_POINTS];
        out.copy_from_slice(&parsed);
        let mut curve = FanCurve { points: out, ..FanCurve::default() };
        curve.normalize();
        Some(curve.points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_and_clamps() {
        let c = FanCurve::default();
        assert_eq!(c.rpm_for_temp(25.0), 2000);
        assert_eq!(c.rpm_for_temp(40.0), 2000);
        assert_eq!(c.rpm_for_temp(45.0), 2200);
        assert_eq!(c.rpm_for_temp(99.0), 5500);
    }

    #[test]
    fn hysteresis_blocks_small_cool_down_drops() {
        let c = FanCurve { hysteresis_c: 4, ..FanCurve::default() };
        // Rising temp applies immediately
        assert_eq!(c.evaluate_with_hysteresis(70.0, Some(60.0), Some(2900)), Some(3500));
        // Small drop (2°C < 4°C) holds previous RPM
        assert_eq!(c.evaluate_with_hysteresis(68.0, Some(70.0), Some(3500)), None);
        // Larger drop (5°C >= 4°C) lowers RPM
        assert_eq!(c.evaluate_with_hysteresis(65.0, Some(70.0), Some(3500)), Some(3200));
    }

    #[test]
    fn encode_decode_round_trips() {
        let c = FanCurve { points: CurvePreset::Silent.points(), ..FanCurve::default() };
        let enc = c.encode();
        assert_eq!(FanCurve::decode(&enc), Some(c.points));
    }
}
