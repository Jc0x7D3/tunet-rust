use crate::*;

pub struct Target {
    pub ip: String,
    pub iface: Option<String>,
}

pub fn find_iface_by_ip(ip: &str) -> Option<String> {
    let out = std::process::Command::new("ip")
        .args(["-4", "-o", "addr", "show"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        it.next();
        let dev = it.next()?.trim_end_matches(':');
        while let Some(w) = it.next() {
            if w == "inet" {
                let addr = it.next()?;
                if addr.split('/').next() == Some(ip) {
                    return Some(dev.to_string());
                }
            }
        }
    }
    None
}

/// 通过指定网卡访问门户跳转页，从 index_<ac_id>.html 中解析出 ac_id
pub fn probe_ac_id(iface: &str) -> Option<i32> {
    let out = std::process::Command::new("curl")
        .args([
            "-s",
            "--max-time",
            "5",
            "--interface",
            iface,
            "http://www.tsinghua.edu.cn/",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rest = text.as_ref();
    while let Some(pos) = rest.find("index_") {
        rest = &rest[pos + 6..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() && rest[digits.len()..].starts_with(".html") {
            if let Ok(ac) = digits.parse() {
                return Some(ac);
            }
        }
    }
    None
}

/// 解析认证目标：IPv4 字面量或网卡名 -> (IP, 网卡名)
pub fn resolve_target(spec: &str) -> NetHelperResult<Target> {
    if spec.parse::<std::net::Ipv4Addr>().is_ok() {
        return Ok(Target {
            ip: spec.to_string(),
            iface: find_iface_by_ip(spec),
        });
    }
    let out = std::process::Command::new("ip")
        .args(["-4", "-o", "addr", "show", "dev", spec])
        .output()?;
    if !out.status.success() {
        return Err(NetHelperError::Device(format!(
            "读取网卡 {spec} 失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        while let Some(w) = it.next() {
            if w == "inet" {
                if let Some(addr) = it.next() {
                    let ip = addr.split('/').next().unwrap_or_default();
                    if ip.parse::<std::net::Ipv4Addr>().is_ok() {
                        return Ok(Target {
                            ip: ip.to_string(),
                            iface: Some(spec.to_string()),
                        });
                    }
                }
            }
        }
    }
    Err(NetHelperError::Device(format!(
        "网卡 {spec} 上没有 IPv4 地址"
    )))
}
