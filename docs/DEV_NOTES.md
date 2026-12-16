# MeowKeys v1.0.5

> **当前交接说明（2026-12）**：本文件前面的 v1.0.1–v1.0.4 章节含开发过程记录。当前版本已基于 v1.0.4 升级至 **1.0.5**，判断当前功能、构建步骤和验证结果时，以文末「v1.0.5 更新记录与当前源码状态」为准。

> 一只基于 **Tauri 2 + Rust + Canvas 2D** 的 Windows 键鼠同步桌面宠物伴侣：你敲键盘、动鼠标，它也同步敲击、追随视线；自带酷狗音乐实时歌词与点头律动、极简毛玻璃音乐面板、番茄钟/喝水提醒、主动冒泡气泡以及可接入大模型的 AI 对话面板。

---

## 一、核心功能与使用说明

### 1. 桌宠交互与视觉特性
- **三只猫咪轮流值班**：支持多猫品种切换、定时自动轮班，以及手部敲击收回、实时鼠标视线追踪。
- **桌面吸附与“显示桌面”常驻**：靠近屏幕四周（含任务栏上方）自动边缘吸附；点击系统右下角「显示桌面（Win+D）」时桌宠保持可见，不随其他窗口隐藏。
- **底部控制条（楷体加粗 + 背景自适应反色）**：
  - `番茄钟`：点击开始/暂停 25:00 专注计时，提示条贴近猫咪右侧上方显示。
  - `音乐`：打开 / 关闭独立半透明毛玻璃音乐控制面板。
  - `对话`：打开 / 关闭半透明毛玻璃 AI 对话面板（也可**双击小猫**直接呼出）。
  - `控制面板`：打开 / 关闭统一设置、统计、番茄钟、主题与自定义面板。

### 2. 全局快捷键
| 快捷键 | 功能 |
| :--- | :--- |
| `Ctrl + Alt + C` | 显示 / 隐藏桌宠 |
| `Ctrl + Alt + T` | 切换鼠标完全穿透 |
| `Ctrl + Alt + N` | 切换下一只值班猫咪 |
| `Ctrl + Alt + E` | 打开 / 隐藏控制面板 |
| 鼠标左键 + 右键 | 按住呼出窗口轮盘，松开切换 |

#### 窗口切换

在控制面板的「窗口切换」页选择鼠标左右键或键盘快捷键，设置窗口数量上限（2–12，默认 8），点击「保存并应用」。如果组合键被占用，请选择其他组合。

默认先按住鼠标左右键（先后不限，间隔不超过 180 毫秒）再移动鼠标。已经开始的拖动不会触发轮盘。也可以选用中键、侧键 1、侧键 2 或键盘组合。中键和侧键模式会占用所选按键。前台应用全屏时自动暂停轮盘。

选窗时隐藏系统光标，移动鼠标高亮目标窗口。松开触发键切换窗口，回到圆心松开或按 Esc 取消。

轮盘包含当前窗口和最小化窗口。同一应用的独立窗口分别显示，浏览器标签页按窗口合并。切换前台时保留已有位置，关闭窗口后优先补空位。达到数量上限后，列表外的窗口切到前台时会占用最后一格。MeowKeys 自身不参与切换。

### 3. 音乐与歌词（仅识别专用音乐软件）
- **音乐软件白名单**：仅响应酷狗音乐、网易云音乐、QQ音乐、酷我音乐、汽水音乐、Spotify、Apple Music、洛雪音乐、foobar2000 等专用音乐播放器；浏览器、视频软件、游戏与聊天语音不会误触发。
- **自动显示 / 隐藏**：未检测到音乐软件时，自动隐藏猫头上方音乐栏、桌面浮动歌词与点头律动，检测到音乐播放后自动恢复。
- **酷狗音乐深度适配**：直接读取 `kgplayer.dll` 实时播放进度，同步拉取封面（含 SMTC 延迟/旧图重试、专辑/歌手头像兜底）与酷狗官方逐行歌词，支持平滑垂直滚动 + 超长歌词横向跑马灯 + 背景亮度自适应文字颜色。
- **快捷交互**：
  - 专辑封面 **单击** 播放/暂停，**滚轮** 切换上一首/下一首。
  - 音乐面板内可拖动标题栏/频谱区移动窗口，支持 **进度条点击/拖拽快进**、**滚轮调节系统音量**，以及一键切换 `音乐框：开/关`、`歌词：开/关`、`点头：关/微弱/柔和/适中/活泼/摇滚`。

### 4. AI 对话与主动冒泡
- **主动气泡**：每隔设定分钟数（默认 10 分钟），在远离屏幕边缘的一侧弹出黑白手绘漫画风气泡，主动与你互动两句话。
- **AI 对话面板**：支持 OpenAI 兼容接口，内置 **DeepSeek / 通义千问 / OpenAI / Ollama 本地模型** 一键预设，聊天记录本地持久化保存。

### 5. 外观主题与键鼠配色
- 在控制面板「主题/互动」中提供 **8 套键鼠专属配色**（仅改变键盘与鼠标色调，不影响猫咪自身毛色）：
  `经典米白`、`复古暖咖`、`暗夜黑曜`、`樱花粉`、`抹茶青`、`冰川蓝`、`薰衣草紫`、`赛博霓虹`。

---

## 二、目录结构与架构说明（供 AI / 开发者二次开发）

```text
MeowKeys-source/
├── package.json                    # 前端脚本与 Tauri CLI 依赖
├── scripts/build-frontend.mjs      # 前端语法检查与 dist/ 打包脚本
├── frontend/
│   ├── index.html                  # 主桌宠透明窗口入口
│   ├── music-panel.html            # 独立毛玻璃音乐面板
│   ├── enhancements.html           # 独立毛玻璃控制面板
│   ├── chat-panel.html             # 独立毛玻璃 AI 对话面板
│   ├── settings.html               # 原生设置页
│   └── assets/
│       ├── index-Jb2KTNP0.js       # 主画布猫模型与动画引擎（含外设滤镜与音乐点头注入）
│       ├── clack-enhancements.js   # 底部 HUD、上方音乐栏、滚动歌词、主动气泡、点头律动计算
│       ├── clack-enhancements.css  # 桌宠叠加层样式（HUD、漫画气泡、滚动歌词、提示条）
│       ├── music-panel.js          # 音乐面板交互、封面取色、逐字歌词、音量与进度控制
│       ├── enhancements-window.js  # 控制面板各分页与自适应主题开关
│       ├── music-dial.js / .css    # 音量和透明度 detent 旋钮
│       ├── music-theme.js          # 音乐封面取色与主题变量
│       ├── chat-panel.js           # AI 对话交互与预设管理
│       ├── chat-prompt.js / .css   # AI 对话输入框交互与样式
│       ├── wheel.js                # 窗口切换轮盘前端交互
│       └── ink-switch.js           # v1.0.2：全局复选框 → 墨水动效开关（自动升级）
└── src-tauri/
    ├── Cargo.toml                  # Rust 依赖（tauri 2, windows 0.62, windows-sys 0.59, serde）
    ├── tauri.conf.json             # Tauri 应用配置（窗口、版本、打包设置）
    ├── build.rs                    # 监听 icons/* 变更，确保图标更新后强制重嵌资源
    ├── capabilities/default.json   # main / settings / enhancements / music / chat 窗口权限
    ├── icons/                      # 全套透明圆角图标（icon.ico / icon.png / 128x128 / 32x32）
    └── src/
        ├── main.rs                 # Windows 入口
        ├── lib.rs                  # 多线程调度（smtc-media-host / music-enricher / 30Hz emitter）、WebView2 低内存参数
        ├── tray.rs                 # 系统托盘菜单、控制/音乐/对话子窗口按需创建与销毁
        ├── settings.rs             # 基础设置持久化（兼容 %APPDATA%\com.clackclack.dev\）
        ├── enhancements.rs         # 增强配置持久化（音乐开关、点头幅度、AI 配置、主题等）
        ├── stats.rs                # 今日敲击/点击/WPM/值班猫咪时长统计
        ├── input.rs                # 键鼠事件状态机、手部抬起防粘连、隐私模式过滤
        └── platform/
            ├── mod.rs              # 平台层导出
            ├── windows.rs          # 全局键鼠低级钩子、热键防抖、吸附、背景亮度采样、单实例互斥锁
            ├── music.rs            # SMTC 音乐软件白名单、酷狗内存进度读取、WinHTTP 直连优先封面/歌词抓取、系统音量
            └── ai.rs               # OpenAI 兼容 WinHTTP POST 客户端
```

### 给后续 AI 开发的架构备忘
1. **音乐点头联动机制**：[clack-enhancements.js](frontend/assets/clack-enhancements.js) 在 60fps `drawOverlayLoop` 中计算 `window.__CLACK_MUSIC_NOD__`；[index-Jb2KTNP0.js](frontend/assets/index-Jb2KTNP0.js) 在 `d1(t)` 调用 `ee.draw(...)` 前无损叠加 `headLean.y`、`headPitch`、`breath`、`trunk.y`、`turn`、`earLeft/Right`，绘制完毕立即恢复，确保不破坏原本弹簧物理状态和鼠标视线追踪。
2. **仅改键鼠颜色的主题滤镜**：[index-Jb2KTNP0.js](frontend/assets/index-Jb2KTNP0.js) 通过 `window.__CLACK_PERIPHERAL_FILTER__` 包裹键盘与鼠标绘制调用，避免染色影响到猫咪本体。
3. **内存优化策略**：
   - `lib.rs` 启动时设置 `WEBVIEW2_ADDITIONAL_BROWSER_ARGS`（限制 V8 堆与磁盘缓存、关闭冗余后台特性）。
   - 关闭/隐藏音乐面板、控制面板、AI 对话面板时直接调用 `win.destroy()` 释放 DOM 与毛玻璃 GPU 层，下次打开按需重建；[tray.rs](src-tauri/src/tray.rs) 内维护构建防重入标志。
   - 特效画布 `drawOverlayLoop` 空闲时自动休眠为 `120ms` 轮询；封面与歌词前端缓存通过 `putBounded` 限制上限。
4. **网络请求策略（`WinHTTP`）**：[music.rs](src-tauri/src/platform/music.rs) 对 `kugou.com` / `gtimg.cn` 采用**直连优先 + 失败回退代理**，并校验 HTTP 2xx 状态码；海外接口（`itunes.apple.com` / `lrclib.net`）采用**代理优先 + 失败回退直连**。
5. **用户配置目录**：为无缝保留既有配置（AI Key、主题、统计数据），`settings.rs`、`enhancements.rs`、`stats.rs` 仍读写 `%APPDATA%\com.clackclack.dev\`。

---

## 三、开发环境搭建与打包命令

### 1. 环境准备
- **Node.js** 18+（含 `npm`）
- **Rust**（`rustup` stable MSVC 工具链）
- **Windows WebView2 Runtime**（Win10/Win11 通常自带）

### 2. 常用命令（在 `MeowKeys-source` 目录下执行）
```powershell
# 1. 安装前端与 Tauri CLI 依赖（首次在新电脑/新目录开发时运行）
npm install

# 2. 运行前端 JS 语法检查
npm test

# 3. 运行 Rust 单元测试
cargo test --manifest-path src-tauri/Cargo.toml

# 4. 启动本地开发调试模式
npm run tauri -- dev

# 5. 仅构建发布版可执行文件（生成 src-tauri/target/release/meowkeys.exe）
npm run tauri -- build --no-bundle

# 6. 完整构建 Windows NSIS 安装包（国内如首次下载 NSIS 工具慢，可先设置本地代理环境变量）
$env:HTTPS_PROXY='http://127.0.0.1:7897'
$env:HTTP_PROXY='http://127.0.0.1:7897'
npm run tauri -- build
```

> **提示**：如修改了 `src-tauri/icons/` 下的图标文件后重新打包，若发现旧缓存未刷新，可执行一次 `cargo clean --manifest-path src-tauri/Cargo.toml -p meowkeys --release` 后再 `npm run tauri -- build`。

## v1.0.1 更新记录与交接说明

项目版本号在 `package.json`、`src-tauri/tauri.conf.json` 和 `src-tauri/Cargo.toml` 中均为 **1.0.1**。以下记录按当前源码核对，便于后续 AI 接手。

### 音乐封面与连续播放

- 修复自动切歌时异步封面补全结果串到后续歌曲的问题。补全结果会核对当前曲目，避免旧请求覆盖当前封面。
- 当前歌曲封面缺失时，即使另一首歌曲仍在补全，也会把当前歌曲的封面请求排入队列。
- 每首新曲目按标题和歌手重新解析封面，优先使用与当前曲目标识匹配的结果，降低 SMTC 缩略图更新延迟造成的错图。
- 上方音乐栏背景透明度可通过滑块调整，范围为 20% 至 90%，设置由增强配置保存。透明度只作用于音乐栏背景，文字和封面维持原有不透明度。

### 猫叫音效

- 新增 `frontend/assets/cat-meow.mp3` 与 `frontend/assets/hungry-cat.mp3` 两种素材，并在猫咪互动中按猫咪类型选择播放。
- 喂小鱼干时播放猫叫，点击小猫也会播放对应猫咪的叫声。
- 音效入口和素材映射位于 `frontend/assets/clack-enhancements.js` 的 `playCatMeow()` 与互动处理代码中。

### 开关样式尝试的当前状态

- （v1.0.1 时）所有设置开关为原来的点击打勾样式，墨水扩散与翻面开关的试验实现已撤回。
- **v1.0.2 已重新实现墨水开关并正式采用**，详见下方「v1.0.2 更新记录与交接说明」。
- 音乐面板的 `音乐框`、`歌词` 二态控件仍是原有按钮式开关。`点头` 是多档模式按钮，不是二态开关。

### 主要相关文件

| 文件 | 内容 |
| :--- | :--- |
| `src-tauri/src/platform/music.rs` | Windows 音乐会话、封面与歌词获取逻辑 |
| `frontend/assets/music-panel.js` | 音乐面板状态同步、封面展示与透明度滑块 |
| `frontend/music-panel.html` | 音乐面板控件结构与样式 |
| `frontend/assets/clack-enhancements.js` | 桌宠交互、猫叫、音乐栏透明度配置 |
| `frontend/assets/cat-meow.mp3` | 普通猫叫素材 |
| `frontend/assets/hungry-cat.mp3` | 饥饿猫叫素材 |
| `frontend/assets/enhancements-window.js` | 控制面板及设置项 |
| `scripts/build-frontend.mjs` | 检查前端 JS 语法并将 `frontend/` 复制到 `dist/` |

### 接手前验证

在 `MeowKeys-source` 目录运行 `npm test` 检查前端 JS 语法，运行 `npm run build` 更新 `dist/`。Tauri 开发调试命令为 `npm run tauri -- dev`。本项目的 `npm test` 当前只做 JS 语法检查，不包含 Rust 测试或窗口内的视觉交互测试。

## v1.0.2 更新记录与交接说明

> 本节供后续 AI / 开发者接手使用，内容按当前源码核对。v1.0.2 基于 v1.0.1 目录完整复制（排除 `node_modules`、`src-tauri/target`）后修改。
> 版本号在 `package.json`、`package-lock.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`（`meowkeys` 包条目）中均为 **1.0.2**。

### 改动总览

| # | 类型 | 内容 | 涉及文件 |
| :--- | :--- | :--- | :--- |
| 1 | UI | 全部勾选框替换为 DawnUI「Ink Switch」墨水动效开关 | `frontend/assets/ink-switch.js`（新增）、`frontend/enhancements.html`、`frontend/index.html`、`frontend/assets/clack-enhancements.css` |
| 2 | UI 修复 | 控制面板切换开关后整页重绘导致动画看不到 | `frontend/assets/ink-switch.js` |
| 3 | 音乐修复 | 暂停音乐后进度条与歌词跳回歌曲开头 | `src-tauri/src/lib.rs` |
| 4 | 版本 | 1.0.1 → 1.0.2 | 见上方版本号文件 |

### 1. 墨水开关（Ink Switch）

**效果**：深色轨道 + 圆形滑块；开启时白色"墨水"从滑块中心晕开填满轨道，滑块以弹性曲线移到右侧并变深色；轨道上的小圆点反向移动。视觉与动效参数取自用户提供的 DawnUI · 01 Elastic · Ink Switch 网页代码（原版 106×48px）。

**实现方式（`frontend/assets/ink-switch.js`，非模块普通脚本，自执行）**：
- 运行时注入 `<style id="mk-ink-style">`，无需单独 CSS 文件。
- 扫描页面所有 `input[type=checkbox]`，在原位置包一层 `<label class="mk-ink">`，结构为：
  `label.mk-ink > input[type=checkbox] + span.ink > (b.ink-dot2 + span.ink-k > i)`
- **原生 input 保留**：透明覆盖在开关上（`opacity:0`，仍可点击、Tab 聚焦、空格切换），因此原有 `id`、`querySelector('#xxx')`、`addEventListener('change')`、`e.target.checked`、代码里直接赋值 `.checked` 全部无需改动。
- 视觉状态完全由 CSS `input:checked + .ink` 驱动，不依赖 JS 维护 class。
- `MutationObserver` 监听 `document.body`，面板通过 `innerHTML` 重绘出来的新复选框会自动升级；已升级的 input 带 `data-ink-switch="1"` 防止重复包裹。
- 加 `role="switch"`；`:focus-visible` 显示蓝色描边；`:disabled` 半透明；按下时滑块轻微拉长。
- **不想被升级的复选框**：给 input 加 `data-no-ink` 属性即可保持原生样式。
- **尺寸**：所有尺寸用 `em` 表示并按原版等比换算，通过 CSS 变量 `--ink-h`（轨道高度）统一缩放：
  - 控制面板 `enhancements.html`：`.mk-ink { --ink-h: 22px; }`
  - 桌宠抽屉 `clack-enhancements.css`（文件末尾）：`.clack-row .mk-ink { --ink-h: 18px; }`
- **动画时长**：滑块 `left .65s cubic-bezier(.5,1.4,.5,1)`，墨水 `transform .75s cubic-bezier(.6,0,.3,1)`，小圆点 `.6s`（比原版略慢，便于看清）。

**引入位置**：
- `frontend/enhancements.html`：在 `enhancements-window.js` 之前加 `<script src="/assets/ink-switch.js"></script>`；删除了原来的 `input[type='checkbox'] { accent-color ... }` 规则。
- `frontend/index.html`：加 `<script defer src="/assets/ink-switch.js"></script>`（作用于 `clack-enhancements.js` 生成的桌宠抽屉 `#k-wpm`、`#k-music`）。
- `chat-panel.html`、`music-panel.html`、`settings.html` 中没有复选框，未引入。音乐面板的「音乐框/歌词」仍为原有按钮式开关，「点头」为多档按钮，均未改动。

**被替换的开关清单**（共 26 个，id 不变）：
- 控制面板·设置：`s-handover` `s-duel` `s-autoswap` `s-mirror` `s-top` `s-click` `s-reduced` `s-paused` `s-labels` `s-bubbles` `s-ksound` `s-msound` `s-priv` `s-fs` `s-auto`
- 控制面板·音乐：`mu-topbar` `mu-lrc` `mu-bounce`
- 控制面板·主题/互动：`k-wpm` `k-music` `k-bubble`
- 桌宠抽屉（`clack-enhancements.js`）：`k-wpm` `k-music`

### 2. 修复：开关动画"太快看不到"

- **原因**：`enhancements-window.js` 中 `patchSettings()` / `saveCfg()` 在 change 后会调用 `renderBody()` 用 `innerHTML` 重绘整个分页，旧开关在动画开始前就被替换；新开关首次渲染时又被设置为不播放过渡（避免已开启开关在面板打开时闪一下），所以视觉上是瞬间跳变。
- **方案**（均在 `ink-switch.js` 内）：
  - 捕获阶段监听 `document` 的 `change`，记录 `recent: Map<id, {to, start}>`。
  - 新开关升级时，若同 id 在 `ANIM_MS = 800ms` 内被用户切换过且状态一致：先加 `mk-ink-from-on/off` 类强制摆到切换前状态 → 强制 reflow → 设置负的 `--ink-delay`（等于已流逝时间）→ 移除类，让过渡从中途继续播完。
  - 普通首次渲染（打开面板、切换分页）：`mk-ink-init` 禁用过渡 + 同步 reflow 后移除，不播放动画。
- **注意**：此方案依赖复选框有 `id`。如后续新增无 id 的复选框且所在面板会在 change 后重绘，动画会再次"消失"。

### 3. 修复：暂停后进度条/歌词跳回开头

- **现象**：音乐暂停后，音乐面板、猫头上方音乐栏的进度条以及歌词都回到歌曲 0:00。
- **原因分析**：
  - `platform/music.rs` 的 `SmtcReader::poll()` 只在 **播放中** 用 `LastUpdatedTime` 外推进度；暂停时直接使用 SMTC 原始 `Position`。酷狗/网易云/QQ 等播放器常常只在切歌时刷新 SMTC 时间轴，所以暂停时原始值停留在曲目开头。
  - 酷狗走内存读取（`KuGouTimelineReader::read_position_ms`，读取 `kgplayer.dll` 中的 f64 秒数），该地址的值在暂停时也可能归零；`lib.rs` 中 `position_ms == 0` 时回退到 `kugou_pos_ms`，若其也为 0 则同样显示开头。
  - 前端 `music-panel.js` / `clack-enhancements.js` 的 `updatePosAnchor()` 在 `isPlaying` 变化时会以后端推来的 `positionMs` 作为新锚点，因此后端报 0 就直接跳回开头。
- **方案**（`src-tauri/src/lib.rs`，30Hz emitter 线程，组装 `music_state` 之后、计算 `audio_peak` 之前；无前端改动）：
  - 新增两个线程局部状态：`last_playing_pos: Option<(曲目key, 位置ms, 采样时间ms)>`、`paused_hold: Option<(曲目key, 冻结位置, 播放器报告的旧值)>`。曲目 key 为 `"{title}::{artist}"`。
  - 播放中：持续记录 `last_playing_pos`，清空 `paused_hold`。
  - 刚从播放变为暂停（5 秒内、同一曲目）且播放器报告的位置比最后播放位置小 1.5 秒以上：冻结为最后播放位置（不超过 `duration_ms`）。
  - 暂停期间：只要播放器报告值与冻结时的旧值相差 ≤1.5 秒就继续保持冻结；报告值明显变化（例如在播放器里拖动进度）则放弃冻结、采用新值。恢复播放、切歌、音乐停止都会清空状态。
- **已知局限 / 后续可改进**：
  - 暂停时在 MeowKeys 面板内拖动进度：若播放器不更新 SMTC 时间轴，后端仍报冻结值；当音量等其他字段变化触发推送时，前端可能被拉回冻结位置。可考虑让 `media_seek` 命令同步更新 `paused_hold` 的冻结值。
  - 暂停状态下若真实拖到歌曲开头附近，且播放器旧值也接近 0，会被误判为陈旧值而保持冻结。
  - 恢复播放后的进度仍由 `SmtcReader` 外推或酷狗内存决定，本次未改动。若恢复后进度偏移，需要按具体播放器排查。
  - 本修复已通过 `cargo check`，尚未在所有播放器上实测。

### 接手提示 / 调试注意事项

- **单实例锁**：`lib.rs` 启动时调用 `platform::acquire_single_instance_guard()`（全局互斥量 `Global\MeowKeysSingleInstanceMutex`），失败会 **静默退出**。如果 `npm run tauri -- dev` 后看不到窗口，先确认已退出安装版或旧的开发进程。
- **全屏自动收起**：设置项 `hideInFullscreen` 为 true 时，前台窗口铺满显示器（包括任务栏自动隐藏下的最大化窗口）会隐藏桌宠，`Win + D` 可验证。
- **配置文件位置**：`%APPDATA%\com.clackclack.dev\`（`settings.json`、`enhancements.json`、`stats.json`）。
- 前端无打包流程：`frontend/` 下就是最终代码，`npm run build` 只做 `node --check` 语法检查并复制到 `dist/`。修改前端后务必重新执行 `npm run build`，否则 `tauri build` 打包的是旧的 `dist/`。
- 修改 Rust 后需重启 `npm run tauri -- dev`；修改前端可在面板中 `Ctrl + R` 刷新。
- 当前 Rust 编译存在 3 条遗留 warning（`fetch_track_enrichment` 未使用、`music.rs:982` 多余 `mut`），与本版本改动无关。

### 本版本验证情况

- `npm run build`：10 个 JS 模块语法检查通过，`dist/` 已同步。
- `cargo check --no-default-features`：通过。
- 墨水开关：已在无头 Edge 中验证关闭/开启/动态插入三种渲染，以及"点击后立即重绘"场景下滑块按 0→约 0.7 秒的弹性曲线完整移动。
- （该段是早期验证快照，不能代表当前产物状态）当时尚未完成 Windows 安装包构建及真实播放器暂停进度测试。当前安装包位置与本轮实际执行的检查见文末「当前源码状态与 AI 开发交接」。

## v1.0.4 优化与测试

### 本版本优化
- 设置与增强配置会先写入磁盘，成功后再更新运行状态；保存失败时命令返回错误，控制面板会恢复原值并提示原因。
- 增强配置在 Rust 后端统一校验。计时与提醒值会限制在界面支持的范围内，透明度与点头幅度拒绝 NaN/无穷值，AI 配置字段及自定义预设数量也有上限。
- AI 请求会校验 API 地址、主机、端口和聊天角色，限制单次消息数量与长度。远程服务要求 HTTPS，本地回环地址仍支持 HTTP。非 2xx 响应会显示状态码和服务端错误摘要。
- 番茄钟和喝水提醒使用截止时间计算剩余秒数，WebView 休眠或定时器降频后会按实际经过时间更新。
- 新增 Rust 测试覆盖配置范围、AI 地址策略与角色校验。

### 开发测试
在 `MeowKeys-source` 目录运行：

```powershell
npm install
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build --no-bundle
```

### 桌面端手动回归
1. 打开控制面板，调整主题、音乐设置、AI 配置和番茄/喝水时长，关闭并重新打开面板，确认设置保留。
2. 将番茄钟设为 1 分钟并开始。让电脑休眠约 20 秒后唤醒，确认剩余时间按实际经过时间减少。对喝水提醒也可用 1 分钟间隔复测。
3. 使用 HTTPS 的 OpenAI 兼容 API 发送消息，确认正常回复；使用错误密钥或无效模型确认界面展示 HTTP 状态及服务端错误。
4. 在 Ollama 等本机服务上使用 `http://localhost:11434/v1` 验证本地 HTTP 仍可用。尝试远程 `http://` 地址，确认保存后发送时得到 HTTPS 提示。
5. 检查 AI 历史、音乐播放控制、隐私模式、全局快捷键、托盘菜单和多屏/缩放行为，确保原有功能回归正常。

`npm test` 仅检查前端 JavaScript 语法。桌面窗口、系统输入钩子、音乐会话、休眠恢复和网络服务需要在 Windows 桌面端手动验证。

### 1.0.4 构建产物
本次已生成 Windows x64 NSIS 安装程序：`installer/MeowKeys_1.0.4_x64-setup.exe`。源码构建目录中的可执行文件位于 `MeowKeys-source/src-tauri/target/release/meowkeys.exe`。

## v1.0.4 UI 优化

本版本在控制面板与聊天、音乐窗口中加入了六类 DawnUI 风格交互，使用独立适配代码实现：

- Equalizer 音频强度条：跟随 `audioPeak` 更新，暂停或无音频时保持低幅静态状态。
- Typing Bubble：AI 回复等待时显示三个跳动点，提供屏幕阅读器文字，并遵守减少动态效果设置。
- Underline Tabs：控制面板标签使用底部强调线，支持选中状态、焦点可见和 `aria-selected`。
- Odometer：统计数字按位进场，数值不变时不会重复播放动画。
- Toast Stack：保存成功和失败提示统一堆叠，最多保留 4 条，自动消失。
- Detent Stepper：番茄专注、休息和喝水间隔提供有档位的加减按钮，同时保留手动输入和边界限制。

### 1.0.4 测试

在 `MeowKeys-source` 目录执行：

```powershell
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build
```

安装包位于 `installer/MeowKeys_1.0.4_x64-setup.exe`。建议手动验证启动桌宠、打开控制面板、切换六个标签、播放媒体、发送 AI 消息、修改三个时间档位，以及在系统开启“减少动态效果”时确认动画停止。

## 当前源码状态与 AI 开发交接（2026-12）

### 当前版本功能摘要

以下内容按当前工作目录的源码整理，版本仍为 **1.0.4**。唯一保留的正式安装包位于上一级包目录的 `../installer/MeowKeys_1.0.4_x64-setup.exe`，本轮未重新构建安装包。为精简交接目录，已清理 `node_modules/`、生成目录 `dist/` 和 Rust 构建缓存 `src-tauri/target/`。运行或构建前先执行 `npm install` 和 `npm run build`，再执行 Rust/Tauri 命令。

- **窗口切换轮盘**：双层液态玻璃轮盘，配色跟随音乐面板封面主题；鼠标移动选择窗口并有吸附过渡，图标保留原始提取效果。全屏时禁用轮盘，当前窗口也列入以稳定位置。快捷键和数量上限可在控制面板单独配置。
- **音乐面板**：音量与不透明度控件使用可调节档位的旋钮，支持主题适配；控制面板的开关沿用 Ink Switch 动效并适配音乐主题色。歌词区域取消白底并调整行距，顶部控制项保持悬停时显示。之前尝试的音乐条喜欢按钮已删除。
- **AI 对话面板**：标题显示为 `Meow`，采用自适应高度的输入框；顶部多余的聊天/模型标题控件已移除。模型配置仍可从输入区相关控件进入。
- **稳定性与安全性**：配置持久化与输入校验、AI 请求 URL 与角色校验，以及番茄钟/喝水提醒按截止时间计算的修复，详见 v1.0.3/v1.0.4 历史记录。

### 代码入口

| 功能 | 主要文件 |
| --- | --- |
| 音乐旋钮 | `frontend/assets/music-dial.js`、`music-dial.css`、`music-panel.js` |
| 音乐面板封面主题 | `frontend/assets/music-theme.js` |
| 控制面板 Ink Switch 与分页 | `frontend/assets/ink-switch.js`、`enhancements-window.js`、`enhancements.html` |
| 窗口轮盘 | `frontend/assets/wheel.js`、`frontend/wheel.html`、`src-tauri/src/platform/windows.rs`、`src-tauri/src/tray.rs` |
| AI 输入框 | `frontend/assets/chat-prompt.js`、`chat-prompt.css`、`chat-panel.js` |
| 配置与 AI 请求验证 | `src-tauri/src/enhancements.rs`、`src-tauri/src/platform/ai.rs`、`src-tauri/src/lib.rs` |
| 前端资源同步 | `scripts/build-frontend.mjs`，把 `frontend/` 检查后复制至 `dist/` |

### 构建与验证

在 `MeowKeys-source` 目录执行：

```powershell
npm install
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml --offline --lib
npm run tauri -- dev
```

清理前已运行 `npm test`、Rust 格式检查及离线 Rust 库测试，结果分别为 14 个 JavaScript 模块语法检查通过、格式检查通过、22 项 Rust 测试通过。清理后尚未重装 npm 依赖或重新构建。未在本轮重建安装包，也未重新进行 Windows 桌面端视觉/真实播放器回归。`npm test` 只做 JavaScript 语法检查，不等同于 UI 测试。

**前端修改后先运行 `npm run build`**，否则 Tauri 打包使用的 `dist/` 可能落后于 `frontend/`。Rust 源码的单元测试可离线执行，完整 Tauri 构建和输入钩子仍需 Windows 环境。

### 建议后续改进

1. 将轮盘、音乐旋钮、主题开关、歌词和 AI 输入框的浏览器交互测试纳入仓库，替代仅存在于临时目录的手工/无头脚本。
2. 评估合并重复的封面主色提取逻辑，尤其是音乐面板、轮盘和桌宠音乐栏的主题同步，避免各自颜色算法逐渐偏离。
3. 为全局鼠标钩子、窗口焦点恢复、全屏禁用、显示缩放和播放器暂停/切歌建立固定的 Windows 手动回归清单。无头测试无法完整模拟这些系统行为。
4. `findings.txt`（约 304 KB）内容疑似搜索诊断输出，当前保留以免误删。接手者确认用途后可归档或移出源码目录。
5. 该源码目录当前没有 Git 仓库。建议后续开发建立版本控制并为稳定版本打标签，便于审阅与回退。

### 给接手 AI 的注意事项

- 先查看 `frontend/` 与 `dist/` 是否同步，再着手改 UI；改完运行 `npm run build`。
- 单实例锁可能导致重复启动的开发进程静默退出。调试启动异常时先确认旧的 MeowKeys 进程已退出，并检查 Vite 端口 1420 是否占用。
- 窗口轮盘依赖 Windows 全局输入钩子及原生窗口枚举，必须在真实 Windows 桌面验证鼠标释放、焦点切换与全屏应用行为。
- 用户配置保存在 `%APPDATA%\\com.clackclack.dev\\`。开发验证持久化时注意已有配置会影响初始状态。

---

## v1.0.5 更新记录与当前源码状态

- **版本号**：`1.0.5`（已同步更新 `package.json`、`package-lock.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`）。
- **Bug 修复**：
  - `src-tauri/src/platform/ai.rs`：提取 `parse_api_url` 统一解析与校验，修复 `[::1]:11434` 等 IPv6 本地地址发请求失败问题；`frontend/assets/chat-panel.js` 同步使用 `isLocalAiBase`（基于 `URL` 解析）。
  - `src-tauri/src/enhancements.rs` & `lib.rs`：新增 `EnhancementsConfig::apply_patch` 与 `patch_enhancements_config` 命令，音乐面板、AI 对话、控制面板和主叠加层均改为局部 patch 更新，防止全量覆盖其他设置。
  - `src-tauri/src/settings.rs` / `enhancements.rs` / `stats.rs` / `platform/wheel.rs`：新增 `write_file_atomic` 原子写入；`lib.rs` / `tray.rs` 改用 `lock_or_recover` 容错加锁。
  - `src-tauri/src/lib.rs`：修复 `open_link`（改用 Win32 `ShellExecuteW`）；修复暂停状态 `media_seek` 被 `paused_hold` 拉回的问题（新增 `pending_seek_ms` 同步）；改用 `panel_focus_mask: AtomicU8` 独立追踪多面板焦点。
  - `src-tauri/src/platform/music.rs`：`KuGouTimelineReader::read_position_ms` 改为跨 tick 非阻塞状态机 `ProbeState`，消除 ~1 秒线程阻塞。
  - `src-tauri/src/stats.rs`：`today_date_string()` 在 Windows 下改用 `GetLocalTime` 获取系统本地日期。
  - 前端：修复 `enhancements-window.js` / `music-panel.js` / `clack-enhancements.js` 的 DOM/HTML 拼接风险；修复 `wheel.js` 空标题图标异常；补充滑块 `input` 实时显示、开机自启错误提示与回滚、自定义音频 2MB 限制、JSON 失败提示与预设清空，以及按缩放比例计算的猫咪点击命中区域。
- **代码结构与可维护性优化**：
  - 新增 `frontend/assets/shared.js`，统一提供 `isTauri`、`invokeCmd`、`listenEvt`、`emitEvt`、`putBounded`、`parseLrc`、`escapeHtml`、`isLocalAiBase`、`DEFAULT_CFG`。
  - `frontend/assets/music-theme.js` 导出 `extractAccentColor`，`clack-enhancements.js` 复用该提取逻辑并移除重复实现及死代码 `getCurrentLyricLines`；`music-panel.html` 移除未使用样式 `.mk-equalizer`。
  - 缓存 `music-panel.js` 与 `clack-enhancements.js` 频谱条 DOM 节点，音乐未运行时跳过 `100ms` 音乐栏无效刷新。
  - `src-tauri/src/platform/music.rs` 复用 `base64` crate 与 `super::windows::process_name_for_hwnd`；`src-tauri/src/tray.rs` 抽离 `PanelSpec` 与 `open_or_toggle_panel`，并统一音乐面板标题为 `MeowKeys · 音乐面板`。
