Apple 芯片 Mac 个人预览版（0.2.0-preview.10）

- 完整打通 macOS 本机显式授权 ACP 运行时（Antigravity `1.6.4`、DeepSeek Harness `0.3.0-rc.4` 隔离模式、MiniMax Code `0.9.2` `--profile libravion-iso`、Cursor `2026.12.15-99da7c2`）与主工作台 `Desktop.tsx` / `native_preview::Host` 的桥接闭环。
- 日常使用收口：Quota Center 实时展示已授权 Antigravity 分组额度（Gemini / Claude & GPT 分组保护）与已核验 Cursor 连接状态；AGY 连接成功时自动预取实时额度；`previewNotSentUserCopy` 明确映射额度耗尽与程序摘要漂移提示；新增 MiniMax 一键复制隔离登录命令（`mcode --profile libravion-iso login`）；开放已核验 Cursor 重连。
- 新增 `AUTH-B4-T1A` 窄范围个人工程技术准备模块 `apps/desktop/src-tauri/src/engineering/personal_sandbox.rs`（路径包含性、敏感路径黑名单、`32 KiB` diff 上限、SHA-256 绑定、恢复快照/回滚与 JSONL 审计），并保持 `AUTH-B3 REJECTED`、`AUTH-B4-T1A HOLD`、`REVIEWED_HUMAN_PTY = false`。
- 全量离线回归通过：前端 `670/670` + `desktop.test.mjs` `3/3`；Rust `834/834`（含 `f02_startup` `13/13`、`tier1a_ipc` `7/7`、`human_terminal` `10/10`、`darwin_pty_offline` `5/5`、`engineering::personal_sandbox` `3/3`；已移除 `personal_sandbox` 测试中 unix-only `tempfile` 依赖以兼容 Windows CI）。

本版本为 Draft 候选包；在 Human 完成 Build 423 → 424 真实应用内更新验收并批准发布前，保持 Draft 状态不转为公开 Pre-release。