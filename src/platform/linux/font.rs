//! Linux 字体加载与软件光栅化绘制（fontdue + 系统 CJK 字体）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use fontdue::{Font, FontSettings, Metrics};

use crate::metrics::Rgb;

const CANDIDATE_FONTS: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
];

pub struct FontManager {
    font: Font,
    pub px: f32,
    pub ascent: f32,
    pub descent: f32, // 正数
    glyph_cache: HashMap<(char, u32), (Metrics, Vec<u8>)>,
}

impl FontManager {
    /// 加载中文字体：`font_path` 优先，其次候选路径，最后扫描 /usr/share/fonts。
    pub fn load(font_path: &str, px: f32) -> Result<Self, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if !font_path.trim().is_empty() {
            candidates.push(PathBuf::from(font_path.trim()));
        }
        for path in CANDIDATE_FONTS {
            candidates.push(PathBuf::from(path));
        }
        candidates.extend(scan_fonts(Path::new("/usr/share/fonts"), 0));

        for path in candidates {
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            if let Some(font) = load_cjk_face(data, px) {
                let line = font.horizontal_line_metrics(px);
                let (ascent, descent) = match line {
                    Some(l) => (l.ascent, l.descent.abs()),
                    None => (px * 0.8, px * 0.2),
                };
                return Ok(Self {
                    font,
                    px,
                    ascent,
                    descent,
                    glyph_cache: HashMap::new(),
                });
            }
        }
        Err("未找到可用的中文字体，请安装 fonts-noto-cjk（Debian/Ubuntu: sudo apt install fonts-noto-cjk）或在配置 [linux] font_path 指定字体文件".to_string())
    }

    /// 文本像素宽度（逐字 advance_width 求和）。
    pub fn measure(&mut self, text: &str) -> f32 {
        let mut w = 0.0;
        for ch in text.chars() {
            w += self.font.metrics(ch, self.px).advance_width;
        }
        w
    }

    /// 把文本绘制到 RGBA 缓冲（alpha blend）。
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        buf: &mut [u8],
        buf_w: usize,
        buf_h: usize,
        x: f32,
        baseline_y: f32,
        text: &str,
        color: Rgb,
    ) {
        let mut pen_x = x;
        let px_key = self.px.to_bits();
        for ch in text.chars() {
            let key = (ch, px_key);
            if !self.glyph_cache.contains_key(&key) {
                let (m, bitmap) = self.font.rasterize(ch, self.px);
                self.glyph_cache.insert(key, (m, bitmap));
            }
            let Some((m, bitmap)) = self.glyph_cache.get(&key) else {
                continue;
            };
            let gx = pen_x.round() as i32 + m.xmin;
            let gy = baseline_y.round() as i32 - m.ymin - m.height as i32;
            for row in 0..m.height {
                let py = gy + row as i32;
                if py < 0 || py >= buf_h as i32 {
                    continue;
                }
                for col in 0..m.width {
                    let a = bitmap[row * m.width + col];
                    if a == 0 {
                        continue;
                    }
                    let px_x = gx + col as i32;
                    if px_x < 0 || px_x >= buf_w as i32 {
                        continue;
                    }
                    let idx = (py as usize * buf_w + px_x as usize) * 4;
                    blend_pixel(&mut buf[idx..idx + 4], color, a);
                }
            }
            pen_x += m.advance_width;
        }
    }
}

fn blend_pixel(dst: &mut [u8], color: Rgb, alpha: u8) {
    let sa = alpha as u32;
    let inv = 255 - sa;
    dst[0] = ((color.r as u32 * sa + dst[0] as u32 * inv) / 255) as u8;
    dst[1] = ((color.g as u32 * sa + dst[1] as u32 * inv) / 255) as u8;
    dst[2] = ((color.b as u32 * sa + dst[2] as u32 * inv) / 255) as u8;
    dst[3] = 255;
}

fn is_ttc(data: &[u8]) -> bool {
    data.len() >= 4 && &data[0..4] == b"ttcf"
}

/// 尝试加载字体；TTC 集合自动挑选能渲染汉字“中”的 face。
fn load_cjk_face(data: Vec<u8>, px: f32) -> Option<Font> {
    let attempts: u32 = if is_ttc(&data) { 16 } else { 1 };
    for index in 0..attempts {
        let settings = FontSettings {
            collection_index: index,
            scale: 40.0,
            ..Default::default()
        };
        if let Ok(font) = Font::from_bytes(data.clone(), settings) {
            let (m, bitmap) = font.rasterize('中', px);
            if m.width > 0 && bitmap.iter().any(|&a| a > 0) {
                return Some(font);
            }
        }
    }
    None
}

/// 兜底扫描字体目录（最多 4 层），查找常见中文字体文件名。
fn scan_fonts(dir: &Path, depth: u32) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if depth > 4 {
        return out;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(scan_fonts(&path, depth + 1));
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_ascii_lowercase();
            let is_font = lower.ends_with(".ttf") || lower.ends_with(".ttc") || lower.ends_with(".otf");
            let is_cjk = lower.contains("notosanscjk")
                || lower.contains("notosanssc")
                || lower.contains("wqy")
                || lower.contains("sourcehansans")
                || lower.contains("droidsansfallback")
                || lower.contains("cjk");
            if is_font && is_cjk {
                out.push(path);
            }
        }
    }
    out
}
