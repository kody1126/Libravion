Apple 芯片 Mac 个人预览版（0.2.0-preview.7）

- 轮换并启用无加密口令的 Tauri 更新签名密钥对（公钥 ID `92BEA8DBFCF8719A`），保留 Minisign 数字签名、签署版本校验与完整性验证。
- 强化 Codex 初始化路由通知（`workspaceRoutingReady`）跨 `model/list` 阶段的身份核对，避免误报「账号已变化」。
- 对齐本机 Antigravity 1.6.2–1.6.4 版本核验，补充 DeepSeek Harness 隔离模型名称、MiniMax Code 隔离认证状态与 Cursor ACP 能力限制说明。
- 保留原有数据目录、安装前快照与跨版本更新恢复机制；软件更新页仅保留「检查更新」作为主要入口。

Build 418 未内嵌更新公钥，需完成最后一次人工引导安装（0.2.0-preview.6 Build 423）；此后可由应用内直接检查并升级。应用仅有本地完整性签名，未经 Apple Developer ID 签名或公证；如系统拦截，请停止安装。
