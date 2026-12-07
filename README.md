<div align="center">

# Clevo Control Panel

**轻量级蓝天（Clevo）模具硬件控制面板 · Rust + GPU 原生液态玻璃界面**

**简体中文** | [English](README_en.md)

[![Rust](https://img.shields.io/badge/Rust-2024_Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-Rune_GPU_(Acrylic)-38bdf8)](https://github.com/anomalyco/rune)
[![Platform](https://img.shields.io/badge/Platform-Windows_10%2F11_x64-0078d4?logo=windows)](https://www.microsoft.com/windows)
[![License: MIT](https://img.shields.io/badge/License-MIT-22c55e.svg)](LICENSE)

替代笨重的 UWP 原厂 Control Center —— 单文件约 **21 MB**，毫秒级冷启动，直接通过 `InsydeDCHU` / `ACPI` / `Win32` 控制硬件 EC，并在最小化到托盘时自动裁剪内存工作集。

</div>

---

## 兼容性

> **早期项目说明**：本项目目前仍处于早期开发阶段，不同代际蓝天模具的 EC 协议、BIOS 与驱动差异较大，**暂不能完美兼容所有机型**。如果你急需适配其他型号，欢迎直接 Fork / 参考本仓库源码自行改造（也欢迎提 PR 贡献适配），或加入下方交流群反馈硬件探测信息一起完善。

- **适用平台**：蓝天（Clevo）模具及同平台贴牌机型（支持 `InsydeDCHU + AcpiBridge`、`CLEVO_GET` WMI 回退，启动自动请求管理员权限）。
- **已完美适配（实机验证通过）**：
  - **七彩虹（COLORFUL）隐星 P15 24H**（`i5-12450H + RTX 4060`）：性能模式、风扇策略与偏移、一键除尘、16 色预设 + 自定义 RGB 调色、纯键盘空闲自动休眠、触控板、屏幕刷新率与显卡 MUX 切换均已实机验证。
  - **七彩虹（COLORFUL）将星 X15 AT 23**（`COLORFUL X15 AT 23`，`KB 0x06` 15 色背光）：已通过 `InsydeDCHU + AcpiBridge` 实机验证背光、RGB、风扇与偏移控制。
- **部分兼容**：
  - **15 色背光键盘（`KB 0x06` / `0x16`）** 识别与灯效协议支持。
- **社区适配分支（Fork）**：
  - **神舟（Hasee）战神 G7-CT7NA**：由 [@SeanLiu1995](https://github.com/SeanLiu1995) 基于本项目改造的机型适配版 → [SeanLiu1995/ClevoControlPanel](https://github.com/SeanLiu1995/ClevoControlPanel)
- **无硬件降级**：在非 Clevo 设备或未加载 `InsydeDCHU.dll` 时自动进入模拟模式（`--mock`），仅展示界面与交互，不会误写硬件。

## 交流反馈群

<div align="center">
  <b>蓝天模具交流群（QQ 群号：1092104015）</b><br>
  <img src="docs/qq-group.png" alt="蓝天模具交流群二维码" width="220"/>
</div>

---

## 界面预览

<table>
  <tr>
    <td align="center"><b>⚡ 性能模式 & 实时温度趋势</b><br><img src="docs/preview-performance.jpg" alt="性能模式" width="420"/></td>
    <td align="center"><b>🌀 散热策略 & 应急熔断</b><br><img src="docs/preview-cooling.jpg" alt="散热与风扇" width="420"/></td>
  </tr>
  <tr>
    <td align="center"><b>⌨️ 键盘背光 & 动态灯效</b><br><img src="docs/preview-lighting.jpg" alt="键盘灯效" width="420"/></td>
    <td align="center"><b>💻 设备管理 & 屏幕护眼</b><br><img src="docs/preview-devices.jpg" alt="设备管理" width="420"/></td>
  </tr>
  <tr>
    <td align="center"><b>⚙️ 系统设置 & 液态玻璃主题</b><br><img src="docs/preview-settings.jpg" alt="系统设置" width="420"/></td>
    <td align="center"><b>🌙 深色曜石模式</b><br><img src="docs/preview-dark.jpg" alt="深色模式" width="420"/></td>
  </tr>
</table>

---

## 核心特性

### 1. 性能与散热控制
- **性能模式**：安静 / 省电 / 娱乐 / 性能四档切换，每个模式独立记忆上次的风扇策略与偏移量。
- **风扇调节**：自动 / 静音 / 强冷 / 固定四档策略，`0%–100%` 转速加成偏移、Turbo 强冷覆盖与相对转速曲线示意。
- **一键除尘**：触发风扇反吹/高速除尘程序（需 EC 支持）。
- **高温应急熔断**：后台持续监测温度，CPU ≥ 94°C 或 GPU ≥ 86°C 连续 4 秒自动开启强冷，降温后自动恢复。

### 2. 键盘灯效引擎
- **16 色预设 + 自定义 RGB**：16 色常用预设色板 + `R / G / B` 三通道滑条与 `#RRGGBB` 实时调色，配合键盘剪影实时预览。
- **动态灯效**：常亮 / 呼吸 / 循环 / 波浪 / 闪烁，由后台线程以 10 FPS 驱动硬件颜色帧，速度与 4 档亮度可调。
- **纯键盘空闲自动休眠**：下发原厂 EC 休眠指令（`121:24`），并结合 Windows Raw Input 硬件级键盘监听兜底（完全忽略鼠标移动/点击），到时自动熄灭、任意按键即刻唤醒。

### 3. 设备与显示增强
- **电池养护（FlexiCharger）**：支持 `80%` / `90%` / `100%` 停充上限及 **起充阈值** 微调（如低于 60% 起充、充至 80% 停止）。
- **键盘硬件开关**：`Fn 锁定`、`禁用 Win 键`、`Win / Fn 互换`。
- **精确触控板 & 显卡输出（MUX）**：一键启用/禁用触控板；支持集显 / 独显直连 / 混合输出切换。
- **屏幕刷新率 & 护眼滤镜**：自动枚举屏幕原生刷新率（如 `60Hz` / `165Hz`）一键切换；提供 4 档护眼蓝光减弱滤镜。
- **硬件能力矩阵**：自动探测并展示当前主板型号、键盘类型（含 `KB 0x06` / `0x16` 15 色背光）、RGB / 风扇 / 偏移量支持状态与通道连接方式；优先使用系统/驱动原配 `InsydeDCHU.dll`，写入被拒时自动回退 `CLEVO_GET` WMI。

### 4. 液态玻璃界面与低占用常驻
- **Windows 11 Acrylic 液态玻璃**：实时毛玻璃模糊、6 套主题强调色、浅色通透 / 深色曜石滑动切换与整窗同步动效。
- **背景通透度可调**：支持在 `0%–90%` 之间拖动滑块实时调节玻璃通透程度。
- **拖拽式导航栏**：顶部 `性能 / 散热 / 灯效 / 设备 / 设置` 支持点击与鼠标左右拖动切换，伴随光影滑块跟手回弹。
- **极低内存与全局热键**：
  - 独立轻量热键守护进程（默认 `Ctrl + Q`，支持自定义任意组合键/功能键），最小化到托盘后也可随时唤醒或切换显示；点击「退出」时同步清理守护进程，不残留后台进程。
  - 隐藏到托盘后自动降低后台采样频率并调用 `SetProcessWorkingSetSize` 释放冗余内存。
- **原厂服务接管**：支持检测并挂起/恢复 `CCDCHUService`，防止原厂后台服务覆盖当前风扇与性能配置。

---

## 快速构建与测试

### 环境要求
- Windows 10 / 11 x64
- Rust 工具链（Edition 2024，如 `x86_64-pc-windows-gnu`）
- 原厂 `InsydeDCHU.dll` 放置于运行目录或 `dist/InsydeDCHU.dll`（本仓库不分发 OEM 二进制文件）

### 运行测试
```powershell
cargo test --workspace
```

### 编译 Release（LTO 优化）
```powershell
cargo build --release -p clevo-app
```
生成的可执行文件位于 `target/release/clevo-app.exe`（约 21 MB）。

---

## 项目结构

```text
.
├── Cargo.toml                  # Rust 工作区与 Release LTO 优化配置
├── crates/
│   ├── clevo-core/             # InsydeDCHU FFI、遥测解析、显示/电源/风扇/键盘/电池硬件层
│   └── clevo-app/              # Rune GPU 液态玻璃界面、托盘、全局热键守护与后台调度
├── docs/                       # 界面预览截图
├── .github/workflows/          # GitHub Actions CI 自动构建与测试
├── LICENSE                     # MIT License
└── README.md
```

---

## 关于项目

| 项目 | 说明 |
| :--- | :--- |
| **当前版本** | `v2.0.1` |
| **技术栈** | Rust 2024 · [Rune GPU UI](https://github.com/anomalyco/rune) · DirectX 12 / Windows 11 Acrylic |
| **作者** | **xukuncai** |
| **联系邮箱** | `xukuncai0001@gmail.com` |
| **交流 QQ 群** | **蓝天模具交流群**：`1092104015` |
| **开源协议** | [MIT License](LICENSE) |

如果这个项目对你有帮助，欢迎点一个 **Star ⭐** 或提交 **Issue / PR** 反馈更多蓝天模具机型的适配情况！

---

## 免责声明

- OEM 的 `InsydeDCHU.dll`、`AcpiBridge` 驱动及相关固件不包含在本仓库及 Release 压缩包中，其版权归原厂所有；用户需自行确保本机已安装官方驱动环境。
- 本项目与 Clevo、Insyde 及任何 OEM 厂商无官方关联。风扇、功耗与硬件开关控制存在一定风险，请在确认自身机型兼容性后使用。
