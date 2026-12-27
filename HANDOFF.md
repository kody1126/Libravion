# Personal Stable 01 接续

执行入口为 [#49](https://github.com/waynewayne893/Libravion/issues/49)。阅读[目标](docs/GOAL.md)、[架构](docs/architecture/personal-stable.md)与[协作边界](AGENTS.md)。Kody 负责候选开发。以最新 PR 的 head 和实际检查结果为准。

## 工作分支

- Fork 为 `kody1126:collab/macos-personal-delivery-001`，从 `88862ff7b2355dc6c1990566943965e002ce18ad` 快进。
- 目标为 `waynewayne893:integration/personal-mvp-s01-s02`。此前 [#51](https://github.com/waynewayne893/Libravion/pull/51) 合入后的 `6a50612f171b020e81a60978e466cbeed1aec08d` 与上述输入树相同。[集成回执](https://github.com/waynewayne893/Libravion/issues/49#issuecomment-8117536463)
- 复用当前 Draft PR。推送前核对远端 head、未提交内容和冲突，只做快进。不要重复合入旧候选。

## 当前决策

- Mac 安装版沿用个人数据根。SQLite v12 在 v11 上增加受信 CLI 绑定和项目资源选择。升级先确认、校验备份再迁移，旧应用不能降级读取 v12。
- 桌面经 ProviderDriver 调用 App Server 和 ACP。Codex 只接受已审核发行配置。支持本机独立版选择，使用应用专属登录。账户变化使额度和发送许可失效。
- 本地 Markdown、Git 工作树和资源选择按项目生效。Mac PTY 仅离线测试传输，旧诊断宿主留在测试目标。保留 Windows Job Object。

## 剩余验证与阻塞

- 本轮采用离线验证。真实账号、计费和聊天由 Human 执行。先核实登录、模型和额度，再测多轮、停止、重连与账号变化。
- 第二个 Mac Agent 尚缺完整的可信安装、认证、会话和退出验证。须由两个可用 Provider 完成项目交接并在重启后核对历史。
- 真实工程执行、Human PTY、外部 MCP、Skill 投递、正式数据切换与安装须遵守相应授权。AUTH-B3 REJECTED，AUTH-B4-T1A HOLD。
- 以 PR 内原生 Windows 检查和目标 Mac 实际使用为准。未完成真实闭环前保持 BLOCKED。合并、Tag、Release 由 Human 决定。

[上一版完整交接](https://github.com/waynewayne893/Libravion/blob/88862ff7b2355dc6c1990566943965e002ce18ad/HANDOFF.md) · [历史资料](docs/README.md)
