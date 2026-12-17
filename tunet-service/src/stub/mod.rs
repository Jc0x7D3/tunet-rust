use std::time::Duration;

use anyhow::{Result, anyhow};
use compio::signal::ctrl_c;
use futures_util::{FutureExt, StreamExt};

pub fn register(_interval: Option<humantime::Duration>) -> Result<()> {
    Err(anyhow!("不支持的命令"))
}

pub fn unregister() -> Result<()> {
    Err(anyhow!("不支持的命令"))
}

pub fn start(
    interval: Option<humantime::Duration>,
    ip: Option<&str>,
    ac_id: Option<i32>,
) -> Result<()> {
    env_logger::try_init()?;
    compio::runtime::Runtime::new()?.block_on(start_impl(
        interval,
        ip.map(str::to_string),
        ac_id,
    ))
}

async fn start_impl(
    interval: Option<humantime::Duration>,
    ip: Option<String>,
    ac_id: Option<i32>,
) -> Result<()> {
    let interval = interval.unwrap_or_else(|| humantime::Duration::from(Duration::from_secs(60)));
    let timer = crate::create_timer(Some(interval)).fuse();
    let mut timer = std::pin::pin!(timer);
    loop {
        let ctrlc = ctrl_c();
        let ctrlc = std::pin::pin!(ctrlc);
        futures_util::select! {
            _ = ctrlc.fuse() => {
                break;
            }
            _ = timer.next() => {
                log::info!("Timer triggered.");
                if let Err(msg) = crate::run_once(true, ip.as_deref(), ac_id).await {
                    log::error!("{msg}");
                }
            }
        }
    }
    Ok(())
}
