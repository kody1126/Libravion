# Personal Stable 01 接续

执行入口为 [#49](https://github.com/waynewayne893/Libravion/issues/49)。阅读[目标](docs/GOAL.md)、[架构](docs/architecture/personal-stable.md)与[协作边界](AGENTS.md)。Kody 负责候选开发。以最新 PR 的 head 和实际检查结果为准。

## 工作分支

- Fork 为 `kody1126:collab/macos-personal-delivery-001`，目标为 `waynewayne893:integration/personal-mvp-s01-s02`。
- [#52](https://github.com/waynewayne893/Libravion/pull/52) 的 `540dc55c93e97a6433e84b9193b9c453b3ba6cc7` 已合入。后续修复从[集成回执](https://github.com/waynewayne893/Libravion/issues/49#issuecomment-8124066205)的 `a96aa91b6ac25ba6c38860958d84385b6aa65582` 开始，保留原历史。
- 当前只处理 [Asuka 提出的三项 P1](https://github.com/waynewayne893/Libravion/issues/49#issuecomment-8123995641)。单独提交 Draft PR，复核增量，保持视觉候选独立。推送前核对远端 head 和工作区，只做快进。

## 当前决策

- Mac 安装版沿用个人数据根。SQLite v12 在 v11 上增加受信 CLI 绑定和项目资源选择。升级先确认、校验备份再迁移，旧应用不能降级读取 v12。
- 桌面经 ProviderDriver 调用 App Server 和 ACP。Codex 只接受已审核发行配置。支持本机独立版选择，使用应用专属登录。账户变化使额度和发送许可失效。
- ACP 状态轮询只观察退出。单次重连由宿主选定目标并单独申请更新准入。Codex 发送前核对订阅账户、工作区及所有返回的消费上限。
- 工作树创建中断后，打开项目文件夹卡片中的“查看改动与工作树”。核对锁、分支、目录和登记，按系统确认框补全缺失步骤或仅清理应用记录。若现场改变，先在 Git 客户端只读核对，勿直接重试或删除。
- 本地 Markdown、Git 工作树和资源选择按项目生效。Mac PTY 仅离线测试传输，旧诊断宿主留在测试目标。保留 Windows Job Object。

## 剩余验证与阻塞

- 本轮采用离线验证。真实账号、计费和聊天由 Human 执行。先核实登录、模型和额度，再测多轮、停止、重连与账号变化。
- 第二个 Mac Agent 尚缺完整的可信安装、认证、会话和退出验证。须由两个可用 Provider 完成项目交接并在重启后核对历史。
- 真实工程执行、Human PTY、外部 MCP、Skill 投递、正式数据切换与安装须遵守相应授权。AUTH-B3 REJECTED，AUTH-B4-T1A HOLD。
- 以 PR 内原生 Windows 检查和目标 Mac 实际使用为准。未完成真实闭环前保持 BLOCKED。合并、Tag、Release 由 Human 决定。

[上一版完整交接](https://github.com/waynewayne893/Libravion/blob/a96aa91b6ac25ba6c38860958d84385b6aa65582/HANDOFF.md) · [历史资料](docs/README.md)
