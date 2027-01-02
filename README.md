<div align="center">

# Clevo Control Panel

**轻量级蓝天（Clevo）模具硬件控制面板 · Rust + 原生 GPU 液态玻璃仪表盘**

[![Rust](https://img.shields.io/badge/Rust-2024_Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-Rune_GPU_(Liquid_Glass)-38bdf8)](https://github.com/anomalyco/rune)
[![Platform](https://img.shields.io/badge/Platform-Windows_10%2F11_x64-0078d4?logo=windows)](https://www.microsoft.com/windows)
[![Release](https://img.shields.io/badge/Release-v2.2.0-22c55e)](https://github.com/xukuncai-hub/ClevoControlPanel/releases/tag/v2.2.0)
[![License: MIT](https://img.shields.io/badge/License-MIT-22c55e.svg)](LICENSE)

替代笨重的 UWP 原厂 Control Center —— 原生单文件（约 **25 MB**），毫秒级冷启动，直接通过 `InsydeDCHU` / `ACPI` / `Win32` 控制硬件 EC；采用 **实色不透明界面 + 局部 GPU 液态玻璃交互控件**，最小化到托盘后自动裁剪内存工作集。

</div>

---

## 兼容性

> **早期项目说明**：本项目目前仍处于早期开发阶段，不同代际蓝天模具的 EC 协议、BIOS 与驱动差异较大，**暂不能完美兼容所有机型**。如果你急需适配其他型号，欢迎直接 Fork / 参考本仓库源码自行改造（也欢迎提 PR 贡献适配），或加入下方交流群反馈硬件探测信息一起完善。

- **适用平台**：蓝天（Clevo）模具及同平台贴牌机型（支持 `InsydeDCHU + AcpiBridge` 与 `CLEVO_GET` WMI 回退；默认以普通权限 `asInvoker` 启动，无需弹 UAC，仅挂起/恢复原厂系统服务等操作需要管理员权限）。
- **已完美适配（实机验证通过）**：
  - **七彩虹（COLORFUL）隐星 P15 24H**（`i5-12450H + RTX 4060`）：性能模式、风扇策略与偏移、二维自定义 EC 曲线、一键除尘、16 色预设 + 自定义 RGB 调色、纯键盘空闲自动休眠、触控板、屏幕刷新率与显卡 MUX 切换均已实机验证。
  - **七彩虹（COLORFUL）将星 X15 AT 23**（`COLORFUL X15 AT 23`，`KB 0x06` 15 色背光）：已通过 `InsydeDCHU + AcpiBridge` 实机验证背光、RGB、风扇与偏移控制。
  - **七彩虹（COLORFIRE）MEOW R16 24H**（`AMD Ryzen 9 7845HX + RTX 4070 Laptop`，`KB 0x06` 15 色背光）：已通过 `InsydeDCHU + AcpiBridge` 实机验证 3 档性能模式（`安静 / 娱乐 / 性能` + `quiet_plus` 同步与真实降频）、`CMD 79` 与 PCIe ASPM 同步、风扇策略/曲线、DSDT 反吹能力探测、AMD HX 温控阈值与开机/唤醒恢复性能模式。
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
    <td align="center"><b>🧭 概览（双主卡仪表盘 · 实时悬停曲线）</b><br><img src="docs/preview-performance.jpg" alt="概览与实时温度曲线悬停" width="420"/></td>
    <td align="center"><b>🌀 散热（双涡轮风扇 · 二维可拖拽 EC 曲线）</b><br><img src="docs/preview-cooling.jpg" alt="散热与可拖拽 EC 风扇曲线" width="420"/></td>
  </tr>
  <tr>
    <td align="center"><b>⌨️ 灯效（全宽 5 行预览 · 16 色与 RGB 滑块）</b><br><img src="docs/preview-lighting.jpg" alt="键盘灯效" width="420"/></td>
    <td align="center"><b>💻 设备（触控板 / 电池养护 / MUX / 能力矩阵）</b><br><img src="docs/preview-devices.jpg" alt="设备管理" width="420"/></td>
  </tr>
  <tr>
    <td align="center"><b>⚙️ 设置（外观 / 主题切换 / 自启 / 全局热键）</b><br><img src="docs/preview-settings.jpg" alt="系统设置" width="420"/></td>
    <td align="center"><b>ℹ️ 关于（版本 / 验证机型 / 贡献者与开源致谢）</b><br><img src="docs/preview-about.jpg" alt="关于软件" width="420"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>🌙 深色曜石模式（历史时间轴回看）</b><br><img src="docs/preview-dark.jpg" alt="深色模式与历史平移" width="420"/></td>
  </tr>
</table>

---

## 核心特性

### 1. 概览：图形化硬件仪表盘
- **5 页合并全宽布局**：取消占宽的右侧固定遥测栏，将实时硬件遥测与性能模式合并为首页「概览」，主界面扩展为舒展的 `920×640` 双主卡布局；顶栏常驻可点击的迷你温控胶囊（`CPU / GPU / 当前模式`），在任意页面都可随时查看温度并一键返回概览。
- **270° 环形温度表盘**：采用平滑单多边形圆环带渲染 CPU / GPU 温度，随温区动态过渡并带端点指示。
- **GPU 实时旋转双涡轮风扇**：全新 9 叶后掠矢量涡轮转子与高光前缘，走 GPU 零 CPU 旋转通道（`LoopSpec::rotation`），转速随真实 RPM 动态变化，Turbo 强冷时外环切换为炽热满载态；点击涡轮即可快速跳转到「散热」或一键切换强冷。
- **图形化系统状态**：以 `360°` **内存占用环图**、**CPU 负载环图** 与图形化 **AC 供电指示** 取代单调文字列表。
- **交互式实时温度曲线（悬停 + 5 分钟滑动回看）**：
  - 鼠标悬停任意位置即可零延迟显示垂直标尺、像素锁定的 CPU / GPU 高亮圆点与自适应悬浮详情卡片（相对时间、CPU/GPU 温度、双风扇 RPM）。
  - 支持 **300 秒（5 分钟）历史缓冲**，按住鼠标左右拖拽即可平移回看历史温度，动态更新横轴刻度，右上角提供一键「**回实时**」按钮。

### 2. 散热：纤细胶囊切换与二维自由 EC 曲线
- **居中对称液态胶囊模式栏**：性能模式（安静 / 省电 / 娱乐 / 性能）与风扇模式（自动 / 最大 / 静音 / 无噪）均采用 `44px` 高纤细全圆角胶囊，严格水平居中，与底部悬浮导航胶囊上下中轴对称。
- **二维任意温度 + 转速自由拖拽 EC 曲线**：
  - 横轴覆盖 `30°C ~ 100°C`，6 个控制节点全部支持 **左右拖动任意温度（`30°C ~ 95°C`，相邻节点保持 3°C 最小间距）+ 上下拖动任意转速（`10% ~ 100%` 平滑顺推不打结）**；点按曲线区域任意位置也可吸附最近节点拖动。
  - 拖动时显示十字参考线与悬浮坐标气泡（如 `63°C · 78%`），实时标注出厂虚线基线与当前机身温度工作点，支持一键「**重置**」。
  - 自定义曲线自动持久化到 `config.json`；后台每秒按当前 `max(CPU, GPU)` 温度线性插值，通过已验证安全的 `SUB_FAN_OFFSET` 通道实时驱动 EC（低于出厂曲线时安全回落为 `0%` 偏移，不破坏出厂温控保护）。
- **Turbo 强冷、一键除尘与高温应急熔断**：后台持续监测温度，CPU ≥ 94°C 或 GPU ≥ 86°C 连续 4 秒自动开启强冷，降温后自动恢复。

### 3. 键盘灯效引擎
- **全宽 5 行键盘背光实时预览**：按准确线性 RGB 实时同步灯效颜色与亮度。
- **16 色预设 + 自定义 RGB 液态滑块**：16 色常用色板 + `R / G / B` 三通道滑块与 `#RRGGBB` 实时调色。
- **动态灯效**：常亮 / 呼吸 / 循环 / 波浪 / 闪烁，后台线程 10 FPS 驱动硬件颜色帧，速度与 4 档亮度可调。
- **纯键盘空闲自动休眠**：下发原厂 EC 休眠指令（`121:24`），结合 Windows Raw Input 硬件级键盘监听兜底（忽略鼠标移动/点击），到时自动熄灭、任意按键即刻唤醒。

### 4. 设备与显示增强
- **电池养护（FlexiCharger）**：支持 `80%` / `90%` / `100%` 停充上限及起充阈值调节。
- **键盘硬件开关**：`Fn 锁定`、`禁用 Win 键`、`Win / Fn 互换`。
- **精确触控板 & 显卡输出（MUX）**：一键启用/禁用触控板；支持仅核显 / 独显直连 / 混合输出切换。
- **屏幕刷新率 & 护眼滤镜**：自动枚举屏幕原生刷新率一键切换；提供 4 档护眼蓝光减弱滤镜。
- **硬件能力矩阵**：自动探测并展示机型平台、键盘类型（含 `KB 0x06` / `0x16` 15 色背光）、RGB / 风扇 / 偏移量支持状态与通道连接方式；优先使用系统/驱动原配 `InsydeDCHU.dll`，写入被拒时自动回退 `CLEVO_GET` WMI。

### 5. 实色界面 × 局部 GPU 液态玻璃交互
- **清爽不透明实色表面**：窗口背景、导航底条与全部卡片均采用 100% 不透明四层实色配色（按 IEC 61966-2-1 校正线性 RGB），久看清爽不刺眼，同时提供 6 套强调色与浅色经典 / 深色曜石双主题。
- **局部液态玻璃物理控件**（参考 [bilalgursen/liquid-glass](https://github.com/bilalgursen/liquid-glass) 弹簧阻尼与折射质感）：
  - 液态玻璃折射仅用于 **底部居中悬浮胶囊导航**、**性能/风扇模式胶囊**、**深浅主题切换**、**开关** 与 **滑动条旋钮**。
  - **静止锐利、拖拽折射**：静止时滑块处于文字下方保证图标文字清晰锐利；按住拖拽时平滑膨胀为透明折射水滴，呈现边缘色散与光学放大。
- **开机自启与极低内存常驻**：
  - 使用普通权限 `asInvoker` 启动，内置开机自启通过 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 无 UAC 生效（`--minimized` 静默驻留托盘）。
  - 独立轻量全局热键守护进程（默认 `Ctrl + Q`，支持自定义录制），最小化后自动裁剪工作集释放内存，点击「退出」同步清理守护进程。
- **原厂服务接管**：支持检测并挂起/恢复 `CCDCHUService`（此操作需要管理员权限）。

---

## 更新亮点（v2.2.0）

- **新增机型适配（PR #2）**：适配 **COLORFIRE MEOW R16 24H（Ryzen 9 7845HX）** 的 3 档性能模式、`quiet_plus`、BIOS 特性表/DSDT 能力探测（自动隐藏不支持的一键除尘）、AMD HX 温度阈值及可选开机恢复性能模式。
- **稳定性与底层修复**：
  - 修复 `CLEVO_GET` WMI 回退通道遥测返回值与 Package 12 字节布局错位问题。
  - 修复切换风扇模式退出 Turbo 时覆盖当前性能模式的问题，统一走 `restore_power_mode_locked()`。
  - 遥测读取偶发失败时跳过当帧，避免温度趋势图出现 `0°C` 尖刺或重置高温熔断计数。
  - 配置文件写入改为原子替换（写 `.tmp` 后 `rename`），防止异常退出损坏配置。
- **性能与并发优化**：
  - `DchuNative` 互斥锁内复用 4096 字节通信缓冲，减少高频堆分配。
  - 实机性能/风扇模式切换与 EC 曲线拖动改为单一后台 FIFO 命令队列，避免连点乱序与 UI 掉帧。
  - 启动恢复电源模式改为独立线程异步执行，不阻塞键鼠空闲监听和首轮遥测。
  - Release 构建启用 `lto = "thin"` 与 `codegen-units = 1`。
- **代码架构整理**：拆分原 3,548 行 `views.rs` 为 `views/{mod,overview,cooling,lighting,devices,settings,components}.rs`，并合并 `build.rs` 与 `tray.rs` 的图标光栅化逻辑到 `icon_raster.rs`。

---

## 更新亮点（v2.1.0）

- **全新界面架构**：移除右侧固定遥测栏，合并为「**概览 · 散热 · 灯效 · 设备 · 设置**」5 页全宽双主卡布局；底部居中悬浮液态玻璃胶囊导航 + 顶栏迷你温度胶囊。
- **图形化硬件仪表**：新增 **GPU 实时旋转 9 叶双涡轮风扇**、**270° 平滑环形 CPU/GPU 温度表盘**、**内存/负载环图** 与 **图形化 AC 供电指示**。
- **模式胶囊升级**：用纤细居中对称的 `44px` 液态玻璃胶囊替代原有大块矩形切换框。
- **二维可拖拽 EC 曲线**：6 个节点支持 `30°C ~ 95°C` × `10% ~ 100%` 自由二维拖动、十字准星与坐标气泡、一键重置、本地持久化及安全 `SUB_FAN_OFFSET` 实时跟随。
- **交互式温度趋势图**：支持鼠标悬停详情卡片（时间 / CPU / GPU / 双风扇 RPM）与 **5 分钟历史缓冲左右拖拽平移回看**。
- **实色主题与权限优化**：改为纯实色不透明背景 + 局部液态玻璃控件（参考 `bilalgursen/liquid-glass`）；`app.manifest` 改为 `asInvoker`，取消强制 UAC 弹窗并修复普通权限下的开机自启。

---

## 快速使用指南

### 1. 下载程序
前往 [Releases](https://github.com/xukuncai-hub/ClevoControlPanel/releases/latest) 下载：
- **`ClevoControlPanel-v2.2.0-win-x64.zip`**：解压到任意目录后运行 `clevo-app.exe`；
- 或直接下载单文件 **`clevo-app.exe`**。

### 2. 直接运行（自动识别系统驱动与 DLL）
本程序**不需要手动安装额外驱动，通常也不需要手动复制 DLL**。启动后会按以下优先级自动连接硬件：
1. `C:\Windows\System32\InsydeDCHU.dll`
2. `C:\Windows\System32\DriverStore\FileRepository\*`（自动匹配含 `dchu` / `clevo` / `insyde` / `acpibridge` 的原厂驱动目录）
3. `C:\Program Files (x86)\ControlCenter\InsydeDCHU.dll`（含 `DCHU\` 子目录）与 `C:\Program Files\ControlCenter\InsydeDCHU.dll`
4. 程序同级目录的 `InsydeDCHU.dll`（仅当系统以上路径都找不到时作为兜底）
5. **`CLEVO_GET` WMI 兼容通道**（当 `InsydeDCHU` 探测或写入受限时自动回退）

> 顶栏徽章会实时显示当前连接状态：
> - **`EC`**：已通过 `InsydeDCHU + AcpiBridge` 正常连接硬件
> - **`WMI`**：已通过 `CLEVO_GET` WMI 兼容通道连接
> - **`模拟`**：未检测到蓝天硬件环境或缺少 `InsydeDCHU.dll`（可打开「设备」页查看具体诊断提示）

### 3. 如果提示缺少 `InsydeDCHU.dll` 或控制被覆盖
- **缺少 DLL**：请确保电脑已安装本机对应的官方 Control Center 或 `AcpiBridge` 驱动（只需装驱动，无需打开原厂 UWP 界面）；或自行从本机原厂驱动包中提取 `InsydeDCHU.dll` 放到 `clevo-app.exe` 同级目录。
- **风扇 / 性能模式被原厂服务重置**：右键 **以管理员身份运行** `clevo-app.exe`，前往「**设置 → 原厂服务 (`CCDCHUService`)**」将其挂起即可（仅此操作需要管理员权限，日常运行无需 UAC）。
- **自定义数据与开机自启**：配置文件与自定义二维 EC 曲线保存在 `%APPDATA%\ClevoControlPanel\config.json`；在「设置」中开启「开机自动启动」即可登录时静默驻留托盘（`Ctrl + Q` 全局唤起/隐藏）。
- **启动恢复性能模式（默认关闭）**：仅针对部分重启后 EC 冷启动锁频的机型（如 `MEOW R16 24H`）；开启后会在启动软件时于后台重发上次保存的性能模式（EC 未就绪时 1.5 秒后自动重试一次），正常机型保持关闭即可。

---

## 快速构建与测试

### 环境要求
- Windows 10 / 11 x64
- Rust 工具链（Edition 2024，如 `x86_64-pc-windows-gnu`）
- 原厂 `InsydeDCHU.dll` 放置于运行目录（本仓库与 Release 不分发 OEM 二进制文件）

### 运行测试
```powershell
cargo test --workspace
```

### 编译 Release
```powershell
cargo build --release -p clevo-app
```
生成的可执行文件位于 `target/release/clevo-app.exe`。

### 常用调试参数
- `--mock`：无硬件模拟模式
- `--minimized`：启动后静默驻留系统托盘
- `--snap <path>` / `--scene <name>`：无头 GPU 渲染截图（支持 `cooling`、`cooling-turbo`、`lighting`、`devices`、`settings`、`dark` 等）

---

## 项目结构

```text
.
├── Cargo.toml                  # Rust 工作区与 Release 配置
├── crates/
│   ├── clevo-core/             # InsydeDCHU FFI、遥测解析、显示/电源/风扇/键盘/电池硬件层
│   └── clevo-app/
│       └── src/
│           ├── glass_fx.rs     # rune-fx 局部 GPU 液态玻璃合成器与光学透镜参数
│           ├── theme.rs        # 浅/深色线性 RGB 主题与 6 套强调色
│           ├── widgets.rs      # 旋转涡轮风扇、环形表盘、可拖拽 EC 曲线与温度趋势图
│           ├── views/          # 按页面拆分的 5 页界面、悬浮导航与公共控件
│           ├── state.rs        # 应用状态、曲线插值与历史采样缓冲
│           ├── hotkey.rs       # 配置持久化与全局热键守护进程
│           ├── icon_raster.rs  # 应用/托盘图标共享光栅化函数
│           ├── icons.rs        # 矢量图标与 9 叶涡轮转子路径
│           ├── tray.rs         # 系统托盘菜单与图标
│           └── main.rs         # 窗口启动、后台采样调度与单元测试
├── docs/                       # 界面预览截图与交流群二维码
├── .github/workflows/          # GitHub Actions CI 自动构建与测试
├── LICENSE                     # MIT License
└── README.md
```

---

## 关于项目

| 项目 | 说明 |
| :--- | :--- |
| **当前版本** | `v2.2.0` |
| **技术栈** | Rust 2024 · [Rune GPU UI](https://github.com/anomalyco/rune) · `rune-fx` WGPU 液态玻璃 |
| **作者** | **xukuncai** |
| **联系邮箱** | `xukuncai0001@gmail.com` |
| **交流 QQ 群** | **蓝天模具交流群**：`1092104015` |
| **开源协议** | [MIT License](LICENSE) |

如果这个项目对你有帮助，欢迎点一个 **Star ⭐** 或提交 **Issue / PR** 反馈更多蓝天模具机型的适配情况！

---

## 免责声明

- OEM 的 `InsydeDCHU.dll`、`AcpiBridge` 驱动及相关固件不包含在本仓库及 Release 压缩包中，其版权归原厂所有；用户需自行确保本机已安装官方驱动环境。
- 本项目与 Clevo、Insyde 及任何 OEM 厂商无官方关联。风扇、功耗与硬件开关控制存在一定风险，请在确认自身机型兼容性后使用。
