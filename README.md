<p align="center">
  <br>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/brand/libravion-mark-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/brand/libravion-mark-light.svg">
    <img src="docs/assets/brand/libravion-mark-light.svg" width="88" height="88" alt="Libravion">
  </picture>
</p>

<h1 align="center">Libravion</h1>

<p align="center"><strong>面向个人的 AI 工作台 · macOS 优先 · 项目与会话保存在本机</strong></p>
<p align="center">
  <a href="docs/GOAL.md">产品目标</a> ·
  <a href="https://github.com/waynewayne893/Libravion/issues/49">当前进度</a> ·
  <a href="docs/architecture/personal-stable.md">架构与边界</a> ·
  <a href="HANDOFF.md">开发交接</a>
</p>

## Personal Stable 01 候选

在同一工作台里组织项目和独立会话，按项目保存决策、文件引用与下一步。重新打开项目时，可挑选已确认的内容，预览后再交给另一个工具。没有连接 Agent 也能浏览本地历史、整理项目和使用 Markdown 交接。

**当前为 Apple Silicon 个人验证版，真实双 Agent 接续和受控工程执行仍待验收。** 本机检测、连接、登录、额度和发送权限分别显示。Mac 优先支持经过核验的 Codex；其他 Agent 可以检查安装，不能据此判断能否聊天。Windows 保留原有宿主与安全机制，兼容性以原生 CI 为准。

## 安装与升级

1. 使用开发者交付的本机 DMG，对照 [#49](https://github.com/waynewayne893/Libravion/issues/49) 中对应提交的 SHA-256。此包使用本机临时签名，未经 Apple 公证。保持 Gatekeeper 开启，系统拦截时停止安装。
2. 若已有旧版，先正常退出，另存旧应用，完整备份 `~/Library/Application Support/com.libravion.desktop.personal`。保留原目录及其身份标识。不要移动 Preview 数据，也不要用空目录替代个人工作台。
3. 将 Libravion 拖入「应用程序」，推出磁盘后从「应用程序」启动。旧库升级须确认，取消即退出。选择「备份并升级」会先保存并校验数据库副本，再迁移到 v12。升级后请勿用旧版打开该库。
4. 在「Agent 与账户」核对 Codex。支持 Apple Silicon 官方独立版 0.179.0 和随附的系统安装。已有合适版本可直接选择 `bin/codex`。仅缺少时按映像内说明安装依赖。
5. 由账户本人决定是否连接并完成官方登录。核实订阅、模型和额度后再发送；不确定时可跳过。切换账号后重新核对，应用不会自动重发未确认的消息。

## 用项目记录交接

- 绑定本地目录后，可查看 Git 状态、分支和差异。创建或切换工作树前检查未提交内容。应用不会自动推送或合并。
- 在项目上下文中选择目标、决策、摘录或 Git 引用，检查导出预览，再写入 `.libravion/CONTEXT.md`。导入时逐项选择，外部编辑出现冲突时重新读取。上下文不自动执行或外发。
- 本地 Skill 和 MCP 声明可以按项目选择。选择资源不会安装脚本或启动服务。GitHub 只读工具还需单独的项目授权与本次调用确认。

## 本地开发

在仓库根目录使用 Node.js 24、锁定依赖、Rust 工具链和对应平台的 Tauri 构建依赖。Mac 的 Git 工作树操作需要 Apple Command Line Tools。

```sh
npm ci --ignore-scripts --no-audit --no-fund
npm run typecheck
npm run build
npm test
node --test apps/desktop/src-tauri/tests/desktop.test.mjs
cd apps/desktop/src-tauri
cargo test --locked --bin Libravion -- --test-threads=1
```

默认测试使用合成会话与临时目录。涉及真实身份、付费请求、系统安装、终端或项目写入的验收由本人单独授权。查看 [PR 检查](.github/workflows/personal-stable.yml)、[协作规则](AGENTS.md) 和[历史设计与交付记录](docs/README.md)。
