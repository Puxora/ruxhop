use serde::{Deserialize, Serialize};
use std::env;
pub struct TerminalOptions {
    pub dynamic: bool,
    pub color: bool,
    pub rich: bool,
}

pub fn terminal_options() -> TerminalOptions {
    let term = env::var("TERM").unwrap_or_default();
    TerminalOptions {
        dynamic: term != "dumb",
        color: env::var_os("NO_COLOR").is_none(),
        rich: cfg!(windows) || term.contains("256color") || env::var_os("COLORTERM").is_some(),
    }
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Language {
    #[serde(rename = "zh-CN")]
    Zh,
    #[serde(rename = "en-US")]
    En,
}

impl Language {
    pub fn detect() -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| env::var(k).ok().filter(|s| !s.is_empty()))
            .unwrap_or_default();
        if locale.starts_with("en") {
            Self::En
        } else {
            Self::Zh
        }
    }
    pub fn t<'a>(self, zh: &'a str, en: &'a str) -> &'a str {
        if self == Self::Zh { zh } else { en }
    }
}
