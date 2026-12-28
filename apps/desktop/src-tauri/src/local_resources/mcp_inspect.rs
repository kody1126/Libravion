//! User-triggered, read-only local MCP server inspection (`initialize` +
//! `tools/list` ONLY). Never invokes `tools/call`, never exposes secrets/env,
//! requires explicit native AppKit confirmation, strips credential-like env,
//! and enforces a strict timeout and process-group teardown.

use crate::{mac_desktop, provider_stats, Core, Ipc, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};
use tauri::{Manager, WebviewWindow};

const TIMEOUT: Duration = Duration::from_secs(12);
const MAX_TOOLS: usize = 64;

#[derive(Deserialize)]
struct CodexConfig {
    #[serde(default)]
    mcp_servers: BTreeMap<String, CodexMcpEntry>,
}

#[derive(Deserialize)]
struct CodexMcpEntry {
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
}

fn safe_executable(raw: &str) -> Result<PathBuf> {
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err("仅支持检查绝对路径的本地 stdio MCP 程序".into());
    }
    let canonical = path.canonicalize()?;
    let meta = canonical.metadata()?;
    if !meta.is_file() || meta.mode() & 0o002 != 0 || meta.mode() & 0o111 == 0 {
        return Err("MCP 可执行文件类型或权限不安全".into());
    }
    Ok(canonical)
}

fn load_declared_server(name: &str) -> Result<(PathBuf, Vec<String>)> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("无法定位用户主目录")?;
    let cfg_path = home.join(".codex/config.toml");
    let raw = fs::read_to_string(&cfg_path)?;
    let parsed: CodexConfig = toml::from_str(&raw)?;
    let entry = parsed
        .mcp_servers
        .get(name)
        .ok_or("未在 ~/.codex/config.toml 中找到该 MCP 声明")?;
    let cmd = entry
        .command
        .as_deref()
        .ok_or("该 MCP 服务未配置本地 stdio command")?;
    let exe = safe_executable(cmd)?;
    Ok((exe, entry.args.clone()))
}

fn send_json_line(stdin: &mut impl Write, frame: &Value) -> Result<()> {
    let mut line = serde_json::to_string(frame)?;
    line.push('\n');
    stdin.write_all(line.as_bytes())?;
    stdin.flush()?;
    Ok(())
}

fn recv_id(reader: &mut BufReader<ChildStdout>, id: u64, deadline: Instant) -> Result<Value> {
    let mut line = String::new();
    while Instant::now() < deadline {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Err("MCP 进程在返回前已退出".into());
        }
        if line.len() > 262_144 {
            return Err("MCP 响应超过安全大小上限".into());
        }
        if let Ok(v) = serde_json::from_str::<Value>(&line) {
            if v.get("id").and_then(Value::as_u64) == Some(id) {
                return Ok(v);
            }
        }
    }
    Err("MCP 只读握手超时".into())
}

fn run_mcp_tools_list(exe: &Path, args: &[String]) -> Result<Vec<Value>> {
    let tmp = tempfile::Builder::new()
        .prefix("lv-mcp-inspect-")
        .tempdir_in("/private/tmp")?;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(tmp.path())
        .process_group(0)
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("TMPDIR", tmp.path())
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn()?;
    let pid = child.id() as i32;
    let mut stdin = child.stdin.take().ok_or("MCP stdin 不可用")?;
    let stdout = child.stdout.take().ok_or("MCP stdout 不可用")?;
    let mut reader = BufReader::new(stdout);
    let deadline = Instant::now() + TIMEOUT;
    let outcome = (|| -> Result<Vec<Value>> {
        send_json_line(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": { "name": "libravion-inspect", "version": "0.2.0" }
                }
            }),
        )?;
        let _init = recv_id(&mut reader, 1, deadline)?;
        send_json_line(
            &mut stdin,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized", "params": {} }),
        )?;
        send_json_line(
            &mut stdin,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
        )?;
        let reply = recv_id(&mut reader, 2, deadline)?;
        let tools = reply
            .pointer("/result/tools")
            .and_then(Value::as_array)
            .ok_or("MCP 未返回有效工具列表")?;
        Ok(tools
            .iter()
            .take(MAX_TOOLS)
            .map(|t| {
                let name = t["name"].as_str().unwrap_or("").chars().take(64).collect::<String>();
                let desc = t["description"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(240)
                    .collect::<String>();
                json!({ "name": name, "description": desc })
            })
            .collect())
    })();
    drop(stdin);
    if pid > 1 {
        unsafe {
            libc::kill(-pid, libc::SIGTERM);
        }
    }
    let wait_end = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < wait_end => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                if pid > 1 {
                    unsafe {
                        libc::kill(-pid, libc::SIGKILL);
                    }
                }
                let _ = child.wait();
                break;
            }
        }
    }
    let mut drain = [0u8; 16];
    let _ = reader.get_mut().read(&mut drain);
    outcome
}

#[tauri::command]
pub(crate) async fn inspect_local_mcp(window: WebviewWindow, server_name: String) -> Ipc<Value> {
    crate::only_main_window(&window)?;
    if !super::valid_name(&server_name) {
        return Err("MCP 服务名称无效".into());
    }
    tauri::async_runtime::spawn_blocking(move || -> Ipc<Value> {
        let core = window.state::<Core>();
        if provider_stats::no_provider_mode() || core.control.requested().unwrap_or(true) {
            return Err("当前运行模式不允许启动 MCP 服务探测".into());
        }
        let _hold = core.updates.begin_agent_operation()?;
        let (exe, args) = load_declared_server(&server_name).map_err(|e| e.to_string())?;
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let label = format!(
            "将临时启动并只读检查 MCP 服务「{server_name}」。\n程序：{}\n仅执行 initialize 与 tools/list，不调用任何工具，不传入个人环境变量或密钥。",
            exe.display()
        );
        window
            .run_on_main_thread(move || {
                let _ = tx.send(mac_desktop::dialog(
                    "只读探测本地 MCP 服务？",
                    &label,
                    Some("探测工具列表"),
                ));
            })
            .map_err(|_| "无法打开确认对话框")?;
        if !rx.recv().unwrap_or(false) {
            return Err("已取消 MCP 探测".into());
        }
        let tools = run_mcp_tools_list(&exe, &args).map_err(|e| e.to_string())?;
        Ok(json!({ "server": server_name, "toolCount": tools.len(), "tools": tools }))
    })
    .await
    .map_err(|_| "MCP 探测异常中断".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_relative_executable_paths() {
        assert!(safe_executable("node").is_err());
        assert!(safe_executable("./mcp").is_err());
    }

    #[test]
    fn runs_readonly_initialize_and_tools_list_without_calling_tools() {
        let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let script = dir.path().join("fake-mcp.py");
        std::fs::write(
            &script,
            r#"#!/usr/bin/env python3
import json, sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("method") == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":m["id"],"result":{"protocolVersion":"2024-11-05","capabilities":{},"serverInfo":{"name":"fake","version":"1.0"}}}), flush=True)
    elif m.get("method") == "tools/list":
        print(json.dumps({"jsonrpc":"2.0","id":m["id"],"result":{"tools":[{"name":"read_item","description":"Read metadata"}]}}), flush=True)
    elif m.get("method") == "tools/call":
        sys.exit(99)
"#,
        )
        .unwrap();
        let mut perms = std::fs::metadata(&script).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o700);
        std::fs::set_permissions(&script, perms).unwrap();
        let tools = run_mcp_tools_list(&script, &[]).unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0]["name"], "read_item");
    }
}
