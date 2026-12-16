<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="MeowKeys" />

# MeowKeys

**基于 Tauri 2 + Rust + Canvas 2D 的 Windows 键鼠同步桌面宠物伴侣**

你敲键盘、动鼠标，它就同步敲击、追随视线；自带音乐伴侣与逐行歌词、毛玻璃控制面板、AI 对话、番茄钟与窗口切换轮盘。

[![Version](https://img.shields.io/badge/version-v1.0.5-blue.svg)](https://github.com/Leooooo-00/MeowKeys/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6.svg)](https://github.com/Leooooo-00/MeowKeys/releases)
[![Stack](https://img.shields.io/badge/built%20with-Tauri%202%20%2B%20Rust-orange.svg)](https://tauri.app/)
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
[![GitHub](https://img.shields.io/badge/GitHub-Leooooo--00%2FMeowKeys-181717.svg?logo=github)](https://github.com/Leooooo-00/MeowKeys)
[![Gitee](https://img.shields.io/badge/Gitee-chenyu__li%2Fmeowkeys-C71D23.svg?logo=gitee)](https://gitee.com/chenyu_li/meowkeys)

[核心特性](#核心特性) · [下载安装](#下载安装) · [快捷键](#快捷键) · [自动更新](#自动更新) · [从源码构建](#从源码构建) · [目录结构](#目录结构)

</div>

---

## 核心特性

### 1. 键鼠同步与多猫互动
- **8 只猫咪品种**：内置黑猫、暹罗猫、黄粽子、旺财、奶牛猫、布偶猫、豹猫、狸花猫，支持自定义每只猫咪的昵称。
- **实时键鼠同步**：全局低级键鼠钩子捕获敲键与鼠标移动，小猫同步敲击键帽并追随视线；支持手部抬起防粘连、按键气泡与键帽刻字开关。
- **切换对峙与定时轮班**：切猫时可播放对峙动画与配音，支持按设定分钟数自动轮班换猫。
- **互动与个性化**：支持点击猫叫、喂小鱼干互动；提供 **8 套键鼠专属配色主题**（经典米白、复古暖咖、暗夜黑曜、樱花粉、抹茶青、冰川蓝、薰衣草紫、赛博霓虹），仅改变键鼠外设色调不影响猫咪毛色；支持导入自定义按键音效（`.wav`/`.mp3`）与自定义猫咪 JSON 预设。

### 2. 桌面音乐伴侣 & 顶部灵动岛
- **专用音乐软件白名单**：仅响应酷狗音乐、网易云音乐、QQ 音乐、酷我音乐、汽水音乐、Spotify、Apple Music、洛雪音乐、foobar2000 等专用音乐播放器，浏览器、视频软件与游戏语音不会误触发；未播放时自动隐藏音乐栏。
- **酷狗深度适配与逐行歌词**：支持读取酷狗实时播放进度，同步拉取封面与逐行滚动歌词（超长歌词横向跑马灯 + 背景亮度自适应文字颜色）。
- **毛玻璃音乐面板 & 灵动岛**：封面取色动态主题、进度条点击/拖拽快进、滚轮调节系统音量、专辑封面单击播放/暂停、滚轮切歌；提供 **6 档** 小猫随节拍点头律动，支持屏幕顶部灵动岛模式。

### 3. AI 对话面板 & 主动冒泡
- **AI 对话面板（`Meow`）**：双击小猫或点击底部 HUD 呼出独立半透明毛玻璃对话窗；支持 OpenAI 兼容接口，内置 **DeepSeek / 通义千问 / OpenAI / Ollama 本地模型** 一键预设，聊天记录本地持久化保存。
- **漫画风主动冒泡**：每隔设定分钟数，在远离屏幕边缘的一侧弹出手绘漫画风气泡，主动与你互动。

### 4. 效率工具箱 & 系统体验
- **番茄钟 & 喝水提醒 & 待办清单**：专注/休息倒计时（基于截止时间计算，系统休眠唤醒不漂移）、定时喝水提醒、独立毛玻璃待办清单。
- **打工统计**：实时记录今日敲键数、点击数、实时 WPM、峰值 WPM 与各猫咪值班时长。
- **双层液态玻璃窗口切换轮盘**：配色跟随音乐封面主题，支持鼠标左右键同时按住、中键、侧键或自定义键盘快捷键呼出，快速切换窗口；全屏应用时自动停用。
- **贴心系统细节**：靠近屏幕边缘自动吸附；Win+D「显示桌面」时桌宠保持可见；支持手动隐私模式（隐藏具体键位）、全屏应用自动收起、开机自启动与多面板内存优化。

---

## 下载安装

前往 Releases 页面下载最新的 Windows 安装包（`MeowKeys_x.y.z_x64-setup.exe`）：

- **GitHub Releases**：<https://github.com/Leooooo-00/MeowKeys/releases>
- **Gitee Releases（国内推荐）**：<https://gitee.com/chenyu_li/meowkeys/releases>

### 系统要求与数据目录
- **系统要求**：Windows 10 / Windows 11（64 位），系统需已安装 Microsoft Edge WebView2 Runtime（Win10/Win11 通常已自带）。
- **安装方式**：当前用户模式（`currentUser`）NSIS 安装包，无需管理员权限即可安装与自动覆盖更新。
- **配置与统计目录**：所有用户配置、AI 设置、自定义预设与每日统计均保存在本地 `%APPDATA%\com.clackclack.dev\`。

---

## 快捷键

| 快捷键 | 功能 | 说明 |
| :--- | :--- | :--- |
| `Ctrl + Alt + C` | 显示 / 隐藏桌宠 | 快速切换桌宠可见性 |
| `Ctrl + Alt + T` | 切换鼠标完全穿透 | 穿透模式下鼠标点击直接落到下层窗口 |
| `Ctrl + Alt + N` | 切换下一只值班猫咪 | 轮流切换内置猫咪品种 |
| `Ctrl + Alt + E` | 打开 / 隐藏控制面板 | 呼出设置、统计、番茄钟、主题与轮盘配置 |
| `鼠标左键 + 右键` | 呼出窗口切换轮盘 | 默认组合，可在控制面板「窗口切换」中改为中键、侧键或键盘快捷键 |

---

## 自动更新

从 **v1.0.5** 起，MeowKeys 内置了基于 **Gitee / GitHub Releases** 的双源轻量自动更新器：

- 启动约 15 秒后在后台静默检查一次；发现新版本时小猫会冒泡提示，断网或查询失败不打扰。
- 可随时打开 **控制面板 → 设置 → 关于与更新** 手动检查更新、查看更新日志、一键下载（Gitee 优先，失败自动切换 GitHub 镜像）并自动覆盖安装重启。
- 如遇网络拦截直链下载，面板同时提供 Gitee / GitHub 发布页直达按钮。

> 维护者发版说明请参阅 [RELEASING.md](RELEASING.md)。

---

## 从源码构建

### 环境准备
- **Node.js** 18+（含 `npm`）
- **Rust**（`rustup` stable MSVC 工具链）
- **Visual Studio Build Tools**（C++ 桌面开发组件，提供 `link.exe` 与 `rc.exe`）
- **Windows WebView2 Runtime**

### 常用命令
```powershell
# 1. 安装前端与 Tauri CLI 依赖
npm install

# 2. 运行前端 JS 语法检查
npm test

# 3. 同步前端资源至 dist/（修改 frontend/ 后必须执行）
npm run build

# 4. 运行 Rust 单元测试
cargo test --manifest-path src-tauri/Cargo.toml --lib

# 5. 启动开发调试模式
npm run tauri -- dev

# 6. 构建 Windows NSIS 安装包
npm run tauri -- build
```

---

## 目录结构

```text
MeowKeys-source/
├── package.json                 # 前端脚本与 Tauri CLI 依赖
├── scripts/build-frontend.mjs   # 前端 JS 语法检查与 dist/ 同步脚本
├── frontend/                    # 前端页面与交互模块（Canvas 桌宠、毛玻璃面板、轮盘等）
│   ├── index.html               # 主桌宠透明窗口
│   ├── enhancements.html        # 控制面板窗口
│   ├── music-panel.html         # 音乐控制面板
│   ├── chat-panel.html          # AI 对话面板
│   ├── todo-panel.html          # 待办清单面板
│   ├── island.html              # 顶部灵动岛窗口
│   ├── wheel.html               # 窗口切换轮盘窗口
│   └── assets/                  # JS 模块、样式与音效素材
├── src-tauri/                   # Rust / Tauri 2 后端
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       ├── lib.rs               # 命令注册、多线程调度与状态同步
│       ├── tray.rs              # 系统托盘与多窗口管理
│       ├── updater.rs           # Gitee / GitHub 双源自动更新器
│       ├── settings.rs          # 基础设置持久化
│       ├── enhancements.rs      # 增强配置持久化与校验
│       ├── stats.rs             # 敲键/点击/WPM 统计
│       ├── input.rs             # 键鼠事件状态机
│       └── platform/            # Windows 原生能力（低级钩子、SMTC/酷狗音乐、AI 客户端、轮盘）
├── docs/DEV_NOTES.md            # 架构备忘与 v1.0.1–v1.0.5 详细开发交接记录
├── RELEASING.md                 # 发版与自动更新维护指南
└── LICENSE                      # MIT License
```

> 更详细的架构原理、线程模型与历史版本交接记录，请查阅 [docs/DEV_NOTES.md](docs/DEV_NOTES.md)。

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
