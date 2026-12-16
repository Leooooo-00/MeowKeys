# MeowKeys 发版指南（自动更新 · 方案 B）

客户端内置的更新器会并行查询以下两个仓库的 **Releases（最新发行版）**，取版本号更高的一个：

| 平台 | 仓库 | 查询接口 |
| --- | --- | --- |
| Gitee（国内优先） | https://gitee.com/chenyu_li/meowkeys | `https://gitee.com/api/v5/repos/chenyu_li/meowkeys/releases/latest` |
| GitHub | https://github.com/Leooooo-00/MeowKeys | `https://api.github.com/repos/Leooooo-00/MeowKeys/releases/latest` |

> 仓库地址写在 `src-tauri/src/updater.rs` 顶部的 `GITEE_REPO` / `GITHUB_REPO`，以及
> `frontend/assets/enhancements-window.js` 的 `UPDATE_PAGES` 中。改仓库名时两处一起改。

## 每次发新版的步骤

1. **改版本号**（三处保持一致，例如 `1.0.6`）：
   - `src-tauri/Cargo.toml` → `version`
   - `src-tauri/tauri.conf.json` → `version`
   - `package.json` → `version`
2. **打包**：`npm run tauri build`，产物在
   `src-tauri/target/release/bundle/nsis/MeowKeys_1.0.6_x64-setup.exe`。
3. **在 Gitee 和 GitHub 各发布一个 Release**：
   - Tag：`v1.0.6`（必须是 `v` + 数字版本号，客户端按数字逐段比较）
   - 标题随意，正文写更新日志（会显示在客户端「设置 → 关于与更新」里）
   - 附件：上传 `MeowKeys_1.0.6_x64-setup.exe`（文件名需以 `.exe` 结尾，含 `setup` 优先）
   - 不要勾选「预发布 / Pre-release」，否则 `releases/latest` 接口不会返回它

就这些，不需要任何 JSON 清单或签名文件。

## 客户端行为

- 启动约 15 秒后静默检查一次；有新版本时小猫冒泡提示，断网 / 失败不打扰。
- 「控制面板 → 设置 → 关于与更新」可手动检查、查看更新日志、一键更新。
- 下载顺序：Gitee 附件 → GitHub 附件（自动切换）；只接受 `gitee.com`、`github.com`、
  `githubusercontent.com` 及其子域的 HTTPS 地址，并校验文件是有效的 Windows 可执行文件。
- 若两个源都下载失败（例如 Gitee 附件要求登录、GitHub 在国内超时），面板提供
  「Gitee 下载页 / GitHub 下载页」按钮，跳到浏览器手动下载。
- 「安装并重启」会以 `/P /R` 参数运行 NSIS 安装包（只显示进度条、无需点击，安装完自动重启），
  当前进程保存统计与窗口位置后退出。安装包缓存在 `%TEMP%\MeowKeys-update\`。

## 注意

- 只有内置了更新器的版本（v1.0.5 起）才能自动升级；更早的版本需要手动下载一次。
- 两个平台的版本最好同步发布。若只发了一边也能工作，只是少了一个下载镜像。
- Gitee 未认证 API 约每小时 60 次 / IP，GitHub 约 60 次 / IP，正常使用足够。
