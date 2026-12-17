use std::io::{Write, stdin, stdout};

use anyhow::Result;
use argh::FromArgs;
use console::{Color, style};
use enum_dispatch::enum_dispatch;
use tunet_helper::*;
use tunet_service::Commands as Service;
use tunet_settings::*;

fn get_flux_color(&Flux(flux): &Flux, total: bool) -> Color {
    if flux == 0 {
        Color::Cyan
    } else if flux < if total { 20_000_000_000 } else { 2_000_000_000 } {
        Color::Yellow
    } else {
        Color::Magenta
    }
}

fn resolve_ip(spec: &str) -> Result<String> {
    if spec.parse::<std::net::Ipv4Addr>().is_ok() {
        return Ok(spec.to_string());
    }
    let out = std::process::Command::new("ip")
        .args(["-4", "-o", "addr", "show", "dev", spec])
        .output()?;
    if !out.status.success() {
        anyhow::bail!(
            "读取网卡 {spec} 失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        while let Some(w) = it.next() {
            if w == "inet" {
                if let Some(addr) = it.next() {
                    let ip = addr.split('/').next().unwrap_or_default();
                    if ip.parse::<std::net::Ipv4Addr>().is_ok() {
                        return Ok(ip.to_string());
                    }
                }
            }
        }
    }
    anyhow::bail!("网卡 {spec} 上没有 IPv4 地址")
}

#[enum_dispatch(TUNetImpl)]
pub trait TUNetCommand {
    fn run(&self) -> Result<()> {
        compio::runtime::Runtime::new()?.block_on(self.run_async())
    }

    async fn run_async(&self) -> Result<()>;
}

#[derive(Debug, FromArgs)]
#[argh(description = "清华大学校园网客户端")]
pub struct TUNet {
    #[argh(subcommand)]
    cmd: TUNetImpl,
}

impl TUNetCommand for TUNet {
    fn run(&self) -> Result<()> {
        self.cmd.run()
    }

    async fn run_async(&self) -> Result<()> {
        unreachable!()
    }
}

#[enum_dispatch]
#[derive(Debug, FromArgs)]
#[argh(subcommand)]
enum TUNetImpl {
    Login,
    Logout,
    Status,
    DeleteCred,
    Service,
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "login")]
/// 登录
struct Login {
    #[argh(option, short = 's')]
    /// 连接方式
    host: Option<NetState>,
    #[argh(option, short = 'i')]
    /// 认证目标 IP 或网卡名（留空则由服务端按来源 IP 判定）
    ip: Option<String>,
}

impl TUNetCommand for Login {
    async fn run_async(&self) -> Result<()> {
        let client = create_http_client().await?;
        let mut reader = SettingsReader::new()?;
        let (u, p) = reader.read_ask_full()?;
        let mut c = TUNetConnect::new_with_suggest(self.host, client).await?;
        if let Some(spec) = &self.ip {
            c = c.with_ip(resolve_ip(spec)?);
        }
        let res = c.login(&u, &p).await?;
        println!("{res}");
        reader.save(&u, &p)?;
        Ok(())
    }
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "logout")]
/// 注销
struct Logout {
    #[argh(option, short = 's')]
    /// 连接方式
    host: Option<NetState>,
    #[argh(option, short = 'i')]
    /// 注销目标 IP 或网卡名（留空则由服务端按来源 IP 判定）
    ip: Option<String>,
}

impl TUNetCommand for Logout {
    async fn run_async(&self) -> Result<()> {
        let client = create_http_client().await?;
        let reader = SettingsReader::new()?;
        let u = reader.read_ask_username()?;
        let mut c = TUNetConnect::new_with_suggest(self.host, client).await?;
        if let Some(spec) = &self.ip {
            c = c.with_ip(resolve_ip(spec)?);
        }
        let res = c.logout(&u).await?;
        println!("{res}");
        Ok(())
    }
}
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "status")]
/// 查看在线状态
struct Status {
    #[argh(option, short = 's')]
    /// 连接方式
    host: Option<NetState>,
    /// 输出 NUON
    #[argh(switch)]
    nuon: bool,
}

impl TUNetCommand for Status {
    async fn run_async(&self) -> Result<()> {
        let client = create_http_client().await?;
        let c = TUNetConnect::new_with_suggest(self.host, client).await?;
        let f = c.flux().await?;
        if self.nuon {
            println!(
                "{{username:{},flux:{}b,online_time:{}ms,balance:{}}}",
                f.username,
                f.flux.0,
                f.online_time.0.num_milliseconds(),
                f.balance.0
            );
        } else {
            println!("{} {}", style("用户").cyan(), f.username);
            println!(
                "{} {}",
                style("流量").cyan(),
                style(f.flux).bold().fg(get_flux_color(&f.flux, true))
            );
            println!("{} {}", style("时长").cyan(), style(f.online_time).green());
            println!("{} {}", style("余额").cyan(), style(f.balance).yellow());
        }
        Ok(())
    }
}

#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "deletecred")]
/// 删除用户名和密码
struct DeleteCred {}

impl TUNetCommand for DeleteCred {
    async fn run_async(&self) -> Result<()> {
        let mut reader = SettingsReader::new()?;
        let u = reader.read_username()?;
        print!("是否删除设置文件？[y/N]");
        stdout().flush()?;
        let mut s = String::new();
        stdin().read_line(&mut s)?;
        if s.trim().eq_ignore_ascii_case("y") {
            reader.delete(&u)?;
            println!("已删除");
        }
        Ok(())
    }
}

impl TUNetCommand for Service {
    fn run(&self) -> Result<()> {
        tunet_service::Command::run(self)
    }

    async fn run_async(&self) -> Result<()> {
        unreachable!()
    }
}
