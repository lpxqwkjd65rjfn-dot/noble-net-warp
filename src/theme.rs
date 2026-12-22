//! Adaptive Linux TUI Design System (`theme.rs`, v3.0.0)
//! Built following the `linux-tui-design-system` specification:
//! - Automatic capability detection (TrueColor / 256-color / 16-color / NO_COLOR / UTF-8 / width)
//! - 5 eye-comfort SSH themes: Nord (default), Tokyo Night, Catppuccin Mocha, Cyber Neon, Mono (ASCII/NO_COLOR safe)
//! - Display-width-accurate Unicode rounded card boxes (`╭─╮│╰─╯`) with automatic ASCII fallback
//! - High-resolution 2x4 Unicode Braille chart renderer (`⠀..⣿`) and segmented gauges (`█▓▒░`)

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

static ACTIVE_THEME_ID: AtomicU8 = AtomicU8::new(255); // 255 = uninitialized

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Nord = 0,
    Tokyo = 1,
    Catppuccin = 2,
    Cyber = 3,
    Mono = 4,
}

impl ThemeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeKind::Nord => "nord",
            ThemeKind::Tokyo => "tokyo",
            ThemeKind::Catppuccin => "catppuccin",
            ThemeKind::Cyber => "cyber",
            ThemeKind::Mono => "mono",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ThemeKind::Nord => "Nord Arctic (комфортная)",
            ThemeKind::Tokyo => "Tokyo Night (ночная комфортная)",
            ThemeKind::Catppuccin => "Catppuccin Mocha (тёплая)",
            ThemeKind::Cyber => "Cyber Neon (контрастная)",
            ThemeKind::Mono => "Mono / ASCII (минимал SSH)",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "nord" | "arctic" | "default" => Some(ThemeKind::Nord),
            "tokyo" | "tokyonight" | "night" => Some(ThemeKind::Tokyo),
            "catppuccin" | "mocha" | "warm" => Some(ThemeKind::Catppuccin),
            "cyber" | "neon" | "hacker" => Some(ThemeKind::Cyber),
            "mono" | "ascii" | "plain" | "nocolor" => Some(ThemeKind::Mono),
            _ => None,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => ThemeKind::Nord,
            1 => ThemeKind::Tokyo,
            2 => ThemeKind::Catppuccin,
            3 => ThemeKind::Cyber,
            _ => ThemeKind::Mono,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            ThemeKind::Nord => ThemeKind::Tokyo,
            ThemeKind::Tokyo => ThemeKind::Catppuccin,
            ThemeKind::Catppuccin => ThemeKind::Cyber,
            ThemeKind::Cyber => ThemeKind::Mono,
            ThemeKind::Mono => ThemeKind::Nord,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    None,
    Ansi16,
    Ansi256,
    TrueColor,
}

#[derive(Debug, Clone, Copy)]
pub struct TerminalCaps {
    pub color_depth: ColorDepth,
    pub utf8: bool,
    pub width: usize,
}

impl TerminalCaps {
    pub fn detect() -> Self {
        let no_color = env::var_os("NO_COLOR").is_some();
        let term = env::var("TERM").unwrap_or_default().to_ascii_lowercase();
        let colorterm = env::var("COLORTERM").unwrap_or_default().to_ascii_lowercase();

        let color_depth = if no_color || term == "dumb" {
            ColorDepth::None
        } else if colorterm.contains("truecolor") || colorterm.contains("24bit") {
            ColorDepth::TrueColor
        } else if term.contains("256color") || term.contains("kitty") || term.contains("alacritty") || term.contains("wezterm") {
            ColorDepth::Ansi256
        } else {
            ColorDepth::Ansi16
        };

        let locale = env::var("LC_ALL")
            .or_else(|_| env::var("LC_CTYPE"))
            .or_else(|_| env::var("LANG"))
            .unwrap_or_else(|_| "UTF-8".into())
            .to_ascii_lowercase();
        let utf8 = locale.contains("utf") || locale.is_empty();

        let width = env::var("COLUMNS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(86)
            .clamp(72, 118);

        TerminalCaps {
            color_depth,
            utf8,
            width,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub kind: ThemeKind,
    pub caps: TerminalCaps,
    pub primary: &'static str,
    pub secondary: &'static str,
    pub accent: &'static str,
    pub ok: &'static str,
    pub warn: &'static str,
    pub err: &'static str,
    pub muted: &'static str,
    pub border: &'static str,
    pub bold: &'static str,
    pub reset: &'static str,
}

impl Theme {
    pub fn build(kind: ThemeKind, mut caps: TerminalCaps) -> Self {
        if kind == ThemeKind::Mono {
            caps.color_depth = ColorDepth::None;
        }
        match (kind, caps.color_depth) {
            (_, ColorDepth::None) => Theme {
                kind,
                caps,
                primary: "",
                secondary: "",
                accent: "",
                ok: "",
                warn: "",
                err: "",
                muted: "",
                border: "",
                bold: "",
                reset: "",
            },
            (ThemeKind::Nord, ColorDepth::TrueColor) => Theme {
                kind,
                caps,
                primary: "\x1b[38;2;136;192;208m",   // Nord8 Frost Cyan
                secondary: "\x1b[38;2;129;161;193m", // Nord9 Frost Blue
                accent: "\x1b[38;2;180;142;173m",    // Nord15 Aurora Purple
                ok: "\x1b[38;2;163;190;140m",        // Nord14 Aurora Green
                warn: "\x1b[38;2;235;203;139m",      // Nord13 Aurora Yellow
                err: "\x1b[38;2;191;97;106m",        // Nord11 Aurora Red
                muted: "\x1b[38;2;120;132;152m",     // Muted slate
                border: "\x1b[38;2;76;86;106m",      // Nord3 Polar Night
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            (ThemeKind::Tokyo, ColorDepth::TrueColor) => Theme {
                kind,
                caps,
                primary: "\x1b[38;2;122;162;247m",   // Tokyo Blue (#7aa2f7)
                secondary: "\x1b[38;2;125;207;255m", // Tokyo Cyan (#7dcfff)
                accent: "\x1b[38;2;187;154;247m",    // Tokyo Purple (#bb9af7)
                ok: "\x1b[38;2;158;206;106m",        // Tokyo Green (#9ece6a)
                warn: "\x1b[38;2;224;175;104m",      // Tokyo Amber (#e0af68)
                err: "\x1b[38;2;247;118;142m",       // Tokyo Rose (#f7768e)
                muted: "\x1b[38;2;120;124;153m",     // Tokyo Comment (#787c99)
                border: "\x1b[38;2;65;72;104m",      // Tokyo Border (#414868)
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            (ThemeKind::Catppuccin, ColorDepth::TrueColor) => Theme {
                kind,
                caps,
                primary: "\x1b[38;2;137;180;250m",   // Blue
                secondary: "\x1b[38;2;148;226;213m", // Teal
                accent: "\x1b[38;2;203;166;247m",    // Mauve
                ok: "\x1b[38;2;166;227;161m",        // Green
                warn: "\x1b[38;2;249;226;175m",      // Yellow
                err: "\x1b[38;2;243;139;168m",       // Red
                muted: "\x1b[38;2;147;153;178m",     // Overlay2
                border: "\x1b[38;2;88;91;112m",      // Surface2
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            (ThemeKind::Cyber, ColorDepth::TrueColor) => Theme {
                kind,
                caps,
                primary: "\x1b[38;2;0;240;255m",     // Electric Cyan
                secondary: "\x1b[38;2;90;160;255m",  // Hyper Blue
                accent: "\x1b[38;2;255;70;190m",     // Neon Magenta
                ok: "\x1b[38;2;57;255;140m",         // Acid Green
                warn: "\x1b[38;2;255;210;60m",       // Amber
                err: "\x1b[38;2;255;75;95m",         // Crimson
                muted: "\x1b[38;2;125;135;155m",
                border: "\x1b[38;2;70;110;140m",
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            (ThemeKind::Nord, ColorDepth::Ansi256) => Theme {
                kind,
                caps,
                primary: "\x1b[38;5;110m",
                secondary: "\x1b[38;5;67m",
                accent: "\x1b[38;5;139m",
                ok: "\x1b[38;5;108m",
                warn: "\x1b[38;5;180m",
                err: "\x1b[38;5;167m",
                muted: "\x1b[38;5;244m",
                border: "\x1b[38;5;240m",
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            (ThemeKind::Tokyo, ColorDepth::Ansi256) => Theme {
                kind,
                caps,
                primary: "\x1b[38;5;111m",
                secondary: "\x1b[38;5;117m",
                accent: "\x1b[38;5;141m",
                ok: "\x1b[38;5;149m",
                warn: "\x1b[38;5;179m",
                err: "\x1b[38;5;204m",
                muted: "\x1b[38;5;243m",
                border: "\x1b[38;5;239m",
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            (ThemeKind::Catppuccin, ColorDepth::Ansi256) => Theme {
                kind,
                caps,
                primary: "\x1b[38;5;111m",
                secondary: "\x1b[38;5;116m",
                accent: "\x1b[38;5;183m",
                ok: "\x1b[38;5;151m",
                warn: "\x1b[38;5;223m",
                err: "\x1b[38;5;211m",
                muted: "\x1b[38;5;246m",
                border: "\x1b[38;5;241m",
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            (ThemeKind::Cyber, ColorDepth::Ansi256) => Theme {
                kind,
                caps,
                primary: "\x1b[38;5;51m",
                secondary: "\x1b[38;5;75m",
                accent: "\x1b[38;5;206m",
                ok: "\x1b[38;5;84m",
                warn: "\x1b[38;5;220m",
                err: "\x1b[38;5;203m",
                muted: "\x1b[38;5;244m",
                border: "\x1b[38;5;67m",
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
            _ => Theme {
                // Safe 16-color fallback
                kind,
                caps,
                primary: "\x1b[36m",
                secondary: "\x1b[34m",
                accent: "\x1b[35m",
                ok: "\x1b[32m",
                warn: "\x1b[33m",
                err: "\x1b[31m",
                muted: "\x1b[90m",
                border: "\x1b[36m",
                bold: "\x1b[1m",
                reset: "\x1b[0m",
            },
        }
    }

    pub fn current() -> Self {
        let caps = TerminalCaps::detect();
        let kind = current_theme_kind(&caps);
        Theme::build(kind, caps)
    }

    pub fn use_unicode(&self) -> bool {
        self.caps.utf8 && self.kind != ThemeKind::Mono
    }

    pub fn pill(&self, active: bool, on_txt: &str, off_txt: &str) -> String {
        if active {
            let dot = if self.use_unicode() { "●" } else { "+" };
            format!("{}{} {}{}", self.ok, dot, on_txt, self.reset)
        } else {
            let dot = if self.use_unicode() { "○" } else { "-" };
            format!("{}{} {}{}", self.muted, dot, off_txt, self.reset)
        }
    }

    pub fn badge_warn(&self, txt: &str) -> String {
        let sym = if self.use_unicode() { "▲" } else { "!" };
        format!("{}{} {}{}", self.warn, sym, txt, self.reset)
    }

    pub fn badge_err(&self, txt: &str) -> String {
        let sym = if self.use_unicode() { "✖" } else { "x" };
        format!("{}{} {}{}", self.err, sym, txt, self.reset)
    }
}

fn theme_config_path() -> PathBuf {
    if let Ok(home) = env::var("HOME") {
        PathBuf::from(home).join(".config/noble-net/theme")
    } else {
        PathBuf::from("/etc/noble-net/theme")
    }
}

pub fn current_theme_kind(caps: &TerminalCaps) -> ThemeKind {
    if caps.color_depth == ColorDepth::None {
        return ThemeKind::Mono;
    }
    let cached = ACTIVE_THEME_ID.load(Ordering::Relaxed);
    if cached != 255 {
        return ThemeKind::from_u8(cached);
    }
    if let Ok(env_t) = env::var("NOBLE_THEME") {
        if let Some(k) = ThemeKind::parse(&env_t) {
            ACTIVE_THEME_ID.store(k as u8, Ordering::Relaxed);
            return k;
        }
    }
    if let Ok(saved) = fs::read_to_string(theme_config_path()) {
        if let Some(k) = ThemeKind::parse(&saved) {
            ACTIVE_THEME_ID.store(k as u8, Ordering::Relaxed);
            return k;
        }
    }
    ACTIVE_THEME_ID.store(ThemeKind::Nord as u8, Ordering::Relaxed);
    ThemeKind::Nord
}

pub fn set_active_theme(kind: ThemeKind, persist: bool) {
    ACTIVE_THEME_ID.store(kind as u8, Ordering::Relaxed);
    if persist {
        let p = theme_config_path();
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&p, kind.as_str());
    }
}

pub fn cycle_theme() -> ThemeKind {
    let caps = TerminalCaps::detect();
    let next = current_theme_kind(&caps).next();
    set_active_theme(next, true);
    next
}

/// Strips ANSI CSI escape sequences and returns visible character cell width.
pub fn visible_width(s: &str) -> usize {
    let mut width = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if let Some(&'[') = chars.peek() {
                let _ = chars.next();
                while let Some(nc) = chars.next() {
                    if ('@'..='~').contains(&nc) {
                        break;
                    }
                }
                continue;
            }
        }
        // Wide emoji / pictographs take ~2 columns in most modern terminals
        let cp = c as u32;
        if cp >= 0x1F300 {
            width += 2;
        } else {
            width += 1;
        }
    }
    width
}

/// Pads a string containing ANSI codes to a fixed visible width.
pub fn pad_visible(s: &str, target_width: usize) -> String {
    let w = visible_width(s);
    if w >= target_width {
        s.to_string()
    } else {
        format!("{}{}", s, " ".repeat(target_width - w))
    }
}

/// Renders a top rounded box border with an embedded title.
pub fn box_top(title: &str, width: usize, theme: &Theme) -> String {
    let (tl, tr, h) = if theme.use_unicode() {
        ("╭", "╮", "─")
    } else {
        ("+", "+", "-")
    };
    let inner = width.saturating_sub(2);
    if title.is_empty() {
        return format!("{}{}{}{}{}", theme.border, tl, h.repeat(inner), tr, theme.reset);
    }
    let label = format!(" {} ", title);
    let label_w = visible_width(&label);
    let rem = inner.saturating_sub(label_w + 1);
    format!(
        "{}{}{}{}{}{}{}{}{}{}",
        theme.border,
        tl,
        h,
        theme.bold,
        theme.primary,
        label,
        theme.reset,
        theme.border,
        h.repeat(rem),
        tr
    ) + theme.reset
}

/// Renders an internal horizontal divider with optional section label.
pub fn box_divider(title: &str, width: usize, theme: &Theme) -> String {
    let (ml, mr, h) = if theme.use_unicode() {
        ("├", "┤", "─")
    } else {
        ("+", "+", "-")
    };
    let inner = width.saturating_sub(2);
    if title.is_empty() {
        return format!("{}{}{}{}{}", theme.border, ml, h.repeat(inner), mr, theme.reset);
    }
    let label = format!(" {} ", title);
    let label_w = visible_width(&label);
    let rem = inner.saturating_sub(label_w + 1);
    format!(
        "{}{}{}{}{}{}{}{}{}{}{}",
        theme.border,
        ml,
        h,
        theme.bold,
        theme.accent,
        label,
        theme.reset,
        theme.border,
        h.repeat(rem),
        mr,
        theme.reset
    )
}

/// Renders a single framed line padded cleanly to `width`.
pub fn box_row(content: &str, width: usize, theme: &Theme) -> String {
    let v = if theme.use_unicode() { "│" } else { "|" };
    let inner = width.saturating_sub(4); // 1 border + 1 space on each side
    let padded = pad_visible(content, inner);
    format!(
        "{}{}{} {} {}{}{}",
        theme.border, v, theme.reset, padded, theme.border, v, theme.reset
    )
}

/// Renders a 2-column framed row with an inner subtle separator.
pub fn box_row_2col(left: &str, right: &str, width: usize, theme: &Theme) -> String {
    let v = if theme.use_unicode() { "│" } else { "|" };
    let inner = width.saturating_sub(4);
    let col_w = inner.saturating_sub(3) / 2;
    let right_w = inner.saturating_sub(col_w + 3);
    let l_pad = pad_visible(left, col_w);
    let r_pad = pad_visible(right, right_w);
    format!(
        "{}{}{} {} {}{}{} {} {}{}{}",
        theme.border, v, theme.reset, l_pad, theme.border, v, theme.reset, r_pad, theme.border, v, theme.reset
    )
}

/// Renders a bottom rounded box border.
pub fn box_bottom(width: usize, theme: &Theme) -> String {
    let (bl, br, h) = if theme.use_unicode() {
        ("╰", "╯", "─")
    } else {
        ("+", "+", "-")
    };
    let inner = width.saturating_sub(2);
    format!("{}{}{}{}{}", theme.border, bl, h.repeat(inner), br, theme.reset)
}

/// Renders a smooth segmented gauge bar (`█▓▒░` or `#..` in ASCII mode).
pub fn render_gauge(ratio: f64, width: usize, theme: &Theme) -> String {
    let clamped = ratio.max(0.0).min(1.0);
    let filled = (clamped * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    let color = if clamped >= 0.85 {
        theme.err
    } else if clamped >= 0.65 {
        theme.warn
    } else {
        theme.ok
    };
    if theme.use_unicode() {
        format!(
            "{}{}{}{}{}",
            color,
            "█".repeat(filled),
            theme.muted,
            "░".repeat(empty),
            theme.reset
        )
    } else {
        format!(
            "{}{}{}{}{}",
            color,
            "#".repeat(filled),
            theme.muted,
            ".".repeat(empty),
            theme.reset
        )
    }
}

/// Renders a high-resolution 2x4 dot-matrix Unicode Braille chart (or ASCII plot if non-UTF8).
/// Each character cell encodes 2 horizontal sample columns x 4 vertical pixel rows.
pub fn render_braille_chart(
    samples: &[f64],
    width_chars: usize,
    height_rows: usize,
    theme: &Theme,
) -> Vec<String> {
    let w = width_chars.max(4);
    let h = height_rows.max(1);
    let px_w = w * 2;
    let px_h = h * 4;

    if !theme.use_unicode() {
        // Clean ASCII fallback chart
        let mut grid = vec![vec![' '; w]; h];
        let max_v = samples
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(1.0_f64, f64::max);
        for (i, &val) in samples.iter().rev().take(w).enumerate() {
            let col = w - 1 - i;
            if val.is_finite() {
                let norm = (val / max_v).max(0.0).min(1.0);
                let r = ((1.0 - norm) * (h.saturating_sub(1)) as f64).round() as usize;
                grid[r.min(h - 1)][col] = '*';
            } else {
                grid[h - 1][col] = 'x';
            }
        }
        return grid
            .into_iter()
            .map(|row| row.into_iter().collect())
            .collect();
    }

    // Braille dot bitmasks for (col 0..2, row 0..4 top-to-bottom):
    const DOT_MASK: [[u8; 4]; 2] = [
        [0x01, 0x02, 0x04, 0x40], // left column: dots 1,2,3,7
        [0x08, 0x10, 0x20, 0x80], // right column: dots 4,5,6,8
    ];

    let mut cells = vec![vec![0u8; w]; h];
    let max_v = samples
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(1.0_f64, f64::max);

    let count = samples.len().min(px_w);
    let start_idx = samples.len().saturating_sub(count);
    let x_offset = px_w - count;

    for (i, &val) in samples[start_idx..].iter().enumerate() {
        let px = x_offset + i;
        let char_x = px / 2;
        let sub_x = px % 2;
        if !val.is_finite() {
            // Mark bottom dot for packet loss
            cells[h - 1][char_x] |= DOT_MASK[sub_x][3];
            continue;
        }
        let norm = (val / max_v).max(0.0).min(1.0);
        let top_py = ((1.0 - norm) * (px_h.saturating_sub(1)) as f64).round() as usize;
        // Fill vertical bar from top_py down to bottom for crisp area-curve legibility
        for py in top_py..px_h {
            let char_y = py / 4;
            let sub_y = py % 4;
            cells[char_y][char_x] |= DOT_MASK[sub_x][sub_y];
        }
    }

    cells
        .into_iter()
        .map(|row| {
            let mut s = String::with_capacity(w * 3 + 16);
            s.push_str(theme.primary);
            for mask in row {
                let ch = std::char::from_u32(0x2800 + mask as u32).unwrap_or(' ');
                s.push(ch);
            }
            s.push_str(theme.reset);
            s
        })
        .collect()
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("set") => {
            let raw = args.get(1).map(|s| s.as_str()).unwrap_or("nord");
            match ThemeKind::parse(raw) {
                Some(k) => {
                    set_active_theme(k, true);
                    let t = Theme::current();
                    println!(
                        "{}[OK]{} Тема интерфейса переключена на: {}{}{}",
                        t.ok, t.reset, t.primary, k.display_name(), t.reset
                    );
                    0
                }
                None => {
                    eprintln!("Неизвестная тема '{}'. Доступны: nord, tokyo, catppuccin, cyber, mono", raw);
                    2
                }
            }
        }
        Some("cycle") => {
            let next = cycle_theme();
            println!("Активная тема: {}", next.display_name());
            0
        }
        _ => {
            let t = Theme::current();
            println!(
                "{}Текущая тема:{} {} | Терминал: {:?}, UTF-8={}, ширина={} cols",
                t.bold,
                t.reset,
                t.kind.display_name(),
                t.caps.color_depth,
                t.caps.utf8,
                t.caps.width
            );
            println!("Использование: noble-net theme <status | set <nord|tokyo|catppuccin|cyber|mono> | cycle>");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_width_ignores_ansi_and_aligns_boxes() {
        let colored = "\x1b[38;2;136;192;208mПривет\x1b[0m";
        assert_eq!(visible_width(colored), 6);

        let caps = TerminalCaps {
            color_depth: ColorDepth::TrueColor,
            utf8: true,
            width: 80,
        };
        let t = Theme::build(ThemeKind::Nord, caps);
        let top = box_top("NOBLE-NET v3.0", 80, &t);
        let row = box_row("Тест выравнивания", 80, &t);
        let bot = box_bottom(80, &t);
        assert_eq!(visible_width(&top), 80);
        assert_eq!(visible_width(&row), 80);
        assert_eq!(visible_width(&bot), 80);
    }

    #[test]
    fn mono_theme_emits_zero_ansi_and_ascii_braille_fallback() {
        let caps = TerminalCaps {
            color_depth: ColorDepth::None,
            utf8: false,
            width: 80,
        };
        let t = Theme::build(ThemeKind::Mono, caps);
        let top = box_top("MONO", 60, &t);
        assert!(!top.contains('\x1b'));
        assert!(top.starts_with('+'));

        let chart = render_braille_chart(&[10.0, 25.0, 50.0, 80.0], 8, 2, &t);
        assert_eq!(chart.len(), 2);
        assert!(chart.iter().any(|r| r.contains('*')));
    }

    #[test]
    fn braille_chart_renders_unicode_braille_cells() {
        let caps = TerminalCaps {
            color_depth: ColorDepth::TrueColor,
            utf8: true,
            width: 80,
        };
        let t = Theme::build(ThemeKind::Catppuccin, caps);
        let chart = render_braille_chart(&[5.0, 15.0, 30.0, 60.0, 90.0, 45.0], 10, 3, &t);
        assert_eq!(chart.len(), 3);
        let joined = chart.join("");
        assert!(joined.chars().any(|c| ('\u{2800}'..='\u{28FF}').contains(&c)));
    }
}
