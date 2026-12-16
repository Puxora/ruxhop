//! Terminal-only formatting. Untrusted labels are cleaned before any ANSI is added.
use crate::{settings, ui::safe};
use console::{Term, measure_text_width, truncate_str};
use std::io::{self, IsTerminal, Write};

#[derive(Clone, Copy)]
pub enum Tone {
    Brand,
    Title,
    Id,
    Host,
    Good,
    Direct,
    Warning,
    Bad,
    Quiet,
}
use Tone::*;

#[derive(Clone, Copy)]
pub struct Screen {
    pub width: usize,
    pub height: usize,
    pub live: bool,
    pub color: bool,
    pub rich: bool,
}

impl Screen {
    pub fn out() -> Self {
        Self::new(Term::stdout(), false)
    }
    pub fn err() -> Self {
        Self::new(Term::stderr(), true)
    }
    fn new(term: Term, stderr: bool) -> Self {
        let opts = settings::terminal_options();
        let interactive = term.is_term() && io::stdout().is_terminal();
        let live = interactive && opts.dynamic;
        let (height, width) = term.size_checked().unwrap_or((24, 92));
        let color = live
            && opts.color
            && if stderr {
                console::colors_enabled_stderr()
            } else {
                console::colors_enabled()
            };
        Self {
            width: usize::from(width).saturating_sub(1).clamp(1, 112),
            height: usize::from(height),
            color,
            live,
            rich: opts.rich,
        }
    }
    pub fn paint(&self, tone: Tone, value: impl AsRef<str>) -> String {
        let s = value.as_ref();
        if !self.color || s.is_empty() {
            return s.into();
        }
        let code = match tone {
            Brand if self.rich => "1;38;5;208",
            Brand => "1;33",
            Title => "1",
            Id => "36",
            Host => "1;35",
            Good => "1;32",
            Direct => "1;34",
            Warning => "1;33",
            Bad => "1;31",
            Quiet => "2",
        };
        format!("\x1b[{code}m{s}\x1b[0m")
    }
    pub fn line(&self, s: impl AsRef<str>) -> String {
        let s = s.as_ref();
        if measure_text_width(s) <= self.width {
            return s.into();
        }
        let mut result = truncate_str(s, self.width, "…").into_owned();
        if self.color {
            result.push_str("\x1b[0m");
        }
        result
    }
    pub fn section(&self, name: &str, info: &str) -> String {
        let spaces = self
            .width
            .saturating_sub(measure_text_width(name) + measure_text_width(info) + 4);
        self.line(format!(
            "{} {} {} {}",
            self.paint(Brand, "◆"),
            self.paint(
                if name.starts_with("RuxHop") {
                    Brand
                } else {
                    Title
                },
                name
            ),
            self.paint(Quiet, "─".repeat(spaces)),
            info
        ))
    }
    pub fn field(&self, label: &str, detail: impl AsRef<str>) -> String {
        self.line(format!(
            "  {}  {}",
            self.paint(Quiet, cell(label, 10)),
            detail.as_ref()
        ))
    }
}

pub fn cell(value: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let clean = safe(value);
    let value = truncate_str(&clean, width, "…");
    format!(
        "{}{}",
        value,
        " ".repeat(width.saturating_sub(measure_text_width(&value)))
    )
}

pub fn feedback(tone: Tone, msg: &str) {
    let t = Screen::err();
    let mark = match tone {
        Good => "✓",
        Bad => "×",
        Warning => "!",
        _ => "◆",
    };
    eprintln!("{}", t.line(format!("{} {}", t.paint(tone, mark), msg)));
}

/// Redraw only the rows reserved by this view. No alternate screen or hidden cursor.
#[derive(Default)]
pub struct Frame {
    rows: usize,
    width: usize,
}
impl Frame {
    pub fn draw(&mut self, t: Screen, lines: &[String]) {
        if !t.live {
            return;
        }
        let mut output = self.erase(t);
        let count = lines.len().min(t.height.saturating_sub(1));
        for line in &lines[..count] {
            output.push_str(&t.line(line));
            output.push('\n');
        }
        self.rows = count;
        self.width = t.width;
        let mut writer = io::stderr().lock();
        let _ = writer.write_all(output.as_bytes());
        let _ = writer.flush();
    }
    fn erase(&mut self, t: Screen) -> String {
        let count = std::mem::take(&mut self.rows);
        if count == 0 || self.width != t.width || count >= t.height {
            return String::new();
        }
        "\x1b[1A\r\x1b[2K".repeat(count)
    }
    pub fn clear(&mut self) {
        if self.rows != 0 {
            let s = self.erase(Screen::err());
            let _ = io::stderr().write_all(s.as_bytes());
        }
    }
}
impl Drop for Frame {
    fn drop(&mut self) {
        self.clear();
    }
}
