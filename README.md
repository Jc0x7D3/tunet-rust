> [!WARNING]
> **本项目已停止维护。**
>
> 自 **2026-12-01** 起，本项目不再接收功能更新、Bug 修复或安全补丁。
> Issue 和 Pull Request 可能不会被处理。代码仍可参考或 Fork，但请自行评估风险。

# tunet-rust
清华大学校园网 Rust 库与客户端。

> [!NOTE]
> 本仓库为个人 Fork，额外支持以下 Linux CLI 功能：
>
> - `login`/`logout`/`status`/`service` 支持 `-i/--ip <网卡名或IP>` 指定目标网卡（多网卡、默认路由不在校园网网卡时使用）；指定网卡时自动探测 `ac_id`，也可用 `-a/--ac-id` 手动指定；
> - `tunet service start [-i <网卡>] [--interval <时长>]` 在 Linux 上定时探测在线状态、掉线自动重登（默认间隔 1 分钟）；`tunet service run-once` 先探测再按需登录；
> - Linux 下仅编译 CLI（不编译 GUI）：`cargo build --release -p tunet`。

[![Azure DevOps builds](https://strawberry-vs.visualstudio.com/tunet-rust/_apis/build/status/Berrysoft.tunet-rust?branch=master)](https://strawberry-vs.visualstudio.com/tunet-rust/_build)

## GUI
基于 [winio](https://github.com/compio-rs/winio) 开发。使用如下命令启动：

``` bash
$ tunet
```

| 亮                            | 暗                          |
| ----------------------------- | --------------------------- |
| ![light](assets/pc.light.png) | ![dark](assets/pc.dark.png) |

移动端尽量保证 iOS 版本能用，但是主要关注 Android 端。

| 亮                                   | 暗                                  |
| ------------------------------------ | ----------------------------------- |
| ![Android](assets/android.light.jpg) | ![Android](assets/android.dark.jpg) |

## 命令行
### 登录/注销
``` bash
# 使用默认（自动判断）方式登录
$ tunet login
# 使用默认（自动判断）方式注销
$ tunet logout
# 使用 auth4 方式登录
$ tunet login -s auth4
# 使用 auth4 方式注销
$ tunet logout -s auth4
# 指定认证目标网卡或 IP（如默认路由不在校园网网卡上）
$ tunet login -i enx00e04c360c9b
$ tunet logout -i enx00e04c360c9b
# 手动指定 ac_id（指定网卡时会自动探测，通常无需设置）
$ tunet login -i enx00e04c360c9b -a 169
```
### 在线状态
``` bash
# 使用默认（自动判断）方式
$ tunet status
# 使用 auth4 方式
$ tunet status -s auth4
# 从指定网卡发出请求并查询其会话
$ tunet status -i enx00e04c360c9b
```
### Nushell 集成
`status` 子命令支持 `--nuon` 参数，可以配合 Nushell 得到结构化的数据：
``` bash
# 在线状态表格
> tunet status --nuon | from nuon
```

### Windows 服务/macOS launchd
``` bash
# 注册服务
$ tunet service register
# 注册服务，并定时5分钟连接一次
$ tunet service register -i "5min"
# 注销服务
$ tunet service unregister
```
注意 `tunet.exe` 自身是服务程序，如需删除应先注销服务。

### 定时探测与自动重登（Linux）
``` bash
# 每 1 分钟探测一次，掉线自动重登（前台运行，Ctrl-C 退出）
$ tunet service start -i enx00e04c360c9b
# 自定义探测间隔
$ tunet service start --interval 30s -i enx00e04c360c9b
# 运行一次：在线则跳过，未在线则登录
$ tunet service run-once -i enx00e04c360c9b -q
```

### Systemd
由于不同 Linux 发行版的服务机制不同，没有提供 `register` 和 `unregister` 命令。
Debian 打包提供了两个用户服务文件。无图形界面时可以运行
``` bash
# 启用服务
$ systemctl --user enable tunet
# 启动服务
$ systemctl --user start tunet
```
图形界面下可以运行
``` bash
# 启用服务
$ systemctl --user enable tunet-dbus
# 启动服务
$ systemctl --user start tunet-dbus
```
两个服务只需要选择其中一个，Secret Service 可能需要图形界面运行。
可以通过编辑该文件来调整重复登录的间隔。

## 密码
用户名和密码在第一次登录时根据提示输入。请不要在不信任的电脑上保存密码。可以在桌面端图形界面点击“删除并退出”，或在命令行使用如下命令删除：
``` bash
$ tunet deletecred
```
Linux 优先使用 Secret Service 保存密码，需要在用户会话中运行 GNOME Keyring、KWallet 等兼容的密码存储服务；如果 Secret Service 不可用，回退明文存储。

## 网络状态
针对不同平台使用平台特定的方式尝试获得当前的网络连接方式，如果是无线网连接还会获取 SSID。
如果无法获取，则尝试连接特定的网址来判断。

<table>
  <thead>
    <tr>
      <th>平台</th>
      <th>网络状态</th>
      <th>WIFI SSID</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td>Windows</td>
      <td colspan="2">Windows::Networking::Connectivity</td>
    </tr>
    <tr>
      <td>Linux</td>
      <td>（无）</td>
      <td>Netlink</td>
    </tr>
    <tr>
      <td>Android</td>
      <td>ConnectivityManager</td>
      <td>WifiManager</td>
    </tr>
    <tr>
      <td>macOS X</td>
      <td rowspan="2">System Configuration</td>
      <td>Core WLAN</td>
    </tr>
    <tr>
      <td>iOS</td>
      <td>NEHotspotNetwork</td>
    </tr>
  </tbody>
</table>

## 编译说明
使用 `cargo` 直接编译：
``` bash
$ cargo build --release
```
即可在 `target/release` 下找到编译好的程序。

Linux 下仅编译 CLI（不编译依赖 Qt 的 GUI）：
``` bash
$ cargo build --release -p tunet
```
`.cargo/config.toml` 已设置 `CFLAGS=-DCURL_CA_FALLBACK`，使 vendored libcurl 加载系统 CA 证书；`-i` 的自动探测与 `status -i` 依赖系统的 `ip` 和 `curl` 命令。

若要为 Android 编译 APK，可用 Android Studio 打开 `tunet-gui/android` 下的项目。

## 安装说明
从 Releases 即可找到最新版分发。

### Arch Linux
有第三方打包的 AUR 和 [archlinuxcn](https://www.archlinuxcn.org/) 源可以安装。
