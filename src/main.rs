//! sysmon-bar 入口：CLI 解析、--check 模式与平台启动。

use std::path::PathBuf;
use std::time::Duration;

use sysmon_bar::collector::Collector;
use sysmon_bar::config::{self, Config};
use sysmon_bar::format::format_value;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_usage() {
    println!("sysmon-bar {VERSION}");
    println!("轻量级任务栏/面板系统监控条");
    println!();
    println!("用法:");
    println!("  sysmon-bar [--config <path>]          启动监控条");
    println!("  sysmon-bar --check [--config <path>]  采集一次并打印指标后退出");
    println!("  sysmon-bar --help                     显示帮助");
    println!("  sysmon-bar --version                  显示版本");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config_path: Option<PathBuf> = None;
    let mut check = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_usage();
                std::process::exit(0);
            }
            "--version" | "-V" => {
                println!("sysmon-bar {VERSION}");
                std::process::exit(0);
            }
            "--check" => check = true,
            "--config" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("错误：--config 需要一个路径参数");
                    print_usage();
                    std::process::exit(1);
                }
                config_path = Some(PathBuf::from(&args[i]));
            }
            other => {
                eprintln!("错误：未知参数 {other}");
                print_usage();
                std::process::exit(1);
            }
        }
        i += 1;
    }

    let path = config_path.unwrap_or_else(Config::default_config_path);
    let loaded = config::load_or_create(&path);
    let config = loaded.config;

    if check {
        let mut collector = Collector::new();
        // 等待一小段时间让 CPU 使用率/网速 delta 有有效采样
        std::thread::sleep(Duration::from_millis(250));
        let metrics = collector.update();
        for id in config.items.enabled_ids() {
            println!("{}={}", id.key(), format_value(id, metrics.get(id)));
        }
        std::process::exit(0);
    }

    let code = sysmon_bar::platform::run(config, path);
    std::process::exit(code);
}
