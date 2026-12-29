Apple 芯片 Mac 个人工程候选版（0.2.0-preview.11）

- 继承 Build 429（`6da0dc18d746017f81e204cd9ddd737d3c139118` / `0.2.0-preview.10`）及 #55、#57、#58、#61、#62 成果。
- 授权与额度收口（`f1c179c6`）：macOS ACP 运行连接绑定授权快照，发送前重复校验授权与摘要；兼容 Antigravity `1.6.4` 省略 `disabled=false`，新增额度采样时间、过期状态与手动刷新；对齐 Cursor 在 `ProviderDriver` 的授权握手路由，未核验独立计费前保持不可聊天；保留 Grok Build 独立身份。
- 双 Provider 原生工作流接续探针与脱敏证据（`604b7ea3`）：保留 `#[cfg(test)]` + `#[ignore]` 的 `workflow::tests::personal_subscription_relay`（stdin 确认门禁，Release 不包含）；已实测 Codex `gpt-6.3-astra`（`sum([17,24]) -> 41`）→ Antigravity `gemini-4-neon` 复核（`PASS`），`turns=2`，人工审批保持 `waiting`，断线重连与重开 SQLite 后结果完整保留。
- 主工作台到原生 ACP 工作流桥接修复（`098fe273`）：`provider_driver/acp.rs` 对接已核验的 `mac_personal_acp` 授权 Antigravity `Connect`，`send_workflow` 补齐 `no_provider_mode` / 停机门禁、`handle_admitted_checked` 与严格 `is_not_sent_receipt` 判定；`buildAgyManifest` 在具备实时额度分组时回报 `quotaReporting: 'known'`；补充前后端定向测试。
- 工程安全加固（`f36a56e5`）：加固 `engineering/personal_sandbox.rs`（拒绝硬链接与非普通文件、快照目录与工作树严格隔离、预映像/审批摘要绑定、两阶段且保护任务后用户新编辑的回滚），保持 `AUTH-B3 REJECTED`、`AUTH-B4-T1A HOLD`、`REVIEWED_HUMAN_PTY = false`、无付费 API 调用与 `~/.minimax` 隔离。
- 验证结果（基于 `f36a56e5`）：本机 macOS 前端 `672/672`、`desktop.test.mjs` `3/3`、Rust 原生 `838 passed; 0 failed; 10 ignored`、Release 构建与 `check-release-boundary.py` 通过；PR #63 `windows-2025` 与 `macos-15` 原生 CI 状态见对应运行回执。

本版本仅作为一次性 CI 签名更新候选工件交付；不创建 Tag、不发布 Release、不自动安装至 `/Applications`。正式发布、应用内更新切换与真实工程权限均待 Human 验收批准。