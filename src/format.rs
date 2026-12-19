//! 指标数值格式化。

use crate::metrics::MetricId;

/// 指标 → 显示文本；不可用或非有限值时显示 `--`。
pub fn format_value(id: MetricId, value: Option<f32>) -> String {
    let Some(v) = value else {
        return "--".to_string();
    };
    if !v.is_finite() {
        return "--".to_string();
    }
    match id {
        MetricId::CpuUsage | MetricId::GpuUsage => format!("{:.2}%", v),
        MetricId::MemUsage => format!("{:.1}%", v),
        MetricId::CpuFreq => format!("{:.1}GHz", v),
        MetricId::GpuTemp | MetricId::CpuTemp | MetricId::DiskTemp => format!("{:.1}℃", v),
        MetricId::NetUp | MetricId::NetDown => format_speed(v),
    }
}

/// 字节/秒 → 自动 KB/MB/GB（1024 进制，KB/MB 1 位小数，GB 2 位）
pub fn format_speed(bytes_per_sec: f32) -> String {
    let kb = bytes_per_sec as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{:.1}KB/s", kb)
    } else if kb < 1024.0 * 1024.0 {
        format!("{:.1}MB/s", kb / 1024.0)
    } else {
        format!("{:.2}GB/s", kb / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::MetricId;

    #[test]
    fn percent_formats() {
        assert_eq!(format_value(MetricId::CpuUsage, Some(3.893)), "3.89%");
        assert_eq!(format_value(MetricId::GpuUsage, Some(0.0)), "0.00%");
        assert_eq!(format_value(MetricId::MemUsage, Some(81.94)), "81.9%");
    }

    #[test]
    fn freq_and_temp_formats() {
        assert_eq!(format_value(MetricId::CpuFreq, Some(2.5)), "2.5GHz");
        assert_eq!(format_value(MetricId::GpuTemp, Some(45.03)), "45.0℃");
        assert_eq!(format_value(MetricId::CpuTemp, Some(52.0)), "52.0℃");
        assert_eq!(format_value(MetricId::DiskTemp, Some(31.0)), "31.0℃");
    }

    #[test]
    fn speed_units() {
        assert_eq!(format_speed(15.0 * 1024.0), "15.0KB/s");
        assert_eq!(format_speed(0.0), "0.0KB/s");
        assert_eq!(format_speed(1024.0 * 1024.0), "1.0MB/s");
        assert_eq!(format_speed(1.5 * 1024.0 * 1024.0), "1.5MB/s");
        assert_eq!(format_speed(1024.0 * 1024.0 * 1024.0), "1.00GB/s");
        assert_eq!(format_value(MetricId::NetUp, Some(15360.0)), "15.0KB/s");
        assert_eq!(format_value(MetricId::NetDown, Some(19251.2)), "18.8KB/s");
    }

    #[test]
    fn unavailable_is_dashes() {
        assert_eq!(format_value(MetricId::CpuUsage, None), "--");
        assert_eq!(format_value(MetricId::NetUp, None), "--");
        assert_eq!(format_value(MetricId::DiskTemp, None), "--");
    }

    #[test]
    fn non_finite_is_dashes() {
        assert_eq!(format_value(MetricId::CpuUsage, Some(f32::NAN)), "--");
        assert_eq!(format_value(MetricId::GpuTemp, Some(f32::INFINITY)), "--");
    }
}
