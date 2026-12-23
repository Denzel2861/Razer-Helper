//! Named custom performance profiles and a non-blocking, cancellable staged apply pipeline.
//!
//! Inspired by G-Helper's config-driven custom modes and staged apply sequence: users can save
//! up to `CUSTOM_MODES_MAX` named profiles (each combining a base firmware mode, optional Custom
//! CPU/GPU boosts, and a fan target: Auto, Manual RPM, or Fan Curve). Switching modes runs
//! through a short staged state machine so the UI stays responsive and a new click immediately
//! supersedes any in-flight switch.

use librazer::types::{CpuBoost, GpuBoost, PerfMode};
use std::time::{Duration, Instant};

/// Maximum number of user-created custom performance modes.
pub const CUSTOM_MODES_MAX: usize = 12;

/// Fan behaviour associated with a custom performance mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomFanTarget {
    Auto,
    Manual(u16),
    Curve,
}

impl CustomFanTarget {
    pub fn label(self) -> String {
        match self {
            CustomFanTarget::Auto => "Auto".to_string(),
            CustomFanTarget::Manual(rpm) => format!("{} RPM", rpm),
            CustomFanTarget::Curve => "Curve".to_string(),
        }
    }

    fn encode(self) -> String {
        match self {
            CustomFanTarget::Auto => "auto".to_string(),
            CustomFanTarget::Manual(rpm) => format!("manual:{}", rpm),
            CustomFanTarget::Curve => "curve".to_string(),
        }
    }

    fn decode(s: &str) -> Self {
        let t = s.trim();
        if t.eq_ignore_ascii_case("curve") {
            CustomFanTarget::Curve
        } else if let Some(rest) = t.strip_prefix("manual:") {
            let rpm = rest.trim().parse::<u16>().unwrap_or(2800).clamp(2000, 5500);
            let snapped = ((rpm + 50) / 100) * 100;
            CustomFanTarget::Manual(snapped.clamp(2000, 5500))
        } else {
            CustomFanTarget::Auto
        }
    }
}

/// One saved custom performance profile.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomMode {
    pub name: String,
    pub base: PerfMode,
    pub cpu_boost: Option<CpuBoost>,
    pub gpu_boost: Option<GpuBoost>,
    pub fan: CustomFanTarget,
}

impl CustomMode {
    pub fn summary(&self) -> String {
        let base_name = format!("{:?}", self.base);
        if self.base == PerfMode::Custom {
            let cpu = self.cpu_boost.map(|b| format!("{:?}", b)).unwrap_or_else(|| "Keep".into());
            let gpu = self.gpu_boost.map(|b| format!("{:?}", b)).unwrap_or_else(|| "Keep".into());
            format!("{} · CPU {} · GPU {} · Fan {}", base_name, cpu, gpu, self.fan.label())
        } else {
            format!("{} · Fan {}", base_name, self.fan.label())
        }
    }
}

/// Cleans a custom mode name for storage in `config.txt`.
pub fn clean_mode_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !c.is_control() && *c != '|' && *c != '=')
        .take(22)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Custom".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn encode_custom_mode(m: &CustomMode) -> String {
    let cpu = m.cpu_boost.map(|b| format!("{:?}", b)).unwrap_or_default();
    let gpu = m.gpu_boost.map(|b| format!("{:?}", b)).unwrap_or_default();
    format!("{}|{:?}|{}|{}|{}", clean_mode_name(&m.name), m.base, cpu, gpu, m.fan.encode())
}

pub fn decode_custom_mode(text: &str) -> Option<CustomMode> {
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() != 5 {
        return None;
    }
    let name = clean_mode_name(parts[0]);
    let base = crate::config::perf_mode_from_name(parts[1].trim())?;
    let cpu_boost = parse_cpu_boost(parts[2].trim());
    let gpu_boost = parse_gpu_boost(parts[3].trim());
    let fan = CustomFanTarget::decode(parts[4]);
    Some(CustomMode { name, base, cpu_boost, gpu_boost, fan })
}

fn parse_cpu_boost(s: &str) -> Option<CpuBoost> {
    match s {
        "Low" => Some(CpuBoost::Low),
        "Medium" => Some(CpuBoost::Medium),
        "High" => Some(CpuBoost::High),
        "Boost" => Some(CpuBoost::Boost),
        "Overclock" => Some(CpuBoost::Overclock),
        _ => None,
    }
}

fn parse_gpu_boost(s: &str) -> Option<GpuBoost> {
    match s {
        "Low" => Some(GpuBoost::Low),
        "Medium" => Some(GpuBoost::Medium),
        "High" => Some(GpuBoost::High),
        _ => None,
    }
}

/// What a staged mode-apply sequence wants to commit to the laptop.
#[derive(Debug, Clone)]
pub struct ApplyRequest {
    pub label: String,
    pub base: PerfMode,
    pub cpu_boost: Option<CpuBoost>,
    pub gpu_boost: Option<GpuBoost>,
    /// `Some(target)` overrides the fan mode; `None` preserves existing manual fan RPM if any.
    pub fan_override: Option<CustomFanTarget>,
    /// If `fan_override` is `None` and the laptop was in Manual fan mode before switching,
    /// restore this RPM after the base mode commits.
    pub preserve_manual_rpm: Option<u16>,
    pub notify_toast: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyStep {
    SetBase,
    WaitCommit { tries: u8 },
    SetBoosts,
    SetFan,
}

/// Non-blocking staged mode-apply pipeline. Starting a new request immediately cancels any
/// earlier in-flight sequence so rapid clicks or hotkey presses never pile up.
#[derive(Debug, Clone)]
pub struct ModeApplyPipeline {
    pub request: ApplyRequest,
    pub step: ApplyStep,
    pub next_at: Instant,
}

impl ModeApplyPipeline {
    pub fn start(request: ApplyRequest) -> Self {
        Self { request, step: ApplyStep::SetBase, next_at: Instant::now() }
    }

    pub fn is_ready(&self, now: Instant) -> bool {
        now >= self.next_at
    }

    pub fn schedule_after(&mut self, step: ApplyStep, delay: Duration) {
        self.step = step;
        self.next_at = Instant::now() + delay;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_mode_round_trips() {
        let m = CustomMode {
            name: "Quiet Work".into(),
            base: PerfMode::Custom,
            cpu_boost: Some(CpuBoost::Low),
            gpu_boost: Some(GpuBoost::Medium),
            fan: CustomFanTarget::Curve,
        };
        let enc = encode_custom_mode(&m);
        let dec = decode_custom_mode(&enc).expect("should decode");
        assert_eq!(dec, m);

        let m2 = CustomMode {
            name: "Max Cooling".into(),
            base: PerfMode::Performance,
            cpu_boost: None,
            gpu_boost: None,
            fan: CustomFanTarget::Manual(4800),
        };
        assert_eq!(decode_custom_mode(&encode_custom_mode(&m2)), Some(m2));
    }

    #[test]
    fn clean_mode_name_strips_delimiters() {
        assert_eq!(clean_mode_name("  Game|Mode=1\n "), "GameMode1");
        assert_eq!(clean_mode_name("   "), "Custom");
    }

    #[test]
    fn invalid_encoded_modes_are_rejected() {
        assert_eq!(decode_custom_mode("only|two"), None);
        assert_eq!(decode_custom_mode("Bad|NotAMode|||auto"), None);
    }
}
