Apple 芯片 Mac 个人预览版（0.2.0-preview.8）

- 新增最小权限、逐 Agent 显式授权的 macOS 本机 ACP 运行宿主（`mac_personal_acp.rs`），复用 `MacObservedAcp` 与更新互锁，支持 Antigravity、DeepSeek Harness（隔离）、MiniMax Code（`--profile libravion-iso`）与 Cursor 的受控连接、模型切换、流式对话、停止、关闭与恢复。
- Antigravity 实时额度分组保护：每次发送前校验 `agy usage --json`，硬拦截 `0%` 或 `disabled` 分组（禁止静默动用 AI credits）；聊天模式默认自动拒绝工具权限。
- 扩展 Skill / MCP 显式授权附加至全部 macOS ACP Agent，并新增只读本地 MCP `initialize` + `tools/list` 探测（`inspect_local_mcp`）。
- 在「Agent 与账户」提供逐项「授权启用本机运行」入口及 Cursor `cursor-agent login` 一键复制入口。
- 维持 `AUTH-B3 REJECTED`、`AUTH-B4-T1A HOLD`、`REVIEWED_HUMAN_PTY = false`；附个人最小权限门禁重审与集中审批文档（`MAC-PERSONAL-GATE-AUDIT.md`）。

本版本用于从 Build 424 直接应用内更新，无需再次手动下载 DMG。应用仅有本地完整性签名，未经 Apple Developer ID 签名或公证；如系统拦截，请停止安装。
