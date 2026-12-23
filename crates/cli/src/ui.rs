use crate::settings::Language;
use crate::terminal::{Screen, Tone::Bad, feedback};
use anyhow::{Context, Result, bail, ensure};
use dialoguer::theme::ColorfulTheme;
use serde_json::{Value, json};
use std::io::{self, IsTerminal};

pub fn code(err: &anyhow::Error) -> String {
    match err.to_string().as_str() {
        key @ ("home" | "socketPath" | "privateDir" | "identity" | "config" | "notLoggedIn"
        | "inbox" | "ambiguous" | "collision" | "noTarget" | "terminal" | "login"
        | "service" | "foreground" | "noService" | "allow" | "sendFailed" | "protected"
        | "updateRate" | "finished" | "noTransfers" | "desktopOffline"
        | "controlDisabled" | "forbidden" | "taskMissing" | "detachUnavailable"
        | "skillConflict" | "skillInstall" | "oldService") => key.to_owned(),
        _ => ruxhop_core::Engine::public_error(err),
    }
}

pub fn problem(lang: Language, key: &str) -> &str {
    let (cn, en) = match key {
        "skillConflict" => (
            "已有不同的 Skill，已保留原文件。使用 ruxhop skill status 查看路径",
            "Different skill already present. File preserved. Run ruxhop skill status to see its path",
        ),
        "skillInstall" => (
            "无法安装 Skill，请检查用户目录的写入权限",
            "Could not install the skill. Check write access to your home directory",
        ),
        "home" => (
            "请检查 HOME 和 RUXHOP_HOME 绝对路径",
            "Check HOME and RUXHOP_HOME absolute paths",
        ),
        "identity" => (
            "身份密钥缺失、损坏或权限异常，请恢复原密钥并检查 0600 权限",
            "Restore the original identity key and check its 0600 permissions",
        ),
        "privateDir" => (
            "请使用自己拥有的独立状态目录，权限为 0700",
            "Use a private state directory owned by you with mode 0700",
        ),
        "socketPath" => (
            "状态目录路径太长，请缩短 RUXHOP_HOME",
            "Use a shorter RUXHOP_HOME path",
        ),
        "config" => (
            "配置无效，请检查路径与文件大小限制",
            "Check directory and size settings",
        ),
        "inbox" => (
            "无法访问接收目录，请检查路径和权限",
            "Check inbox path and permissions",
        ),
        "desktopOffline" => (
            "请先启动 RuxHop 桌面端，保持托盘运行",
            "Start the RuxHop desktop app and keep it running",
        ),
        "controlDisabled" => (
            "请在桌面端「设置 → AI 与命令行」开启命令行控制",
            "Enable CLI control in Settings → AI & CLI",
        ),
        "forbidden" => (
            "当前操作未获授权，请检查桌面端「AI 与命令行」",
            "Action not allowed. Check desktop AI & CLI permissions",
        ),
        "taskMissing" => (
            "找不到该任务，请检查任务 ID 或查看历史记录",
            "Task not found. Check the ID or history",
        ),
        "detachUnavailable" => (
            "需运行新版后台，请执行 ruxhop start 或 ruxhop restart",
            "Start or restart the updated service first",
        ),
        "invalid" => ("参数无效，使用 -h 查看帮助", "Invalid argument, see -h"),
        "updateRate" => (
            "GitHub 版本查询已达到请求上限，请稍后重试",
            "GitHub release check rate limit reached, please try again later",
        ),
        "allow" if !cfg!(target_os = "linux") => (
            "请先在桌面端关闭全局自动收件，再修改设备名单",
            "Turn off global auto-receive in the desktop app before editing the list",
        ),
        "allow" => (
            "当前未使用自动接收名单，请先运行 ruxhop config set auto-receive selected",
            "Enable the list first with ruxhop config set auto-receive selected",
        ),
        "service" => (
            "后台服务启动失败，请检查 systemd 用户日志或使用 receive 前台运行",
            "Check the user service journal or run receive in the foreground",
        ),
        "noService" => (
            "此环境无法配置用户级 systemd 自启动",
            "User systemd autostart is unavailable in this environment",
        ),
        "foreground" => ("请先退出前台接收模式", "Exit foreground receive mode first"),
        "notRunning" => ("后台服务未运行", "Service is not running"),
        "ambiguous" => (
            "匹配到多台设备，请使用完整设备 ID",
            "Several matches, specify a full device ID",
        ),
        "collision" => (
            "设备名与路径冲突，请用 --to 明确指定目标",
            "Device matches a local path, use --to",
        ),
        "noTarget" => (
            "请指定接收设备，例如 send --to ID FILE",
            "Specify the destination with send --to ID FILE",
        ),
        "unknown" => (
            "找不到已授权的目标设备，请运行 ruxhop status",
            "Unknown device, run ruxhop status",
        ),
        "no_group" | "login" => (
            "请先登录设备中心或加入本地设备组",
            "Log in or join a local group first",
        ),
        "notLoggedIn" => ("尚未登录设备中心", "Not signed in to a device center"),
        "credentials" => (
            "账号、密码或一次性授权无效",
            "Invalid credentials or one-time grant",
        ),
        "address" => (
            "请输入 HTTPS 站点地址，不含额外路径",
            "Use an HTTPS origin without a path",
        ),
        "loginGrant" | "invite" => ("邀请或授权格式无效", "Invalid invitation or grant"),
        "name" => ("设备名称无效", "Invalid device name"),
        "centerOffline" => ("设备中心暂时无法访问", "Device center unavailable"),
        "centerTimeout" => (
            "连接设备中心超时，请重试",
            "The device center took too long to respond. Try again.",
        ),
        "removed" => ("设备已被移除，请重新登录", "Device removed, sign in again"),
        "conflict" | "bound" => (
            "设备已绑定，请检查当前账号或设备组",
            "Device already enrolled, check account or group",
        ),
        "owner" => (
            "只有设备组管理者可以执行此操作",
            "Only the group owner can do this",
        ),
        "busy" => (
            "设备正在执行其他任务，请稍后重试",
            "Device busy, retry shortly",
        ),
        "expired" => ("请求已过期", "Request expired"),
        "rate" => ("请求过于频繁，请稍后重试", "Rate limited, retry later"),
        "clock" => ("请校准系统时间", "Check the system clock"),
        "terminal" => (
            "需要交互终端，脚本请使用明确参数或标准输入",
            "Interactive terminal required, specify arguments or use stdin",
        ),
        "save" => (
            "保存失败，请检查目录权限和剩余空间",
            "Check permissions and available disk space",
        ),
        "file" | "filename" | "missing" => (
            "文件或目录不可用，请检查路径和权限",
            "Check file path and permissions",
        ),
        "protected" => (
            "禁止发送状态目录、符号链接或特殊文件",
            "State directory, symlinks and special files cannot be sent",
        ),
        "limit" => (
            "超出大小、数量或空间限制",
            "File size, count or storage limit exceeded",
        ),
        "offline" => (
            "无法连接设备，请确认对方在线及网络设置",
            "Check that the peer is online and reachable",
        ),
        "finished" => ("这项传输已结束，请重新选择", "Transfer ended. Select again"),
        "noTransfers" => ("当前没有进行中的传输", "No active transfers"),
        "oldService" => (
            "后台版本较旧，传输结束后请运行 ruxhop restart",
            "Old service. Run ruxhop restart after transfers finish",
        ),
        "cancelled" => ("已取消", "Cancelled"),
        "denied" => (
            "对方拒绝了请求，未提供具体原因",
            "Request declined without a reason",
        ),
        "notAllowed" => (
            "对方未授权本设备自动发送文件",
            "This device is not on the receiver's allow list",
        ),
        "receiveOff" => ("对方已关闭文件接收", "File reception is disabled"),
        "manualOnly" => (
            "对方需要在前台确认接收",
            "The recipient must confirm in the foreground",
        ),
        "declined" => ("对方拒绝了本次传送", "The recipient declined this transfer"),
        "noResponse" => (
            "对方未能确认接收",
            "The recipient did not confirm this transfer",
        ),
        "tooLarge" => (
            "超过对方的单文件接收上限",
            "The file exceeds the recipient's size limit",
        ),
        "noSpace" => (
            "对方可用存储空间不足",
            "Not enough free space on the receiver",
        ),
        "cancelledHere" => ("已在本机取消", "Cancelled locally"),
        "sendFailed" => ("部分或全部文件发送失败", "One or more files failed"),
        "updateCheckFailed" => ("无法检查更新", "Unable to check for updates"),
        _ => (
            "操作失败，请检查连接和文件权限",
            "Operation failed, check connectivity and permissions",
        ),
    };
    lang.t(cn, en)
}

pub fn failure(lang: Language, json_mode: bool, err: &anyhow::Error) -> u8 {
    let key = code(err);
    let message = problem(lang, &key);
    let exit = match key.as_str() {
        "invalid" | "ambiguous" | "collision" | "noTarget" | "terminal" | "name" | "address"
        | "config" => 2,
        "controlDisabled" | "forbidden" | "credentials" | "removed" | "login" | "notLoggedIn"
        | "bound" | "owner" => 3,
        "desktopOffline" | "taskMissing" | "detachUnavailable" | "unknown" | "finished"
        | "noTransfers" | "offline" | "centerOffline" | "expired" => 4,
        "denied" | "sendFailed" => 5,
        "busy" => 6,
        "cancelled" => 130,
        _ => 1,
    };
    if json_mode {
        println!(
            "{}",
            json!({"success":false,"error":key,"message":message,"exit":exit})
        );
    } else {
        feedback(Bad, message);
    }
    exit
}

pub fn interactive() -> bool {
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && io::stderr().is_terminal()
        && crate::settings::terminal_options().dynamic
}

pub fn select(title: &str, items: &[String]) -> Result<usize> {
    choose(title, items, 0)?.context("cancelled")
}

pub fn choose(title: &str, items: &[String], current: usize) -> Result<Option<usize>> {
    ensure!(interactive(), "terminal");
    ensure!(!items.is_empty(), "unknown");
    let t = Screen::err();
    let theme = ColorfulTheme::default();
    let labels: Vec<_> = items
        .iter()
        .map(|s| {
            Screen {
                width: t.width.saturating_sub(4).max(1),
                ..t
            }
            .line(s)
        })
        .collect();
    Ok(dialoguer::Select::with_theme(&theme)
        .with_prompt(title)
        .items(&labels)
        .max_length(t.height.saturating_sub(5).max(1))
        .default(current)
        .report(false)
        .interact_opt()?)
}

#[cfg(target_os = "linux")]
pub fn input(prompt: &str, default: Option<&str>) -> Result<String> {
    ensure!(interactive(), "terminal");
    let theme = ColorfulTheme::default();
    let mut input = dialoguer::Input::<String>::with_theme(&theme).with_prompt(prompt);
    if let Some(v) = default {
        input = input.default(v.into());
    }
    Ok(input.interact_text()?)
}

pub fn confirm(prompt: &str) -> Result<bool> {
    ensure!(interactive(), "terminal");
    Ok(dialoguer::Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt(prompt)
        .default(false)
        .interact()?)
}

pub fn safe(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .collect()
}

pub fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}
pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("—")
}

pub fn size(n: u64) -> String {
    let mut amount = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if amount < 1024.0 || unit == "TiB" {
            return if unit == "B" {
                format!("{n} B")
            } else {
                format!("{amount:.1} {unit}")
            };
        }
        amount /= 1024.0;
    }
    unreachable!()
}

pub fn resolve<'a>(devices: &'a [Value], target: &str) -> Result<&'a Value> {
    if target.len() == 64
        && let Some(d) = devices.iter().find(|d| d["id"] == target)
    {
        return Ok(d);
    }
    let mut choices = devices.iter().filter(|d| {
        let id = text(&d["id"]);
        d["name"] == target || (target.len() >= 6 && id.starts_with(target))
    });
    let first = choices.next().context("unknown")?;
    if choices.next().is_some() {
        bail!("ambiguous");
    }
    Ok(first)
}

pub fn route(lang: Language, link: &Value) -> &'static str {
    match text(&link["label"]) {
        "lan" => lang.t("局域网直连", "LAN"),
        "virtualDirect" => lang.t("虚拟网络直连", "Virtual network"),
        "direct" => lang.t("P2P 直连", "P2P"),
        "privateRelay" => lang.t("自建加密中继", "Private relay"),
        "publicRelay" => lang.t("公共中继", "Public relay"),
        "relay" => lang.t("中继", "Relay"),
        _ => "—",
    }
}

pub fn role(lang: Language, s: &Value) -> &'static str {
    match text(&s["role"]) {
        "desktop" => lang.t("桌面端已连接", "Desktop connected"),
        "background" => lang.t("后台运行中", "Running in background"),
        "foreground" => lang.t("前台接收中", "Receiving in foreground"),
        _ => lang.t("后台未运行", "Service stopped"),
    }
}

pub fn mode(lang: Language, value: &Value) -> &'static str {
    match text(value) {
        "off" => lang.t("禁止接收", "Disabled"),
        "manual" => lang.t("手动确认", "Manual"),
        "all" => lang.t("全部可信设备自动接收", "All trusted devices"),
        _ => lang.t("按设备自动接收", "Selected devices"),
    }
}

pub fn phase(lang: Language, job: &Value) -> &str {
    match text(&job["status"]) {
        "done" => lang.t("完成", "Done"),
        "hashing" => lang.t("计算摘要", "Hashing"),
        "sending" => lang.t("发送中", "Sending"),
        "receiving" => lang.t("接收中", "Receiving"),
        "verifying" => lang.t("校验中", "Verifying"),
        "waiting" => lang.t("等待接收", "Awaiting approval"),
        "connecting" => lang.t("连接中", "Connecting"),
        "denied" => lang.t("拒收", "Declined"),
        "cancelled" => lang.t("已取消", "Cancelled"),
        _ => lang.t("失败", "Failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuse_ambiguous_recipients() {
        let ds = [
            json!({"name":"PC","id":"123456781"}),
            json!({"name":"PC","id":"123456782"}),
        ];
        assert_eq!(resolve(&ds, "PC").unwrap_err().to_string(), "ambiguous");
        assert!(resolve(&ds, "123456").is_err());
        assert!(resolve(&ds, "12345").is_err());
        assert!(resolve(&ds, "123456781").is_ok());
    }
}
