//! 轻量自动更新（方案 B）：
//! - 并行查询 Gitee / GitHub 的 Releases API（latest），取版本号最高者；
//! - 下载 Release 附件中的 NSIS 安装包（Gitee 优先，失败自动切 GitHub 镜像）；
//! - 以被动模式（/P /R）拉起安装包覆盖安装，安装完成后自动重启 MeowKeys。
//!
//! 发版只需在两个仓库的 Releases 里上传 `MeowKeys_x.y.z_x64-setup.exe`，Tag 填 `vx.y.z`。

use serde::Serialize;
use std::cmp::Ordering as CmpOrdering;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const GITEE_REPO: &str = "chenyu_li/meowkeys";
pub const GITHUB_REPO: &str = "Leooooo-00/MeowKeys";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_API_BYTES: usize = 1024 * 1024;
const MAX_INSTALLER_BYTES: u64 = 300 * 1024 * 1024;
const MIN_INSTALLER_BYTES: u64 = 64 * 1024;
const ALLOWED_DOWNLOAD_HOSTS: [&str; 3] = ["gitee.com", "github.com", "githubusercontent.com"];

static CANCEL: AtomicBool = AtomicBool::new(false);
static DOWNLOADING: AtomicBool = AtomicBool::new(false);
static LAST_CHECK: Mutex<Option<UpdateInfo>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current: String,
    pub version: String,
    pub notes: String,
    /// 首选下载地址（兼容旧版设置面板的 `file` 字段）
    pub file: Option<String>,
    /// 全部可用下载地址（Gitee 在前，GitHub 在后）
    pub mirrors: Vec<String>,
    pub size: Option<u64>,
    pub source: String,
    pub gitee_page: String,
    pub github_page: String,
    /// 某个源查询失败时的提示（另一个源成功时依然返回结果）
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
struct ReleaseInfo {
    source: &'static str,
    version: String,
    parsed: Vec<u64>,
    notes: String,
    asset_url: Option<String>,
    size: Option<u64>,
}

// ───────────────────────────── 版本号 ─────────────────────────────

fn normalize_tag(tag: &str) -> String {
    tag.trim().trim_start_matches(['v', 'V']).to_string()
}

fn parse_version(s: &str) -> Option<Vec<u64>> {
    let core = normalize_tag(s);
    let core = core.split(['-', '+']).next().unwrap_or_default();
    if core.is_empty() {
        return None;
    }
    core.split('.')
        .map(|p| p.trim().parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()
}

fn cmp_versions(a: &[u64], b: &[u64]) -> CmpOrdering {
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            CmpOrdering::Equal => continue,
            other => return other,
        }
    }
    CmpOrdering::Equal
}

// ───────────────────────────── HTTP（WinHTTP） ─────────────────────────────

struct Response {
    content_length: Option<u64>,
    content_type: String,
}

#[cfg(windows)]
fn http_get<F>(url: &str, accept: &str, mut sink: F) -> Result<Response, String>
where
    F: FnMut(&Response, &[u8]) -> Result<(), String>,
{
    use std::ffi::c_void;
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH,
        WINHTTP_QUERY_CONTENT_TYPE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let (https, host, port, path) = crate::platform::ai::parse_api_url(url)?;
    if !https {
        return Err("更新地址必须使用 HTTPS".to_string());
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let ua = wide(&format!("MeowKeys-Updater/{CURRENT_VERSION}"));
    let host_w = wide(&host);
    let path_w = wide(&path);
    let verb_w = wide("GET");
    let headers_w: Vec<u16> = format!("Accept: {accept}\r\n").encode_utf16().collect();

    unsafe {
        let mut raw = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if raw.is_null() {
            raw = WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
        }
        let session = Handle(raw);
        if session.0.is_null() {
            return Err("无法初始化网络会话".to_string());
        }
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);

        let conn = Handle(WinHttpConnect(session.0, host_w.as_ptr(), port, 0));
        if conn.0.is_null() {
            return Err(format!("无法连接 {host}"));
        }
        let req = Handle(WinHttpOpenRequest(
            conn.0,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if req.0.is_null() {
            return Err("创建网络请求失败".to_string());
        }
        WinHttpAddRequestHeaders(
            req.0,
            headers_w.as_ptr(),
            headers_w.len() as u32,
            WINHTTP_ADDREQ_FLAG_ADD,
        );
        if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0
        {
            return Err(format!("连接 {host} 超时或网络不可达"));
        }

        let mut status = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut _,
            &mut size,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err("无法读取 HTTP 状态码".to_string());
        }
        if !(200..300).contains(&status) {
            return Err(match status {
                404 => format!("{host} 上还没有发布版本（HTTP 404）"),
                403 | 429 => format!("{host} 请求过于频繁，请稍后再试（HTTP {status}）"),
                _ => format!("{host} 返回 HTTP {status}"),
            });
        }

        let mut len = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let content_length = (WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut len as *mut u32 as *mut _,
            &mut size,
            std::ptr::null_mut(),
        ) != 0)
            .then_some(len as u64);

        let mut ct_buf = [0u16; 256];
        let mut ct_size = (ct_buf.len() * 2) as u32;
        let content_type = if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_CONTENT_TYPE,
            std::ptr::null(),
            ct_buf.as_mut_ptr() as *mut _,
            &mut ct_size,
            std::ptr::null_mut(),
        ) != 0
        {
            String::from_utf16_lossy(&ct_buf[..(ct_size as usize / 2).min(ct_buf.len())])
        } else {
            String::new()
        };

        let resp = Response {
            content_length,
            content_type,
        };
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(req.0, &mut avail) == 0 {
                return Err("网络连接中断".to_string());
            }
            if avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len());
            let mut read = 0u32;
            if WinHttpReadData(req.0, buf.as_mut_ptr() as *mut _, want as u32, &mut read) == 0 {
                return Err("读取网络数据失败".to_string());
            }
            if read == 0 {
                break;
            }
            sink(&resp, &buf[..read as usize])?;
        }
        Ok(resp)
    }
}

#[cfg(not(windows))]
fn http_get<F>(_url: &str, _accept: &str, _sink: F) -> Result<Response, String>
where
    F: FnMut(&Response, &[u8]) -> Result<(), String>,
{
    Err("当前仅支持 Windows 平台自动更新".to_string())
}

fn http_get_bytes(url: &str, max: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    http_get(url, "application/json", |_, chunk| {
        if out.len() + chunk.len() > max {
            return Err("服务器响应过大".to_string());
        }
        out.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(out)
}

// ───────────────────────────── 检查更新 ─────────────────────────────

fn fetch_release(source: &'static str) -> Result<ReleaseInfo, String> {
    let url = match source {
        "Gitee" => format!("https://gitee.com/api/v5/repos/{GITEE_REPO}/releases/latest"),
        _ => format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest"),
    };
    let raw = http_get_bytes(&url, MAX_API_BYTES)?;
    let json: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| format!("{source} 返回了无法解析的数据"))?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("{source} 上还没有发布版本"))?;
    let parsed = parse_version(tag).ok_or_else(|| format!("{source} 版本号格式无效：{tag}"))?;
    let notes: String = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .chars()
        .take(4000)
        .collect();

    let mut best: Option<(i32, String, Option<u64>)> = None;
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or_default();
            let Some(dl) = a.get("browser_download_url").and_then(|v| v.as_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".exe") {
                continue;
            }
            let score = if lower.contains("setup") { 2 } else { 1 };
            if best.as_ref().map_or(true, |(s, _, _)| score > *s) {
                best = Some((
                    score,
                    dl.to_string(),
                    a.get("size").and_then(|v| v.as_u64()),
                ));
            }
        }
    }
    let (asset_url, size) = best.map_or((None, None), |(_, u, s)| (Some(u), s));
    Ok(ReleaseInfo {
        source,
        version: normalize_tag(tag),
        parsed,
        notes,
        asset_url,
        size,
    })
}

pub fn check_for_update() -> Result<UpdateInfo, String> {
    let (gitee, github) = std::thread::scope(|s| {
        let g = s.spawn(|| fetch_release("Gitee"));
        let h = s.spawn(|| fetch_release("GitHub"));
        (
            g.join()
                .unwrap_or_else(|_| Err("Gitee 查询异常".to_string())),
            h.join()
                .unwrap_or_else(|_| Err("GitHub 查询异常".to_string())),
        )
    });

    let mut errors = Vec::new();
    let mut releases = Vec::new();
    for r in [gitee, github] {
        match r {
            Ok(rel) => releases.push(rel),
            Err(e) => errors.push(e),
        }
    }
    let Some(best) = releases
        .iter()
        .max_by(|a, b| cmp_versions(&a.parsed, &b.parsed))
        .cloned()
    else {
        return Err(format!("检查更新失败：{}", errors.join("；")));
    };

    let current = parse_version(CURRENT_VERSION).unwrap_or_default();
    let same: Vec<&ReleaseInfo> = releases
        .iter()
        .filter(|r| cmp_versions(&r.parsed, &best.parsed) == CmpOrdering::Equal)
        .collect();
    let mirrors: Vec<String> = same.iter().filter_map(|r| r.asset_url.clone()).collect();
    let notes = same
        .iter()
        .map(|r| r.notes.trim())
        .find(|n| !n.is_empty())
        .unwrap_or_default()
        .to_string();

    let info = UpdateInfo {
        available: cmp_versions(&best.parsed, &current) == CmpOrdering::Greater,
        current: CURRENT_VERSION.to_string(),
        version: best.version.clone(),
        notes,
        file: mirrors.first().cloned(),
        mirrors,
        size: same.iter().find_map(|r| r.size),
        source: same
            .iter()
            .map(|r| r.source)
            .collect::<Vec<_>>()
            .join(" / "),
        gitee_page: format!("https://gitee.com/{GITEE_REPO}/releases"),
        github_page: format!("https://github.com/{GITHUB_REPO}/releases/latest"),
        errors,
    };
    *crate::lock_or_recover(&LAST_CHECK) = Some(info.clone());
    Ok(info)
}

pub fn last_check() -> Option<UpdateInfo> {
    crate::lock_or_recover(&LAST_CHECK).clone()
}

/// 启动后延迟静默检查一次；仅在有新版本时通知前端，断网/失败完全不打扰。
pub fn spawn_startup_check(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("update-check".to_string())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(15));
            if let Ok(info) = check_for_update() {
                if info.available {
                    let _ = app.emit("pet-update-available", &info);
                }
            }
        });
}

// ───────────────────────────── 下载 ─────────────────────────────

fn update_dir() -> PathBuf {
    std::env::temp_dir().join("MeowKeys-update")
}

fn url_host(url: &str) -> String {
    crate::platform::ai::parse_api_url(url)
        .map(|(_, h, _, _)| h)
        .unwrap_or_else(|_| "未知来源".to_string())
}

fn validate_download_url(url: &str) -> Result<(), String> {
    let (https, host, _, _) = crate::platform::ai::parse_api_url(url)?;
    let host = host.to_ascii_lowercase();
    let allowed = ALLOWED_DOWNLOAD_HOSTS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")));
    if !https || !allowed {
        return Err(format!("不受信任的下载地址：{host}"));
    }
    Ok(())
}

fn is_pe_file(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 2];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .map(|_| &head == b"MZ")
        .unwrap_or(false)
}

fn download_one(app: &AppHandle, url: &str, part: &Path) -> Result<(), String> {
    use std::io::Write;
    let host = url_host(url);
    let file = std::fs::File::create(part).map_err(|e| format!("无法创建临时文件：{e}"))?;
    let mut writer = std::io::BufWriter::new(file);
    let mut downloaded: u64 = 0;
    let mut last_emit: Option<Instant> = None;

    let resp = http_get(url, "application/octet-stream, */*", |resp, chunk| {
        if CANCEL.load(Ordering::SeqCst) {
            return Err("已取消下载".to_string());
        }
        if downloaded == 0 && resp.content_type.to_ascii_lowercase().contains("text/html") {
            return Err("服务器返回了网页而不是安装包（可能需要登录）".to_string());
        }
        downloaded += chunk.len() as u64;
        if downloaded > MAX_INSTALLER_BYTES {
            return Err("安装包体积异常".to_string());
        }
        writer
            .write_all(chunk)
            .map_err(|e| format!("写入安装包失败：{e}"))?;
        if last_emit.map_or(true, |t| t.elapsed() >= Duration::from_millis(150)) {
            last_emit = Some(Instant::now());
            let percent = resp
                .content_length
                .filter(|t| *t > 0)
                .map(|t| (downloaded as f64 / t as f64 * 100.0).min(100.0));
            let _ = app.emit(
                "update-progress",
                serde_json::json!({
                    "percent": percent,
                    "downloaded": downloaded,
                    "total": resp.content_length,
                    "source": host,
                }),
            );
        }
        Ok(())
    })?;
    writer.flush().map_err(|e| format!("写入安装包失败：{e}"))?;
    drop(writer);

    if let Some(total) = resp.content_length {
        if total > 0 && downloaded != total {
            return Err("下载不完整，请重试".to_string());
        }
    }
    if downloaded < MIN_INSTALLER_BYTES || !is_pe_file(part) {
        return Err("下载的文件不是有效的安装包（可能需要登录）".to_string());
    }
    let _ = app.emit(
        "update-progress",
        serde_json::json!({ "percent": 100.0, "downloaded": downloaded, "total": downloaded, "source": host }),
    );
    Ok(())
}

pub fn download_installer(
    app: &AppHandle,
    urls: &[String],
    version: &str,
) -> Result<PathBuf, String> {
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err("已有更新正在下载中".to_string());
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            DOWNLOADING.store(false, Ordering::SeqCst);
        }
    }
    let _reset = Reset;
    CANCEL.store(false, Ordering::SeqCst);

    let dir = update_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建下载目录：{e}"))?;
    let safe_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .take(32)
        .collect();
    let safe_ver = if safe_ver.is_empty() {
        "latest".to_string()
    } else {
        safe_ver
    };
    let dest = dir.join(format!("MeowKeys_{safe_ver}_x64-setup.exe"));
    let part = dir.join(format!("MeowKeys_{safe_ver}_x64-setup.exe.part"));

    // 清理旧版本残留的安装包
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p != dest && p.is_file() {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    if dest.is_file() && is_pe_file(&dest) {
        // 已经下载过同一版本，直接复用
        return Ok(dest);
    }

    let mut errors = Vec::new();
    for url in urls.iter().filter(|u| !u.trim().is_empty()).take(4) {
        if let Err(e) = validate_download_url(url) {
            errors.push(e);
            continue;
        }
        match download_one(app, url, &part) {
            Ok(()) => {
                let _ = std::fs::remove_file(&dest);
                std::fs::rename(&part, &dest).map_err(|e| format!("保存安装包失败：{e}"))?;
                return Ok(dest);
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                if CANCEL.load(Ordering::SeqCst) {
                    return Err("已取消下载".to_string());
                }
                errors.push(format!("{}：{e}", url_host(url)));
            }
        }
    }
    if errors.is_empty() {
        return Err("该版本没有可下载的安装包".to_string());
    }
    Err(format!("下载失败（{}）", errors.join("；")))
}

pub fn cancel_download() {
    CANCEL.store(true, Ordering::SeqCst);
}

// ───────────────────────────── 安装 ─────────────────────────────

fn validated_installer_path(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    let canon = p
        .canonicalize()
        .map_err(|_| "安装包不存在，请重新下载".to_string())?;
    let dir = update_dir()
        .canonicalize()
        .map_err(|_| "安装包不存在，请重新下载".to_string())?;
    let is_exe = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !canon.starts_with(&dir) || !is_exe || !is_pe_file(&p) {
        return Err("安装包路径无效".to_string());
    }
    Ok(p)
}

/// 以被动模式拉起 NSIS 安装包：/P 只显示进度条无需点击，/R 安装完成后自动重启应用。
pub fn launch_installer(path: &str) -> Result<(), String> {
    let p = validated_installer_path(path)?;
    std::process::Command::new(&p)
        .args(["/P", "/R"])
        .spawn()
        .map_err(|e| format!("启动安装程序失败：{e}"))?;
    Ok(())
}

pub fn reveal(path: &str) -> Result<(), String> {
    let p = validated_installer_path(path)?;
    std::process::Command::new("explorer")
        .arg(format!("/select,{}", p.display()))
        .spawn()
        .map_err(|e| format!("无法打开文件夹：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        let v = |s| parse_version(s).unwrap();
        assert_eq!(
            cmp_versions(&v("v1.0.6"), &v("1.0.5")),
            CmpOrdering::Greater
        );
        assert_eq!(cmp_versions(&v("1.0.5"), &v("V1.0.5")), CmpOrdering::Equal);
        assert_eq!(cmp_versions(&v("1.1"), &v("1.0.9")), CmpOrdering::Greater);
        assert_eq!(
            cmp_versions(&v("1.0.10"), &v("1.0.9")),
            CmpOrdering::Greater
        );
        assert_eq!(
            cmp_versions(&v("1.0.5-beta"), &v("1.0.5")),
            CmpOrdering::Equal
        );
        assert!(parse_version("latest").is_none());
    }

    #[test]
    fn validates_download_hosts() {
        assert!(validate_download_url(
            "https://gitee.com/chenyu_li/meowkeys/releases/download/v1.0.6/a.exe"
        )
        .is_ok());
        assert!(validate_download_url(
            "https://github.com/Leooooo-00/MeowKeys/releases/download/v1.0.6/a.exe"
        )
        .is_ok());
        assert!(validate_download_url("https://objects.githubusercontent.com/x/a.exe").is_ok());
        assert!(validate_download_url("https://evilgithub.com/a.exe").is_err());
        assert!(validate_download_url("http://gitee.com/a.exe").is_err());
    }
}
