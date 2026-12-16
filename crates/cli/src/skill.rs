use crate::{
    settings::{Language, home_dir},
    terminal::{Screen, Tone::*},
    ui::{safe, text},
};
use anyhow::Result;
use ruxhop_client::installation::{SKILL_TARGETS, Skills};
use serde_json::Value;

pub fn run(target: &str, machine: bool, lang: Language) -> Result<u8> {
    let home = home_dir()?;
    let skills = Skills::new(&home);
    let listing = target == "status";
    let reply = if listing {
        skills.status()?
    } else {
        skills.install(target).map_err(|err| {
            let reason = if err.to_string() == "conflict" {
                "skillConflict"
            } else {
                "skillInstall"
            };
            err.context(reason)
        })?
    };
    if machine {
        crate::output(reply);
    } else {
        let screen = Screen::out();
        if listing {
            println!("{}", screen.section("RuxHop Agent Skill", ""));
            for key in SKILL_TARGETS {
                print_entry(screen, lang, key, &reply[key]);
            }
        } else {
            print_entry(screen, lang, target, &reply);
            if reply["changed"] == true {
                println!(
                    "{}",
                    screen.paint(
                        Quiet,
                        lang.t(
                            "  请在新的 Agent 会话中使用",
                            "  Start a new agent conversation to use the skill"
                        )
                    )
                );
            }
        }
    }
    Ok(0)
}

fn print_entry(t: Screen, l: Language, target: &str, entry: &Value) {
    let label = match target {
        "global" => l.t("全局", "Global"),
        "codex" => "Codex",
        "claude" => "Claude Code",
        _ => target,
    };
    let (tone, state) = match text(&entry["kind"]) {
        "current" => (Good, l.t("已安装", "Installed")),
        "viaGlobal" => (Good, l.t("全局可用", "Available globally")),
        "older" => (Warning, l.t("有更新", "Update available")),
        "conflict" => (Warning, l.t("已存在其他版本", "Existing file")),
        _ => (Quiet, l.t("未安装", "Not installed")),
    };
    println!("  {}  {}", t.paint(Title, label), t.paint(tone, state));
    println!("  {}", t.paint(Quiet, safe(text(&entry["path"]))));
}
