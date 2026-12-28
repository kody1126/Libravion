Apple 芯片 Mac 个人预览版（0.2.0-preview.9）

- 将 macOS 本机显式授权 ACP 运行时（`mac_personal_acp.rs`）正式桥接至主工作台 `native_preview::Host` 与前端 `Desktop.tsx` / `AgentAccountCenter.tsx`，支持从主工作台直接连接、新建会话、切换模型、流式输出、停止、关闭与恢复。
- Antigravity `1.6.4` 实机通过主工作台端到端验证：额度读取（Gemini 周 75% / 5h 58%，Claude/GPT 周 0%）、`gemini-4-neon` 流式返回 `OK`、`claude-opus-5-5` 实时硬拦截（`notSent`，零 AI Credits 消费）、断开重连与会话恢复。
- DeepSeek Harness `0.3.0-rc.4`（隔离 `DSH_HOME`）实机通过连接、新建、断开与恢复；MiniMax Code `0.9.2`（隔离 `--profile libravion-iso`，不动 `~/.minimax`）与 Cursor `2026.12.15-99da7c2` 实机通过连接、诚实返回 `needsLogin` 并确认退出清理。
- 修复 `MacPersonal` 空闲元数据帧清理（`available_commands_update` / `usage_update`）、未登录 `session/list` 返回 `-32000` 时的 `needsLogin` 归类，以及 `cursor-agent` 运行时 `.running/<pid>` 临时锁目录导致在线摘要误报问题。
- 维持 `AUTH-B3 REJECTED`、`AUTH-B4-T1A HOLD`、`REVIEWED_HUMAN_PTY = false`；新增 `docs/delivery/CODEX-CONTROLLED-ENGINEERING-TEST-PLAN.md` 待 Human 审批。

本版本为 Draft 候选包；在 Human 完成 Build 423 → 424 真实应用内更新验收前，保持 Draft 状态不转为公开 Pre-release。