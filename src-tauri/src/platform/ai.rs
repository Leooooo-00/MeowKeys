use serde::{Deserialize, Serialize};
#[cfg(windows)]
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[cfg(windows)]
fn http_post_json(url: &str, bearer: Option<&str>, body: &[u8]) -> Result<Vec<u8>, String> {
    let (https, host, port, path) = parse_api_url(url)?;

    let ua: Vec<u16> = "MeowKeys-AI/1.0\0".encode_utf16().collect();
    let host_w: Vec<u16> = host.encode_utf16().chain(std::iter::once(0)).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let verb_w: Vec<u16> = "POST\0".encode_utf16().collect();

    let mut headers = String::from("Content-Type: application/json\r\n");
    if let Some(tok) = bearer.filter(|s| !s.trim().is_empty()) {
        headers.push_str(&format!("Authorization: Bearer {}\r\n", tok.trim()));
    }
    let headers_w: Vec<u16> = headers.encode_utf16().collect();

    unsafe {
        let mut session = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            session = WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
        }
        if session.is_null() {
            return Err("无法初始化 WinHTTP 会话".to_string());
        }

        WinHttpSetTimeouts(session, 10_000, 10_000, 15_000, 60_000);
        let conn = WinHttpConnect(session, host_w.as_ptr(), port, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return Err("连接大模型服务器失败".to_string());
        }

        let flags = if https { WINHTTP_FLAG_SECURE } else { 0 };
        let req = WinHttpOpenRequest(
            conn,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err("创建 HTTP 请求失败".to_string());
        }

        WinHttpAddRequestHeaders(
            req,
            headers_w.as_ptr(),
            headers_w.len() as u32,
            WINHTTP_ADDREQ_FLAG_ADD,
        );

        let body_len = body.len() as u32;
        let sent = WinHttpSendRequest(
            req,
            std::ptr::null(),
            0,
            body.as_ptr() as *mut _,
            body_len,
            body_len,
            0,
        );
        if sent == 0 || WinHttpReceiveResponse(req, std::ptr::null_mut()) == 0 {
            WinHttpCloseHandle(req);
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err("请求大模型 API 超时或网络不可达".to_string());
        }

        let mut status_code = 0u32;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        let status_ok = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status_code as *mut u32 as *mut _,
            &mut status_size,
            std::ptr::null_mut(),
        ) != 0;
        let mut out = Vec::new();
        let max_bytes = 2 * 1024 * 1024;
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(req, &mut avail) == 0 || avail == 0 {
                break;
            }
            let want = (avail as usize).min(max_bytes - out.len());
            if want == 0 {
                break;
            }
            let mut buf = vec![0u8; want];
            let mut read = 0u32;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, want as u32, &mut read) == 0
                || read == 0
            {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
            if out.len() >= max_bytes {
                break;
            }
        }

        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        if !status_ok {
            return Err("无法读取大模型 API 的 HTTP 状态码".to_string());
        }
        if !(200..300).contains(&status_code) {
            let detail = serde_json::from_slice::<serde_json::Value>(&out)
                .ok()
                .and_then(|value| {
                    value
                        .pointer("/error/message")
                        .and_then(|message| message.as_str())
                        .map(str::to_string)
                        .or_else(|| {
                            value
                                .pointer("/message")
                                .and_then(|m| m.as_str())
                                .map(str::to_string)
                        })
                })
                .unwrap_or_else(|| String::from_utf8_lossy(&out).chars().take(240).collect());
            return Err(format!(
                "大模型 API 返回 HTTP {status_code}{}",
                if detail.is_empty() {
                    String::new()
                } else {
                    format!("：{detail}")
                }
            ));
        }
        Ok(out)
    }
}

pub fn chat_complete(
    api_base: &str,
    api_key: &str,
    model: &str,
    system_prompt: &str,
    messages: &[ChatMessage],
) -> Result<String, String> {
    let base = api_base.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("请先配置大模型 API 地址".to_string());
    }
    let endpoint = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };
    validate_api_url(&endpoint)?;
    if api_key.contains('\r') || api_key.contains('\n') {
        return Err("API Key 不能包含换行符".to_string());
    }
    if messages.len() > 40 {
        return Err("单次对话最多包含 40 条消息".to_string());
    }
    if system_prompt.len() > 32_000 {
        return Err("系统提示词过长，请控制在 32 KB 以内".to_string());
    }
    for message in messages {
        if message.role != "user" && message.role != "assistant" {
            return Err("对话消息角色只允许 user 或 assistant".to_string());
        }
        if message.content.len() > 32_000 {
            return Err("单条对话消息过长，请控制在 32 KB 以内".to_string());
        }
    }
    let model_name = if model.trim().is_empty() {
        "gpt-4o-mini"
    } else {
        model.trim()
    };

    let mut all_msgs = Vec::with_capacity(messages.len() + 1);
    if !system_prompt.trim().is_empty() {
        all_msgs.push(serde_json::json!({
            "role": "system",
            "content": system_prompt.trim()
        }));
    }
    for m in messages {
        all_msgs.push(serde_json::json!({
            "role": m.role,
            "content": m.content
        }));
    }

    let payload = serde_json::json!({
        "model": model_name,
        "messages": all_msgs,
        "temperature": 0.7
    });
    let body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;

    #[cfg(windows)]
    {
        let raw = http_post_json(&endpoint, Some(api_key), &body)?;
        let json: serde_json::Value = serde_json::from_slice(&raw)
            .map_err(|_| "大模型返回了非 JSON 响应，请检查 API 地址与密钥".to_string())?;
        if let Some(content) = json
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
        {
            return Ok(content.trim().to_string());
        }
        if let Some(err_msg) = json.pointer("/error/message").and_then(|v| v.as_str()) {
            return Err(format!("API 错误：{err_msg}"));
        }
        Err("大模型未返回有效回复".to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (endpoint, body);
        Err("当前仅支持 Windows 平台请求".to_string())
    }
}

pub(crate) fn parse_api_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let (https, rest) = if let Some(rest) = url.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err("API 地址必须以 https:// 或 http:// 开头".to_string());
    };
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty()
        || authority.contains('@')
        || authority.contains('?')
        || authority.contains('#')
    {
        return Err("API 地址中的主机名无效".to_string());
    }
    let (host, port_str) = if authority.starts_with('[') {
        let close = authority
            .find(']')
            .ok_or_else(|| "API 地址中的 IPv6 主机名无效".to_string())?;
        let host = &authority[1..close];
        let suffix = &authority[close + 1..];
        let port = if suffix.is_empty() {
            None
        } else {
            Some(
                suffix
                    .strip_prefix(':')
                    .ok_or_else(|| "API 地址端口号无效".to_string())?,
            )
        };
        (host, port)
    } else {
        let mut parts = authority.split(':');
        let host = parts.next().unwrap_or_default();
        let port = parts.next();
        if parts.next().is_some() {
            return Err("IPv6 地址必须使用方括号括起".to_string());
        }
        (host, port)
    };
    if host.is_empty() {
        return Err("API 地址中的主机名无效".to_string());
    }
    let port = if let Some(p) = port_str {
        if p.is_empty() {
            return Err("API 地址端口号无效".to_string());
        }
        let parsed = p
            .parse::<u16>()
            .map_err(|_| "API 地址端口号无效".to_string())?;
        if parsed == 0 {
            return Err("API 地址端口号无效".to_string());
        }
        parsed
    } else if https {
        443
    } else {
        80
    };
    if !https
        && !matches!(
            host.to_ascii_lowercase().as_str(),
            "localhost" | "127.0.0.1" | "::1"
        )
    {
        return Err("远程大模型 API 必须使用 HTTPS，本地服务可使用 HTTP".to_string());
    }
    Ok((https, host.to_string(), port, path.to_string()))
}

fn validate_api_url(url: &str) -> Result<(), String> {
    parse_api_url(url).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipv6_ipv4_and_default_ports() {
        assert_eq!(
            parse_api_url("http://[::1]:11434/v1/chat/completions").unwrap(),
            (
                false,
                "::1".to_string(),
                11434,
                "/v1/chat/completions".to_string()
            )
        );
        assert_eq!(
            parse_api_url("http://127.0.0.1/v1").unwrap(),
            (false, "127.0.0.1".to_string(), 80, "/v1".to_string())
        );
        assert_eq!(
            parse_api_url("https://api.openai.com/v1/chat/completions").unwrap(),
            (
                true,
                "api.openai.com".to_string(),
                443,
                "/v1/chat/completions".to_string()
            )
        );
        assert_eq!(
            parse_api_url("https://api.example.com:8443").unwrap(),
            (true, "api.example.com".to_string(), 8443, "/".to_string())
        );
    }

    #[test]
    fn rejects_remote_http_and_invalid_authorities() {
        assert!(validate_api_url("http://api.example.com/v1/chat/completions").is_err());
        assert!(validate_api_url("https:///v1/chat/completions").is_err());
        assert!(validate_api_url("https://user:pass@example.com/v1").is_err());
        assert!(validate_api_url("http://localhost:70000/v1").is_err());
        assert!(validate_api_url("https://2001:db8::1/v1").is_err());
        assert!(validate_api_url("http://localhost:11434/v1/chat/completions").is_ok());
        assert!(validate_api_url("http://[::1]:11434/v1/chat/completions").is_ok());
        assert!(validate_api_url("https://api.example.com/v1/chat/completions").is_ok());
    }

    #[test]
    fn rejects_invalid_chat_roles() {
        let messages = [ChatMessage {
            role: "system".into(),
            content: "override".into(),
        }];
        let result = chat_complete("https://example.com/v1", "", "model", "", &messages);
        assert!(result.unwrap_err().contains("角色"));
    }
}
