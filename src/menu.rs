//! 平台无关的右键菜单模型：菜单项生成与配置动作应用。

use crate::config::{Config, LayoutMode, ThemeName};
use crate::metrics::MetricId;

pub const REFRESH_CHOICES: [u32; 4] = [500, 1000, 2000, 5000];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    ToggleMetric(MetricId),
    SetLayout(LayoutMode),
    SetTheme(ThemeName),
    SetRefreshMs(u32),
    ToggleAutostart,
    OpenConfig,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItemKind {
    Checkbox(bool),
    Radio(bool),
    Action,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub action: MenuAction,
    pub kind: MenuItemKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOutcome {
    Noop,
    Changed,
}

/// 指标在菜单里的中文名称。
pub fn metric_menu_label(id: MetricId) -> &'static str {
    match id {
        MetricId::CpuUsage => "CPU 使用率",
        MetricId::CpuFreq => "CPU 频率",
        MetricId::GpuUsage => "GPU 使用率",
        MetricId::GpuTemp => "GPU 温度",
        MetricId::MemUsage => "内存占用率",
        MetricId::NetUp => "网络上行",
        MetricId::NetDown => "网络下行",
        MetricId::CpuTemp => "CPU 温度",
        MetricId::DiskTemp => "磁盘温度",
    }
}

fn refresh_label(ms: u32) -> String {
    let secs = match ms {
        500 => "0.5".to_string(),
        1000 => "1".to_string(),
        2000 => "2".to_string(),
        5000 => "5".to_string(),
        other => format!("{:.1}", other as f32 / 1000.0),
    };
    format!("刷新间隔 {secs} 秒")
}

fn item(label: impl Into<String>, action: MenuAction, kind: MenuItemKind) -> MenuEntry {
    MenuEntry::Item(MenuItem {
        label: label.into(),
        action,
        kind,
    })
}

/// 生成完整右键菜单项（按显示顺序）。
pub fn build_menu(config: &Config, autostart: bool) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    for id in config.items.normalized_order() {
        entries.push(item(
            metric_menu_label(id),
            MenuAction::ToggleMetric(id),
            MenuItemKind::Checkbox(config.items.is_enabled(id)),
        ));
    }
    entries.push(MenuEntry::Separator);

    let one_row = config.general.layout == LayoutMode::OneRow;
    entries.push(item("单行显示", MenuAction::SetLayout(LayoutMode::OneRow), MenuItemKind::Radio(one_row)));
    entries.push(item("双行显示", MenuAction::SetLayout(LayoutMode::TwoRows), MenuItemKind::Radio(!one_row)));
    entries.push(MenuEntry::Separator);

    let light = config.style.theme == ThemeName::Light;
    entries.push(item("浅色主题", MenuAction::SetTheme(ThemeName::Light), MenuItemKind::Radio(light)));
    entries.push(item("深色主题", MenuAction::SetTheme(ThemeName::Dark), MenuItemKind::Radio(!light)));
    entries.push(MenuEntry::Separator);

    for ms in REFRESH_CHOICES {
        entries.push(item(
            refresh_label(ms),
            MenuAction::SetRefreshMs(ms),
            MenuItemKind::Radio(config.general.refresh_ms == ms),
        ));
    }
    entries.push(MenuEntry::Separator);

    entries.push(item("开机自启", MenuAction::ToggleAutostart, MenuItemKind::Checkbox(autostart)));
    entries.push(MenuEntry::Separator);

    entries.push(item("打开配置文件", MenuAction::OpenConfig, MenuItemKind::Action));
    entries.push(item("退出", MenuAction::Quit, MenuItemKind::Action));
    entries
}

/// 应用只影响配置的菜单动作；平台专属动作（自启/打开配置/退出）返回 Noop 由平台层处理。
pub fn apply_config_action(action: &MenuAction, config: &mut Config) -> MenuOutcome {
    match action {
        MenuAction::ToggleMetric(id) => {
            let next = !config.items.is_enabled(*id);
            if config.items.set_enabled(*id, next) {
                MenuOutcome::Changed
            } else {
                MenuOutcome::Noop
            }
        }
        MenuAction::SetLayout(layout) => {
            if config.general.layout == *layout {
                MenuOutcome::Noop
            } else {
                config.general.layout = *layout;
                MenuOutcome::Changed
            }
        }
        MenuAction::SetTheme(theme) => {
            if config.style.theme == *theme {
                MenuOutcome::Noop
            } else {
                config.style.theme = *theme;
                MenuOutcome::Changed
            }
        }
        MenuAction::SetRefreshMs(ms) => {
            let ms = (*ms).clamp(200, 10_000);
            if config.general.refresh_ms == ms {
                MenuOutcome::Noop
            } else {
                config.general.refresh_ms = ms;
                MenuOutcome::Changed
            }
        }
        MenuAction::ToggleAutostart | MenuAction::OpenConfig | MenuAction::Quit => MenuOutcome::Noop,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, LayoutMode, ThemeName};

    fn items(entries: &[MenuEntry]) -> Vec<&MenuItem> {
        entries
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item(it) => Some(it),
                MenuEntry::Separator => None,
            })
            .collect()
    }

    fn find<'a>(entries: &'a [MenuEntry], action: &MenuAction) -> Option<&'a MenuItem> {
        items(entries).into_iter().find(|it| &it.action == action)
    }

    #[test]
    fn menu_contains_all_metrics_with_state() {
        let cfg = Config::default();
        let menu = build_menu(&cfg, false);
        let metric_items: Vec<&MenuItem> = items(&menu)
            .into_iter()
            .filter(|it| matches!(it.action, MenuAction::ToggleMetric(_)))
            .collect();
        assert_eq!(metric_items.len(), 9);
        for it in &metric_items {
            let MenuAction::ToggleMetric(id) = it.action else { unreachable!() };
            match it.kind {
                MenuItemKind::Checkbox(checked) => assert_eq!(checked, cfg.items.is_enabled(id)),
                _ => panic!("指标项应为 Checkbox"),
            }
        }
        let cpu_temp = find(&menu, &MenuAction::ToggleMetric(MetricId::CpuTemp)).unwrap();
        assert_eq!(cpu_temp.kind, MenuItemKind::Checkbox(false));
        assert_eq!(cpu_temp.label, "CPU 温度");
        let cpu_usage = find(&menu, &MenuAction::ToggleMetric(MetricId::CpuUsage)).unwrap();
        assert_eq!(cpu_usage.kind, MenuItemKind::Checkbox(true));
        assert_eq!(cpu_usage.label, "CPU 使用率");
    }

    #[test]
    fn menu_contains_layout_theme_refresh_and_actions() {
        let cfg = Config::default();
        let menu = build_menu(&cfg, true);
        assert_eq!(
            find(&menu, &MenuAction::SetLayout(LayoutMode::OneRow)).unwrap().kind,
            MenuItemKind::Radio(false)
        );
        assert_eq!(
            find(&menu, &MenuAction::SetLayout(LayoutMode::TwoRows)).unwrap().kind,
            MenuItemKind::Radio(true)
        );
        assert_eq!(
            find(&menu, &MenuAction::SetTheme(ThemeName::Light)).unwrap().kind,
            MenuItemKind::Radio(true)
        );
        assert_eq!(
            find(&menu, &MenuAction::SetTheme(ThemeName::Dark)).unwrap().kind,
            MenuItemKind::Radio(false)
        );
        for ms in REFRESH_CHOICES {
            let it = find(&menu, &MenuAction::SetRefreshMs(ms)).unwrap();
            assert_eq!(it.kind, MenuItemKind::Radio(ms == 1000));
        }
        assert_eq!(
            find(&menu, &MenuAction::ToggleAutostart).unwrap().kind,
            MenuItemKind::Checkbox(true)
        );
        assert!(find(&menu, &MenuAction::OpenConfig).is_some());
        assert!(find(&menu, &MenuAction::Quit).is_some());
        assert!(menu.iter().any(|e| *e == MenuEntry::Separator));
        // 菜单项总数：9 指标 + 2 布局 + 2 主题 + 4 刷新 + 自启 + 打开配置 + 退出 = 20
        assert_eq!(items(&menu).len(), 20);
    }

    #[test]
    fn toggle_metric_changes_config() {
        let mut cfg = Config::default();
        assert_eq!(
            apply_config_action(&MenuAction::ToggleMetric(MetricId::CpuUsage), &mut cfg),
            MenuOutcome::Changed
        );
        assert!(!cfg.items.cpu_usage);
        assert_eq!(
            apply_config_action(&MenuAction::ToggleMetric(MetricId::CpuTemp), &mut cfg),
            MenuOutcome::Changed
        );
        assert!(cfg.items.cpu_temp);
    }

    #[test]
    fn toggle_last_metric_is_rejected() {
        let mut cfg = Config::default();
        for id in MetricId::ALL {
            if id != MetricId::DiskTemp {
                cfg.items.set_enabled(id, false);
            }
        }
        assert_eq!(
            apply_config_action(&MenuAction::ToggleMetric(MetricId::DiskTemp), &mut cfg),
            MenuOutcome::Noop
        );
        assert!(cfg.items.is_enabled(MetricId::DiskTemp));
    }

    #[test]
    fn layout_theme_refresh_actions() {
        let mut cfg = Config::default();
        assert_eq!(
            apply_config_action(&MenuAction::SetLayout(LayoutMode::OneRow), &mut cfg),
            MenuOutcome::Changed
        );
        assert_eq!(cfg.general.layout, LayoutMode::OneRow);
        assert_eq!(
            apply_config_action(&MenuAction::SetLayout(LayoutMode::OneRow), &mut cfg),
            MenuOutcome::Noop
        );
        assert_eq!(
            apply_config_action(&MenuAction::SetTheme(ThemeName::Dark), &mut cfg),
            MenuOutcome::Changed
        );
        assert_eq!(cfg.style.theme, ThemeName::Dark);
        assert_eq!(
            apply_config_action(&MenuAction::SetRefreshMs(500), &mut cfg),
            MenuOutcome::Changed
        );
        assert_eq!(cfg.general.refresh_ms, 500);
    }

    #[test]
    fn platform_actions_are_noop_for_config() {
        let mut cfg = Config::default();
        let before = cfg.clone();
        for action in [
            MenuAction::ToggleAutostart,
            MenuAction::OpenConfig,
            MenuAction::Quit,
        ] {
            assert_eq!(apply_config_action(&action, &mut cfg), MenuOutcome::Noop);
        }
        assert_eq!(cfg, before);
    }
}
