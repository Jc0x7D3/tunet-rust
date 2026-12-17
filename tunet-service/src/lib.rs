cfg_if::cfg_if! {
    if #[cfg(target_os = "windows")] {
        #[path = "windows/mod.rs"]
        mod service;
    } else if #[cfg(target_os = "macos")] {
        #[path = "mac/mod.rs"]
        mod service;
    } else {
        #[path ="stub/mod.rs"]
        mod service;
    }
}

mod elevator;
mod notification;

use std::time::Instant;

use anyhow::Result;
use argh::FromArgs;
use enum_dispatch::enum_dispatch;
use futures_util::{Stream, future::Either};
use tunet_helper::{NetHelperError, TUNetConnect, create_http_client, probe_ac_id, resolve_target};
use tunet_settings::SettingsReader;

pub const SERVICE_NAME: &str = "tunet-service";

#[enum_dispatch(CommandsImpl)]
pub trait Command {
    fn run(&self) -> Result<()>;
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "service")]
/// 服务
pub struct Commands {
    #[argh(subcommand)]
    cmd: CommandsImpl,
}

impl Command for Commands {
    fn run(&self) -> Result<()> {
        self.cmd.run()
    }
}

#[enum_dispatch]
#[derive(Debug, FromArgs)]
#[argh(subcommand)]
enum CommandsImpl {
    Register,
    Unregister,
    Start,
    RunOnce,
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "register")]
/// 注册服务
struct Register {
    #[argh(option)]
    /// 定时登录的时间间隔，默认为网络状态改变时登录
    interval: Option<humantime::Duration>,
}

impl Command for Register {
    fn run(&self) -> Result<()> {
        elevator::elevate()?;
        let mut reader = SettingsReader::new()?;
        let (u, p) = reader.read_ask_full()?;
        reader.save(&u, &p)?;
        service::register(self.interval)?;
        notification::message("服务注册成功")?;
        Ok(())
    }
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "unregister")]
/// 注销服务
struct Unregister {}

impl Command for Unregister {
    fn run(&self) -> Result<()> {
        elevator::elevate()?;
        service::unregister()?;
        notification::message("服务注销成功")?;
        Ok(())
    }
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "start")]
/// 启动服务
struct Start {
    #[argh(option)]
    /// 定时探测的时间间隔（默认 1m）
    interval: Option<humantime::Duration>,
    #[argh(option, short = 'i')]
    /// 目标 IP 或网卡名（留空则由服务端按来源 IP 判定）
    ip: Option<String>,
    #[argh(option, short = 'a')]
    /// 接入控制器 ac_id（留空自动探测）
    ac_id: Option<i32>,
}

impl Command for Start {
    fn run(&self) -> Result<()> {
        #[cfg(target_os = "linux")]
        return service::start(self.interval, self.ip.as_deref(), self.ac_id);
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (&self.ip, &self.ac_id);
            service::start(self.interval)
        }
    }
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "run-once")]
/// 运行一次
struct RunOnce {
    #[argh(option, short = 'i')]
    /// 目标 IP 或网卡名（留空则由服务端按来源 IP 判定）
    ip: Option<String>,
    #[argh(option, short = 'a')]
    /// 接入控制器 ac_id（留空自动探测）
    ac_id: Option<i32>,
    #[argh(switch, short = 'q')]
    /// 不显示系统通知
    quiet: bool,
}

impl Command for RunOnce {
    fn run(&self) -> Result<()> {
        #[cfg(not(target_os = "windows"))]
        let _ = env_logger::try_init();
        compio::runtime::Runtime::new()?.block_on(run_once(
            self.quiet,
            self.ip.as_deref(),
            self.ac_id,
        ))
    }
}

pub async fn run_once(quiet: bool, ip: Option<&str>, ac_id: Option<i32>) -> Result<()> {
    match SettingsReader::new()?.read_full() {
        Ok((u, p)) => {
            let client = create_http_client().await?;
            let mut c = TUNetConnect::new_with_suggest(None, client).await?;
            let mut iface = None;
            if let Some(spec) = ip {
                let target = resolve_target(spec)?;
                iface = target.iface;
                c = c.with_ip(target.ip);
            }
            if let Some(ac_id) = ac_id {
                c = c.with_ac_id(ac_id);
            } else if let Some(ac_id) = iface.as_deref().and_then(probe_ac_id) {
                c = c.with_ac_id(ac_id);
            }

            // 先探测在线状态，未在线时才重新登录
            let flux = match &iface {
                Some(iface) => c.flux_via_iface(iface),
                None => c.flux().await,
            };
            match flux {
                Ok(flux) => {
                    log::info!("已在线：{}", flux.username);
                }
                Err(e) if is_not_online(&e) => {
                    log::info!("未在线，重新登录…");
                    c.login(&u, &p).await?;
                    let flux = match &iface {
                        Some(iface) => c.flux_via_iface(iface),
                        None => c.flux().await,
                    }?;
                    log::info!("重新登录成功：{}", flux.username);
                    if !quiet {
                        notification::succeeded(flux)?;
                    }
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(e) => {
            log::error!("{e}");
        }
    }
    Ok(())
}

fn is_not_online(e: &NetHelperError) -> bool {
    match e {
        NetHelperError::NoFlux => true,
        NetHelperError::InvalidFlux(s) => s.contains("not_online"),
        _ => false,
    }
}

pub fn create_timer(interval: Option<humantime::Duration>) -> impl Stream<Item = Instant> {
    if let Some(d) = interval {
        Either::Left(async_stream::stream! {
            let mut interval = compio::time::interval(*d);
            loop {
                yield interval.tick().await;
            }
        })
    } else {
        Either::Right(futures_util::stream::pending())
    }
}
