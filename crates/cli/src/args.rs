#[cfg(target_os = "linux")]
use clap::Args;
use clap::{Parser, Subcommand};
#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "ruxhop",
    bin_name = "ruxhop",
    version,
    disable_version_flag = true,
    about = "RuxHop · 私人设备互传 / Private device transfer",
    after_help = "ruxhop status  ·  ruxhop watch  ·  ruxhop send PC ./report.pdf  ·  ruxhop send ./report.pdf --to PC"
)]
pub struct Options {
    #[arg(short='v', long="version", action=clap::ArgAction::Version,help="版本 / Version")]
    pub version: (),
    #[arg(long, global = true, help = "以 JSON 输出 / Machine-readable output")]
    pub json: bool,
    #[command(subcommand)]
    pub action: Option<Action>,
}

#[derive(Subcommand)]
pub enum Action {
    #[command(about = "本机、设备列表和线路 / Local status and devices")]
    Status {
        #[arg(
            short = 'a',
            long,
            help = "显示离线设备和完整设置 / All devices and settings"
        )]
        all: bool,
    },
    #[cfg(target_os = "linux")]
    #[command(about = "登录设备中心 / Sign in to a device center")]
    Login(Login),
    #[cfg(target_os = "linux")]
    #[command(about = "注销此设备 / Sign out and unregister this device")]
    Logout,
    #[command(
        visible_alias = "s",
        about = "发送文件或文件夹 / Send files or folders",
        after_help = "ruxhop send PC FILE...  ·  ruxhop send FILE... --to ID  ·  ruxhop send FILE"
    )]
    Send {
        #[arg(value_name="DEVICE_OR_PATH",required=true,num_args=1..)]
        items: Vec<String>,
        #[arg(long, value_name = "DEVICE")]
        to: Option<String>,
        #[arg(long, help = "提交给后台，返回任务 ID / Queue and return a task ID")]
        detach: bool,
    },
    #[cfg(target_os = "linux")]
    #[command(visible_alias = "r", about = "前台接收 / Receive in the foreground")]
    Receive {
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    #[cfg(target_os = "linux")]
    #[command(about = "启动后台接收 / Start receiver")]
    Start,
    #[cfg(target_os = "linux")]
    #[command(about = "停止后台接收 / Stop receiver")]
    Stop,
    #[cfg(target_os = "linux")]
    #[command(about = "重启后台接收 / Restart receiver")]
    Restart,
    #[command(
        visible_alias = "c",
        about = "偏好与自动接收 / Preferences and trusted senders",
        after_help = "ruxhop config list  ·  ruxhop config allow ID  ·  ruxhop config deny ID"
    )]
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },
    #[cfg(target_os = "linux")]
    #[command(
        about = "安装或检查 Agent Skill / Install or inspect the agent skill",
        after_help = "ruxhop skill  ·  ruxhop skill codex  ·  ruxhop skill claude  ·  ruxhop skill status --json"
    )]
    Skill {
        #[arg(default_value="global", value_parser=["global","codex","claude","status"],help="默认全局安装 / Install globally by default")]
        target: String,
    },
    #[command(
        visible_alias = "h",
        about = "实时传输和最近记录 / Live transfers and history"
    )]
    History,
    #[command(about = "查询后台任务 / Inspect a queued transfer")]
    Task { id: String },
    #[command(visible_alias = "w", about = "只看实时传输 / Watch live transfers")]
    Watch,
    #[command(visible_alias = "x", about = "取消当前传输 / Cancel a transfer")]
    Cancel {
        #[arg(help = "传输 ID 或唯一前缀 / Job ID or unique prefix")]
        id: Option<String>,
        #[arg(long, help = "只取消当前文件 / Only this file")]
        file: bool,
        #[arg(
            short = 'y',
            long,
            help = "指定 ID 后跳过确认 / Skip confirmation for a specified ID"
        )]
        yes: bool,
    },
    #[cfg(target_os = "linux")]
    #[command(about = "本地设备组 / Local group without a center")]
    Group {
        #[command(subcommand)]
        action: Group,
    },
    #[command(about = "检查更新 / Check for updates")]
    Update,
    #[cfg(target_os = "linux")]
    #[command(hide = true)]
    Daemon {
        #[arg(long)]
        state: Option<PathBuf>,
    },
}

#[cfg(target_os = "linux")]
#[derive(Args)]
pub struct Login {
    #[arg(long, visible_alias = "url")]
    pub server: Option<String>,
    #[arg(long, visible_alias = "username")]
    pub user: Option<String>,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long,conflicts_with_all=["grant","grant_stdin"])]
    pub password_stdin: bool,
    #[arg(
        long,
        conflicts_with = "grant_stdin",
        help = "粘贴连接码或浏览器授权码 / Sign in with a connection code or browser grant"
    )]
    pub grant: bool,
    #[arg(long, help = "从标准输入读取授权 / Read grant from stdin")]
    pub grant_stdin: bool,
    #[arg(long, value_name = "on|off")]
    pub internet: Option<String>,
}

#[derive(Subcommand)]
pub enum ConfigAction {
    #[command(about = "查看当前配置 / Show settings")]
    List,
    #[cfg(target_os = "linux")]
    #[command(
        about = "修改配置 / Change a setting",
        after_help = "ruxhop config set pool on|off"
    )]
    Set { key: String, value: String },
    #[command(about = "允许指定设备自动发送 / Allow automatic receipt")]
    Allow { device: String },
    #[command(about = "从自动接收名单移除 / Remove from automatic receipt list")]
    Deny { device: String },
}

#[cfg(target_os = "linux")]
#[derive(Subcommand)]
pub enum Group {
    #[command(about = "创建设备组 / Create group")]
    Create {
        #[arg(long)]
        name: Option<String>,
    },
    #[command(about = "生成邀请并等待核对 / Invite and verify")]
    Invite {
        #[arg(long)]
        server: Option<String>,
    },
    #[command(about = "输入 9 位连接码 / Join with a 9-digit connection code")]
    Join {
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        stdin: bool,
        #[arg(long)]
        server: Option<String>,
    },
    #[command(about = "移除成员 / Revoke device")]
    Revoke { device: String },
}
