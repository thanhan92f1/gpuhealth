//! Normalised per-GPU numbers extracted from the typed XML.

use crate::smi::{EccCounters, Gpu};
use crate::values::{active, clean, count, enabled, is_error_value, number, yes_no};
use serde::Serialize;
use std::collections::BTreeMap;

/// Everything the checks look at for one GPU. `None` means the driver did
/// not report the value (unsupported, `N/A` or a different XML layout).
#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuSummary {
    /// Position in the nvidia-smi output (matches the nvidia-smi index).
    pub index: usize,
    pub bus_id: String,
    pub name: Option<String>,
    pub uuid: Option<String>,
    pub architecture: Option<String>,
    pub pstate: Option<String>,
    pub temperature_c: Option<f64>,
    pub temp_slowdown_c: Option<f64>,
    pub temp_shutdown_c: Option<f64>,
    pub temp_max_operating_c: Option<f64>,
    pub memory_temperature_c: Option<f64>,
    pub memory_temp_max_c: Option<f64>,
    pub power_draw_w: Option<f64>,
    pub power_limit_w: Option<f64>,
    pub ecc_current: Option<bool>,
    pub ecc_pending: Option<bool>,
    pub ecc_volatile_correctable: Option<u64>,
    pub ecc_volatile_uncorrectable: Option<u64>,
    pub ecc_aggregate_correctable: Option<u64>,
    pub ecc_aggregate_uncorrectable: Option<u64>,
    pub retired_pages_single_bit: Option<u64>,
    pub retired_pages_double_bit: Option<u64>,
    pub retired_pages_pending: Option<bool>,
    pub remapped_rows_correctable: Option<u64>,
    pub remapped_rows_uncorrectable: Option<u64>,
    pub remapped_rows_pending: Option<bool>,
    pub remapped_rows_failure: Option<bool>,
    pub pcie_gen_current: Option<u64>,
    pub pcie_gen_max: Option<u64>,
    pub pcie_width_current: Option<u64>,
    pub pcie_width_max: Option<u64>,
    pub fan_speed_pct: Option<f64>,
    pub fan_error: bool,
    /// Clock event (throttle) reasons reported by the driver, keyed by the
    /// short reason name, value `true` when active.
    pub clock_event_reasons: BTreeMap<&'static str, bool>,
    pub persistence_mode: Option<bool>,
    pub mig_current: Option<String>,
    pub mig_pending: Option<String>,
    pub reset_required: Option<bool>,
    pub drain_and_reset_recommended: Option<bool>,
    pub recovery_action: Option<String>,
    /// Product name or UUID carry an error marker such as
    /// `[GPU requires reset]` or `Unknown Error`.
    pub identity_error: bool,
}

impl GpuSummary {
    /// True when a clock event reason is reported and active.
    pub fn reason_active(&self, reason: &str) -> bool {
        self.clock_event_reasons.get(reason).copied() == Some(true)
    }

    /// True when the GPU is in a high performance state and not idle, so a
    /// lower PCIe link generation is not explained by power saving.
    pub fn is_busy(&self) -> bool {
        let high_pstate = matches!(self.pstate.as_deref(), Some("P0" | "P1" | "P2"));
        high_pstate && !self.reason_active("gpu_idle")
    }
}

fn text(v: &Option<String>) -> Option<String> {
    clean(v).map(str::to_string)
}

fn sum(values: &[Option<u64>]) -> Option<u64> {
    values
        .iter()
        .flatten()
        .copied()
        .reduce(|a, b| a.saturating_add(b))
}

/// (correctable, uncorrectable) totals for one ECC counter group.
fn ecc_pair(c: Option<&EccCounters>) -> (Option<u64>, Option<u64>) {
    let Some(c) = c else {
        return (None, None);
    };
    let sbe = c.single_bit.as_ref().and_then(|b| count(&b.total));
    let dbe = c.double_bit.as_ref().and_then(|b| count(&b.total));
    let sram_unc = count(&c.sram_uncorrectable).or_else(|| {
        sum(&[
            count(&c.sram_uncorrectable_parity),
            count(&c.sram_uncorrectable_secded),
        ])
    });
    let corrected = sum(&[sbe, count(&c.sram_correctable), count(&c.dram_correctable)]);
    let uncorrected = sum(&[dbe, sram_unc, count(&c.dram_uncorrectable)]);
    (corrected, uncorrected)
}

/// Reduce one `<gpu>` element to a [`GpuSummary`].
pub fn summarize(index: usize, g: &Gpu) -> GpuSummary {
    let bus_id = clean(&g.id)
        .or_else(|| g.pci.as_ref().and_then(|p| clean(&p.pci_bus_id)))
        .unwrap_or("unknown")
        .to_string();

    let temp = g.temperature.as_ref();
    let power = g.gpu_power_readings.as_ref().or(g.power_readings.as_ref());
    let ecc = g.ecc_errors.as_ref();
    let (vol_corr, vol_unc) = ecc_pair(ecc.and_then(|e| e.volatile.as_ref()));
    let (agg_corr, agg_unc) = ecc_pair(ecc.and_then(|e| e.aggregate.as_ref()));
    let link = g.pci.as_ref().and_then(|p| p.pci_gpu_link_info.as_ref());
    let pcie_gen = link.and_then(|l| l.pcie_gen.as_ref());
    let widths = link.and_then(|l| l.link_widths.as_ref());
    let retired = g.retired_pages.as_ref();
    let remap = g.remapped_rows.as_ref();
    let reset = g.gpu_reset_status.as_ref();

    let mut reasons = BTreeMap::new();
    if let Some(r) = g
        .clocks_event_reasons
        .as_ref()
        .or(g.clocks_throttle_reasons.as_ref())
    {
        let pairs: [(&'static str, &Option<String>); 9] = [
            ("gpu_idle", &r.clocks_event_reason_gpu_idle),
            (
                "applications_clocks_setting",
                &r.clocks_event_reason_applications_clocks_setting,
            ),
            ("sw_power_cap", &r.clocks_event_reason_sw_power_cap),
            ("hw_slowdown", &r.clocks_event_reason_hw_slowdown),
            (
                "hw_thermal_slowdown",
                &r.clocks_event_reason_hw_thermal_slowdown,
            ),
            (
                "hw_power_brake_slowdown",
                &r.clocks_event_reason_hw_power_brake_slowdown,
            ),
            ("sync_boost", &r.clocks_event_reason_sync_boost),
            (
                "sw_thermal_slowdown",
                &r.clocks_event_reason_sw_thermal_slowdown,
            ),
            (
                "display_clocks_setting",
                &r.clocks_event_reason_display_clocks_setting,
            ),
        ];
        for (key, value) in pairs {
            if let Some(a) = active(value) {
                reasons.insert(key, a);
            }
        }
    }

    GpuSummary {
        index,
        bus_id,
        name: text(&g.product_name),
        uuid: text(&g.uuid),
        architecture: text(&g.product_architecture),
        pstate: text(&g.performance_state),
        temperature_c: temp.and_then(|t| number(&t.gpu_temp)),
        temp_slowdown_c: temp.and_then(|t| number(&t.gpu_temp_slow_threshold)),
        temp_shutdown_c: temp.and_then(|t| number(&t.gpu_temp_max_threshold)),
        temp_max_operating_c: temp.and_then(|t| number(&t.gpu_temp_max_gpu_threshold)),
        memory_temperature_c: temp.and_then(|t| number(&t.memory_temp)),
        memory_temp_max_c: temp.and_then(|t| number(&t.gpu_temp_max_mem_threshold)),
        power_draw_w: power.and_then(|p| {
            number(&p.instant_power_draw)
                .or_else(|| number(&p.power_draw))
                .or_else(|| number(&p.average_power_draw))
        }),
        power_limit_w: power.and_then(|p| {
            number(&p.enforced_power_limit)
                .or_else(|| number(&p.current_power_limit))
                .or_else(|| number(&p.power_limit))
        }),
        ecc_current: g.ecc_mode.as_ref().and_then(|m| enabled(&m.current_ecc)),
        ecc_pending: g.ecc_mode.as_ref().and_then(|m| enabled(&m.pending_ecc)),
        ecc_volatile_correctable: vol_corr,
        ecc_volatile_uncorrectable: vol_unc,
        ecc_aggregate_correctable: agg_corr,
        ecc_aggregate_uncorrectable: agg_unc,
        retired_pages_single_bit: retired
            .and_then(|r| r.multiple_single_bit_retirement.as_ref())
            .and_then(|r| count(&r.retired_count)),
        retired_pages_double_bit: retired
            .and_then(|r| r.double_bit_retirement.as_ref())
            .and_then(|r| count(&r.retired_count)),
        retired_pages_pending: retired
            .and_then(|r| yes_no(&r.pending_retirement).or_else(|| yes_no(&r.pending_blacklist))),
        remapped_rows_correctable: remap.and_then(|r| count(&r.remapped_row_corr)),
        remapped_rows_uncorrectable: remap.and_then(|r| count(&r.remapped_row_unc)),
        remapped_rows_pending: remap.and_then(|r| yes_no(&r.remapped_row_pending)),
        remapped_rows_failure: remap.and_then(|r| yes_no(&r.remapped_row_failure)),
        pcie_gen_current: pcie_gen.and_then(|p| count(&p.current_link_gen)),
        pcie_gen_max: pcie_gen.and_then(|p| count(&p.max_link_gen)),
        pcie_width_current: widths.and_then(|w| count(&w.current_link_width)),
        pcie_width_max: widths.and_then(|w| count(&w.max_link_width)),
        fan_speed_pct: number(&g.fan_speed),
        fan_error: is_error_value(&g.fan_speed),
        clock_event_reasons: reasons,
        persistence_mode: enabled(&g.persistence_mode),
        mig_current: g.mig_mode.as_ref().and_then(|m| text(&m.current_mig)),
        mig_pending: g.mig_mode.as_ref().and_then(|m| text(&m.pending_mig)),
        reset_required: reset.and_then(|r| yes_no(&r.reset_required)),
        drain_and_reset_recommended: reset.and_then(|r| yes_no(&r.drain_and_reset_recommended)),
        recovery_action: text(&g.gpu_recovery_action),
        identity_error: is_error_value(&g.product_name) || is_error_value(&g.uuid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smi::{EccBitCounters, EccCounters};

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn ecc_legacy_layout() {
        let c = EccCounters {
            single_bit: Some(EccBitCounters { total: s("12") }),
            double_bit: Some(EccBitCounters { total: s("1") }),
            ..Default::default()
        };
        assert_eq!(ecc_pair(Some(&c)), (Some(12), Some(1)));
    }

    #[test]
    fn ecc_ampere_layout() {
        let c = EccCounters {
            sram_correctable: s("3"),
            sram_uncorrectable: s("0"),
            dram_correctable: s("4"),
            dram_uncorrectable: s("2"),
            ..Default::default()
        };
        assert_eq!(ecc_pair(Some(&c)), (Some(7), Some(2)));
    }

    #[test]
    fn ecc_r550_split_sram() {
        let c = EccCounters {
            sram_correctable: s("0"),
            sram_uncorrectable_parity: s("1"),
            sram_uncorrectable_secded: s("2"),
            dram_correctable: s("0"),
            dram_uncorrectable: s("0"),
            ..Default::default()
        };
        assert_eq!(ecc_pair(Some(&c)), (Some(0), Some(3)));
    }

    #[test]
    fn ecc_not_available() {
        let c = EccCounters {
            sram_correctable: s("N/A"),
            dram_uncorrectable: s("N/A"),
            ..Default::default()
        };
        assert_eq!(ecc_pair(Some(&c)), (None, None));
        assert_eq!(ecc_pair(None), (None, None));
    }

    #[test]
    fn busy_detection() {
        let mut g = GpuSummary {
            pstate: s("P0"),
            ..Default::default()
        };
        assert!(g.is_busy());
        g.clock_event_reasons.insert("gpu_idle", true);
        assert!(!g.is_busy());
        g.clock_event_reasons.insert("gpu_idle", false);
        g.pstate = s("P8");
        assert!(!g.is_busy());
    }
}
