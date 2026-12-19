//! 单行/双行排版计算。

use crate::config::{Config, LayoutMode};
use crate::format::format_value;
use crate::metrics::{MetricId, Metrics, Severity, Theme};

pub const PAD_X: f32 = 6.0;
pub const CELL_GAP: f32 = 8.0;

/// 单个指标格子的排版结果（坐标相对监控条左上角）。
#[derive(Debug, Clone, PartialEq)]
pub struct CellLayout {
    pub id: MetricId,
    pub label: String,
    pub value: String,
    pub severity: Severity,
    pub label_x: f32,
    pub value_x: f32,
    pub row: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarLayout {
    pub width: f32,
    pub height: f32,
    pub rows: usize,
    pub cells: Vec<CellLayout>,
}

/// 计算监控条排版。`scale` 缩放内边距/间距；`height` 为窗口高度（每行高度 = height / rows）。
pub fn compute_layout(
    config: &Config,
    metrics: &Metrics,
    theme: &Theme,
    scale: f32,
    height: f32,
    measure: &mut dyn FnMut(&str) -> f32,
) -> BarLayout {
    let ids = config.items.enabled_ids();
    if ids.is_empty() {
        return BarLayout {
            width: 0.0,
            height,
            rows: 0,
            cells: Vec::new(),
        };
    }
    let two_rows = config.general.layout == LayoutMode::TwoRows && ids.len() >= 2;
    let rows = if two_rows { 2 } else { 1 };
    let first_row_len = if two_rows {
        (ids.len() + 1) / 2
    } else {
        ids.len()
    };
    let pad_x = PAD_X * scale;
    let gap = CELL_GAP * scale;
    let space_w = measure(" ");
    let mut row_x = [pad_x; 2];
    let mut max_right = pad_x;
    let mut cells = Vec::with_capacity(ids.len());
    for (i, id) in ids.iter().enumerate() {
        let row = if two_rows && i >= first_row_len { 1 } else { 0 };
        let value = metrics.get(*id);
        let severity = theme.severity(*id, value, config);
        let label = id.label().to_string();
        let value_text = format_value(*id, value);
        let label_w = measure(&label);
        let value_w = measure(&value_text);
        let label_x = row_x[row];
        let value_x = label_x + label_w + space_w;
        row_x[row] = value_x + value_w + gap;
        max_right = max_right.max(value_x + value_w);
        cells.push(CellLayout {
            id: *id,
            label,
            value: value_text,
            severity,
            label_x,
            value_x,
            row,
        });
    }
    BarLayout {
        width: max_right + pad_x,
        height,
        rows,
        cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::metrics::{MetricId, Metrics, Severity};

    fn char_measure(s: &str) -> f32 {
        s.chars().count() as f32 * 7.0
    }

    fn compute(
        cfg: &Config,
        metrics: &Metrics,
        theme: &Theme,
        height: f32,
    ) -> BarLayout {
        let mut m = |s: &str| char_measure(s);
        compute_layout(cfg, metrics, theme, 1.0, height, &mut m)
    }

    #[test]
    fn default_two_rows_four_plus_four() {
        let cfg = Config::default();
        let theme = Theme::from_config(&cfg);
        let layout = compute(&cfg, &Metrics::default(), &theme, 40.0);
        assert_eq!(layout.rows, 2);
        assert_eq!(layout.height, 40.0);
        let ids: Vec<MetricId> = layout.cells.iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            vec![
                MetricId::CpuUsage,
                MetricId::GpuUsage,
                MetricId::MemUsage,
                MetricId::NetUp,
                MetricId::CpuFreq,
                MetricId::GpuTemp,
                MetricId::DiskTemp,
                MetricId::NetDown,
            ]
        );
        let rows: Vec<usize> = layout.cells.iter().map(|c| c.row).collect();
        assert_eq!(rows, vec![0, 0, 0, 0, 1, 1, 1, 1]);
        for cell in &layout.cells {
            assert_eq!(cell.value, "--");
            assert_eq!(cell.severity, Severity::Unavailable);
        }
        assert!(layout.width > 0.0);
    }

    #[test]
    fn enabling_cpu_temp_gives_five_plus_four() {
        let mut cfg = Config::default();
        cfg.items.cpu_temp = true;
        let theme = Theme::from_config(&cfg);
        let layout = compute(&cfg, &Metrics::default(), &theme, 40.0);
        assert_eq!(layout.cells.len(), 9);
        let row0 = layout.cells.iter().filter(|c| c.row == 0).count();
        let row1 = layout.cells.iter().filter(|c| c.row == 1).count();
        assert_eq!((row0, row1), (5, 4));
    }

    #[test]
    fn one_row_mode() {
        let mut cfg = Config::default();
        cfg.general.layout = LayoutMode::OneRow;
        let theme = Theme::from_config(&cfg);
        let layout = compute(&cfg, &Metrics::default(), &theme, 30.0);
        assert_eq!(layout.rows, 1);
        assert!(layout.cells.iter().all(|c| c.row == 0));
    }

    #[test]
    fn single_enabled_item_uses_one_row_even_in_two_rows_mode() {
        let mut cfg = Config::default();
        for id in MetricId::ALL {
            if id != MetricId::CpuUsage {
                cfg.items.set_enabled(id, false);
            }
        }
        let theme = Theme::from_config(&cfg);
        let layout = compute(&cfg, &Metrics::default(), &theme, 40.0);
        assert_eq!(layout.rows, 1);
        assert_eq!(layout.cells.len(), 1);
        assert_eq!(layout.cells[0].row, 0);
    }

    #[test]
    fn disabled_items_are_filtered() {
        let mut cfg = Config::default();
        cfg.items.net_up = false;
        cfg.items.mem_usage = false;
        let theme = Theme::from_config(&cfg);
        let layout = compute(&cfg, &Metrics::default(), &theme, 40.0);
        let ids: Vec<MetricId> = layout.cells.iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            vec![
                MetricId::CpuUsage,
                MetricId::GpuUsage,
                MetricId::CpuFreq,
                MetricId::GpuTemp,
                MetricId::DiskTemp,
                MetricId::NetDown,
            ]
        );
        let row0 = layout.cells.iter().filter(|c| c.row == 0).count();
        assert_eq!(row0, 3);
    }

    #[test]
    fn order_override_is_respected() {
        let mut cfg = Config::default();
        cfg.items.order = vec!["net_down".into(), "cpu_usage".into()];
        let theme = Theme::from_config(&cfg);
        let layout = compute(&cfg, &Metrics::default(), &theme, 40.0);
        assert_eq!(layout.cells[0].id, MetricId::NetDown);
    }

    #[test]
    fn positions_are_accumulated_per_row() {
        let cfg = Config::default();
        let theme = Theme::from_config(&cfg);
        let layout = compute(&cfg, &Metrics::default(), &theme, 40.0);
        let space_w = char_measure(" ");
        for row in 0..2 {
            let mut prev_right = f32::NEG_INFINITY;
            for cell in layout.cells.iter().filter(|c| c.row == row) {
                let label_w = char_measure(&cell.label);
                assert!((cell.value_x - (cell.label_x + label_w + space_w)).abs() < 0.01);
                assert!(cell.label_x > prev_right, "同一行内应递增且不重叠");
                let value_w = char_measure(&cell.value);
                prev_right = cell.value_x + value_w;
            }
        }
    }

    #[test]
    fn thresholds_apply_in_layout() {
        let mut cfg = Config::default();
        cfg.style.warn_percent = 50.0;
        let theme = Theme::from_config(&cfg);
        let metrics = Metrics {
            cpu_usage: Some(60.0),
            ..Default::default()
        };
        let layout = compute(&cfg, &metrics, &theme, 40.0);
        let cpu = layout
            .cells
            .iter()
            .find(|c| c.id == MetricId::CpuUsage)
            .unwrap();
        assert_eq!(cpu.severity, Severity::Warn);
        assert_eq!(cpu.value, "60.00%");
        let metrics = Metrics {
            cpu_usage: Some(5.0),
            ..Default::default()
        };
        let layout = compute(&cfg, &metrics, &theme, 40.0);
        let cpu = layout
            .cells
            .iter()
            .find(|c| c.id == MetricId::CpuUsage)
            .unwrap();
        assert_eq!(cpu.severity, Severity::Normal);
    }
}
