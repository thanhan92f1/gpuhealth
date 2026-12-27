//! Typed view of `nvidia-smi -q -x` output.
//!
//! Only the fields gpuhealth uses are declared; everything else is skipped.
//! Every leaf is an `Option<String>` because the same field may hold a
//! number with a unit, `N/A`, `[Not Supported]` or an error marker depending
//! on the GPU and driver. Element names changed across driver releases, so
//! older spellings are read as well (for example `clocks_throttle_reasons`
//! before R535 and `power_readings` before R530).

use serde::Deserialize;

const NOT_SMI: &str = "input does not look like `nvidia-smi -q -x` output \
     (no driver_version, attached_gpus or gpu elements)";

/// Parse the XML printed by `nvidia-smi -q -x`.
pub fn parse(xml: &str) -> Result<SmiLog, String> {
    let log: SmiLog = quick_xml::de::from_str(xml)
        .map_err(|e| format!("cannot parse nvidia-smi XML: {e}"))?;
    if log.driver_version.is_none() && log.attached_gpus.is_none() && log.gpus.is_empty() {
        return Err(NOT_SMI.to_string());
    }
    Ok(log)
}

/// Root `<nvidia_smi_log>` element.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SmiLog {
    pub timestamp: Option<String>,
    pub driver_version: Option<String>,
    pub cuda_version: Option<String>,
    pub attached_gpus: Option<String>,
    #[serde(rename = "gpu")]
    pub gpus: Vec<Gpu>,
}

/// One `<gpu id="...">` element.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Gpu {
    #[serde(rename = "@id")]
    pub id: Option<String>,
    pub product_name: Option<String>,
    pub product_architecture: Option<String>,
    pub persistence_mode: Option<String>,
    pub mig_mode: Option<MigMode>,
    pub uuid: Option<String>,
    pub pci: Option<Pci>,
    pub fan_speed: Option<String>,
    pub performance_state: Option<String>,
    /// R535 and later.
    pub clocks_event_reasons: Option<ClockReasons>,
    /// Before R535.
    pub clocks_throttle_reasons: Option<ClockReasons>,
    pub ecc_mode: Option<EccMode>,
    pub ecc_errors: Option<EccErrors>,
    pub retired_pages: Option<RetiredPages>,
    pub remapped_rows: Option<RemappedRows>,
    pub temperature: Option<Temperature>,
    /// R530 and later.
    pub gpu_power_readings: Option<PowerReadings>,
    /// Before R530.
    pub power_readings: Option<PowerReadings>,
    pub gpu_reset_status: Option<ResetStatus>,
    pub gpu_recovery_action: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct MigMode {
    pub current_mig: Option<String>,
    pub pending_mig: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Pci {
    pub pci_bus_id: Option<String>,
    pub pci_gpu_link_info: Option<LinkInfo>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct LinkInfo {
    pub pcie_gen: Option<PcieGen>,
    pub link_widths: Option<LinkWidths>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PcieGen {
    pub max_link_gen: Option<String>,
    pub current_link_gen: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct LinkWidths {
    pub max_link_width: Option<String>,
    pub current_link_width: Option<String>,
}

/// `<clocks_event_reasons>` (R535+) or `<clocks_throttle_reasons>` (older).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ClockReasons {
    #[serde(alias = "clocks_throttle_reason_gpu_idle")]
    pub clocks_event_reason_gpu_idle: Option<String>,
    #[serde(alias = "clocks_throttle_reason_applications_clocks_setting")]
    pub clocks_event_reason_applications_clocks_setting: Option<String>,
    #[serde(alias = "clocks_throttle_reason_sw_power_cap")]
    pub clocks_event_reason_sw_power_cap: Option<String>,
    #[serde(alias = "clocks_throttle_reason_hw_slowdown")]
    pub clocks_event_reason_hw_slowdown: Option<String>,
    #[serde(alias = "clocks_throttle_reason_hw_thermal_slowdown")]
    pub clocks_event_reason_hw_thermal_slowdown: Option<String>,
    #[serde(alias = "clocks_throttle_reason_hw_power_brake_slowdown")]
    pub clocks_event_reason_hw_power_brake_slowdown: Option<String>,
    #[serde(alias = "clocks_throttle_reason_sync_boost")]
    pub clocks_event_reason_sync_boost: Option<String>,
    #[serde(alias = "clocks_throttle_reason_sw_thermal_slowdown")]
    pub clocks_event_reason_sw_thermal_slowdown: Option<String>,
    #[serde(alias = "clocks_throttle_reason_display_clocks_setting")]
    pub clocks_event_reason_display_clocks_setting: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct EccMode {
    pub current_ecc: Option<String>,
    pub pending_ecc: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct EccErrors {
    pub volatile: Option<EccCounters>,
    pub aggregate: Option<EccCounters>,
}

/// ECC counters. Pre-Ampere drivers report `single_bit`/`double_bit`
/// groups with a `total`; Ampere and later report SRAM and DRAM counters,
/// and R550+ splits SRAM uncorrectable errors into parity and SEC-DED.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct EccCounters {
    pub single_bit: Option<EccBitCounters>,
    pub double_bit: Option<EccBitCounters>,
    pub sram_correctable: Option<String>,
    pub sram_uncorrectable: Option<String>,
    pub sram_uncorrectable_parity: Option<String>,
    pub sram_uncorrectable_secded: Option<String>,
    pub dram_correctable: Option<String>,
    pub dram_uncorrectable: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct EccBitCounters {
    pub total: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RetiredPages {
    pub multiple_single_bit_retirement: Option<RetiredGroup>,
    pub double_bit_retirement: Option<RetiredGroup>,
    pub pending_retirement: Option<String>,
    /// Older spelling of `pending_retirement`; some drivers print both.
    pub pending_blacklist: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RetiredGroup {
    pub retired_count: Option<String>,
}

/// Row remapping state (A100 and later).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RemappedRows {
    pub remapped_row_corr: Option<String>,
    pub remapped_row_unc: Option<String>,
    pub remapped_row_pending: Option<String>,
    pub remapped_row_failure: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Temperature {
    pub gpu_temp: Option<String>,
    /// Shutdown threshold.
    pub gpu_temp_max_threshold: Option<String>,
    /// Slowdown threshold.
    pub gpu_temp_slow_threshold: Option<String>,
    /// Maximum operating temperature.
    pub gpu_temp_max_gpu_threshold: Option<String>,
    pub memory_temp: Option<String>,
    pub gpu_temp_max_mem_threshold: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PowerReadings {
    pub power_draw: Option<String>,
    pub average_power_draw: Option<String>,
    pub instant_power_draw: Option<String>,
    pub power_limit: Option<String>,
    pub current_power_limit: Option<String>,
    pub enforced_power_limit: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ResetStatus {
    pub reset_required: Option<String>,
    pub drain_and_reset_recommended: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_xml_text() {
        let text = "Unable to determine the device handle for GPU0000:3B:00.0: Unknown Error";
        assert!(parse(text).is_err());
        assert!(parse("<other><x>1</x></other>").is_err());
    }

    #[test]
    fn parses_minimal_document() {
        let xml = r#"<?xml version="1.0" ?>
<!DOCTYPE nvidia_smi_log SYSTEM "nvsmi_device_v12.dtd">
<nvidia_smi_log>
  <driver_version>535.129.03</driver_version>
  <attached_gpus>1</attached_gpus>
  <gpu id="00000000:07:00.0">
    <product_name>Example GPU</product_name>
    <retired_pages>N/A</retired_pages>
    <temperature>
      <gpu_temp>40 C</gpu_temp>
    </temperature>
  </gpu>
</nvidia_smi_log>"#;
        let log = parse(xml).unwrap();
        assert_eq!(log.driver_version.as_deref(), Some("535.129.03"));
        assert_eq!(log.gpus.len(), 1);
        let g = &log.gpus[0];
        assert_eq!(g.id.as_deref(), Some("00000000:07:00.0"));
        assert_eq!(
            g.temperature.as_ref().unwrap().gpu_temp.as_deref(),
            Some("40 C")
        );
        if let Some(rp) = &g.retired_pages {
            assert!(rp.pending_retirement.is_none());
        }
    }

    #[test]
    fn accepts_old_element_names() {
        let xml = r#"<nvidia_smi_log>
  <driver_version>470.223.02</driver_version>
  <gpu id="00000000:3B:00.0">
    <clocks_throttle_reasons>
      <clocks_throttle_reason_hw_slowdown>Active</clocks_throttle_reason_hw_slowdown>
    </clocks_throttle_reasons>
    <power_readings>
      <power_draw>100.00 W</power_draw>
    </power_readings>
    <retired_pages>
      <pending_blacklist>Yes</pending_blacklist>
    </retired_pages>
  </gpu>
</nvidia_smi_log>"#;
        let log = parse(xml).unwrap();
        let g = &log.gpus[0];
        let r = g.clocks_throttle_reasons.as_ref().unwrap();
        assert_eq!(r.clocks_event_reason_hw_slowdown.as_deref(), Some("Active"));
        let p = g.power_readings.as_ref().unwrap();
        assert_eq!(p.power_draw.as_deref(), Some("100.00 W"));
        let rp = g.retired_pages.as_ref().unwrap();
        assert_eq!(rp.pending_blacklist.as_deref(), Some("Yes"));
    }
}
