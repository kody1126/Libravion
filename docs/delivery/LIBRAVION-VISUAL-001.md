# LIBRAVION-VISUAL-001 · Meridian Atelier 视觉重构交付说明

| 项目 | 值 |
| --- | --- |
| Task ID | `waynewayne893/Libravion#49` · LIBRAVION-VISUAL-001 |
| 执行 | MiniMax Code（M4） |
| 分支 | `minimax/meridian-visual-upgrade` |
| 输入基线 | `integration/personal-mvp-s01-s02` @ `6a50612f171b020e81a60978e466cbeed1aec08d`（Build 288 集成提交） |
| 设计方向 | Meridian Atelier（星纬工坊）A 方案 |
| 状态 | `execution=succeeded` · `review=pending`（Asuka）· `acceptance=pending`（Human） |

## 1. 设计资产来源与缺失项（不猜测图稿）

AGY 交付的 Meridian Atelier 原始包在本次执行中**不可获得**，缺失项如实登记：

| 应有原件 | 检索范围 | 结果 |
| --- | --- | --- |
| `Libravion-Visual-Design-Upgrade.md` | 主仓全部 136 个远端分支、本地全量 git 历史（`--diff-filter=A`） | 未找到 |
| `libravion-tokens-v1.css` | 同上 + PR #52 全树 | 未找到 |
| 交互原型 | PR #52（含 `fd1020d8`）、Kody fork `kody1126:collab/macos-personal-delivery-001` | 未找到 |
| `brand/`、`boards/` | PR #52 全树、Kody fork、Issue #49 全部评论、本地工作区 | 未找到 |

因此：

- 本次**不复制、不臆造**任何 AGY 图稿或 token 数值。
- 实际落地的是简报中已明确写出的 A 方案特征（暖中性炭墨 / 羊皮白、钴蓝主操作、黄铜治理强调、系统字体栈、留白与层级、边框与动效、深浅双主题），并全部落在既有 `--lr-*` token 体系内。
- 唯一可用的品牌资产是仓库内既有的 `docs/assets/brand/libravion-mark-{dark,light}.svg`（标题为 “Cobalt Anchor”），本次原样复用；**未找到**名为 “Fulcrum Interlock” 的 AGY 资产，macOS 圆角图标由该既有标记在方 squircle 上重新排版生成，未虚构商标图形。

## 2. 落地内容

### 2.1 Token 层（`design-tokens.css` / `component-tokens.css`）

- 炭墨暗色面：中性偏暖的 10 级 ramp，亮度关系保持不变，`--lr-color-graphite-*` 名称与引用关系全部保留（仅取值调整），因此 `alpha2.css`、`styles.css` 等既有别名继续成立。
- 羊皮白亮色面：`#FBF8F2` canvas / `#FFFCF6` panel / `#F1EDE3` inset，暖纸边框 `#E7E0D2` / `#D8CFBC`。
- 钴蓝主操作：`#3B5BDB`（暗）/ `#2541B2`（亮），hover、active、soft、soft-border 四级不变。
- **黄铜治理强调色（新增）**：`--lr-color-brass{,-hover,-active,-soft,-soft-border}`，用于审批、权限与策略状态（收件箱风险徽标、治理令牌），**不用于主操作，也不用于失败态**。
- 字体：改为 macOS 系统栈（`-apple-system` / `SF Pro` / `PingFang SC` / `Microsoft YaHei UI`），不下载任何 web font；字号 13 → 13.5px、行高 1.5 → 1.55 等按新层级微调。
- 动效：新增 `--lr-ease-emphasis`，交互面统一 `--lr-duration-fast` 过渡。

### 2.2 界面层（`alpha2.css` / `styles.css`）

- 层级：标题使用 display 字族，活动会话行加钴蓝左侧标尺，设置分区导航同步。
- 焦点：Composer 聚焦时加钴蓝柔光环；所有按钮/选择器补齐 `:focus-visible` 轮廓。
- 首页：主标题改为「你的下一个创造，从这里开始」，英文副标 `Your next creation starts here.` 以小号、大字距、弱化色呈现。
- 快捷开始卡片 hover 改为钴蓝描边，不再整块变色。
- **底栏重叠修复**：`AgentBottomDock` 的 Agent 名称原本绘制在 38px 固定宽度 chip 外，六个名称互相压字；现改为视觉隐藏（tooltip 与无障碍名称保留）。

### 2.3 品牌与图标

- 新增 `apps/desktop/src-tauri/icons/icon-macos.png`（1024）与 `icon-macos@512.png`，为既有品牌标记的 macOS squircle 版本（超椭圆 n=5）。
- `tauri.macos.conf.json` 的 bundle 图标切到新资产；`icon.png` / `icon.ico` **未改动**，Windows 打包与更新路径不受影响。

## 3. 视觉验收（尺寸 / 主题 / 源码）

渲染方式：仓库既有 `apps/desktop/harness/index.html`（真实 `Desktop` 外壳 + 离线 stub IPC），headless Chromium over CDP，**不是** macOS 原生 WKWebView。

| 截图 | 窗口 | 主题 | 源码 |
| --- | --- | --- | --- |
| `evidence/meridian-visual/before-1440x900-dark.png` | 1440×900 | 深色 | `6a50612` |
| `evidence/meridian-visual/after-1440x900-dark.png` | 1440×900 | 深色 | 本分支 |
| `evidence/meridian-visual/before-1440x900-light.png` | 1440×900 | 浅色 | `6a50612` |
| `evidence/meridian-visual/after-1440x900-light.png` | 1440×900 | 浅色 | 本分支 |
| `evidence/meridian-visual/{before,after}-900x700-{dark,light}.png` | 900×700 | 深/浅 | 同上 |

复现命令（新增 dev-only 工具）：

```sh
cd apps/desktop
LIBRAVION_CHECK_BROWSER="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  node harness/visual-matrix.mjs --out <dir> --sizes 1440x900,1280x800,900x700
```

量测结果（`visual-matrix.json`）：

| 指标 | 基线 `6a50612` | 本分支 |
| --- | --- | --- |
| 横向溢出 | 无 | 无 |
| 底栏 Agent 名称互相压字 | **6 / 6 张** | **0 / 6 张** |
| 可见工程术语（ACP / PID / SQLite / fixture …） | 0 | 0 |
| 控制台错误 | 0 | 0 |

## 4. 测试证据

| 检查 | 结果 |
| --- | --- |
| `npm run typecheck`（tsc --noEmit） | 通过 |
| `npm test`（前端回归） | **472 / 472 通过**，0 失败 |
| `node --test apps/desktop/test/design-tokens.test.mjs` | **12 / 12 通过**（含深浅主题 WCAG AA、中性底色、品牌色相、focus ring 3:1、状态 chip 4.5:1、暗色 muted 4.5:1 边界） |
| `harness/ws03b-visual-audit.mjs` | `WS03B_AUDIT_PASS`，5 张截图，0 console error，`leakedTerms=[]`，无溢出 |
| `harness/visual-matrix.mjs`（新增） | `VISUAL_MATRIX shots=6 problems=0 consoleErrors=0` |
| `harness/narrow-window-check.mjs` | 基线与本分支**同样**在该 harness 上失败（harness 与当前 UI 漂移，见 §6），但本分支失败项由 6 项降为 3 项：基线额外失败的 `page.noHorizontalScroll`、`page.noVerticalScroll` 在本分支已通过 |

本分支更新了两条与产品文案同步的断言（`alpha2-unified-workspace.test.mjs` 首页标题、`stable-s01-ws03b-design-shell.test.mjs` 设计名），断言强度未降低：前者由 `/开始新的对话/` 改为 `/你的下一个创造，从这里开始/`，后者由 `/Deep Space Flight Deck/` 改为 `/Meridian Atelier/`。

## 5. 与 Kody 分支的所有权边界

- 本分支自 `6a50612` 独立创建，**未修改** `kody1126:collab/macos-personal-delivery-001`，未触碰 PR #52 的任何提交。
- 与 PR #52（head `540dc55c`）的重叠面：`apps/desktop/src/{alpha2,design-tokens,component-tokens,styles,quota}.css`、`HomeComposer.tsx`、`Alpha2App.tsx`、`SettingsView.tsx`、`tauri.macos.conf.json`、两条前端测试。Kody 在同一批文件上有新增改动（`localResources.css`、`projectGit.css`、`providers/*`、`PreferencesWindow.tsx` 等）。
- 集成建议：按文件逐块合并，**token 层（`design-tokens.css` / `component-tokens.css`）先合**，其余按语义后合；冲突集中在 CSS 层，语义层（Kody 的 providers/、PreferencesWindow）本分支未改动。

## 6. 已知限制与待验项

1. **原生 WKWebView 验收待验**：本轮截图来自 headless Chromium + 离线 stub IPC 的 dev harness，不等价于 macOS 原生窗口。原生窗口下的真实布局、输入法、窗口缩放与拖拽区需在目标机复核。
2. **AGY 原件缺失**：§1 所列 5 类原件仍需 Human 提供，才能把 A 方案的数值从“简报推导”升级为“设计包权威”。
3. **Provider 图标**：仓库内没有任何可授权的厂商标识资产，底栏与徽标继续使用本地中性字形（`SquareTerminal` / `Waves` / `Rocket` …）与文字代号（CX / DS / AG），不伪造商标。
4. **暗色底色保持无彩**：`design-tokens.test.mjs` 断言暗色 base surface 与 border 的通道差 ≤ 4，故暗色维持炭墨无彩，“暖”由羊皮白亮色面、黄铜与字族承担。若 Human 要求暗色也带明显暖偏，需要同步修改该契约测试。
5. **`narrow-window-check.mjs` 在基线即失败**：属既有 harness 与 UI 漂移，不在本轮范围，未删除或跳过任何测试。
6. 未改动账户凭据、原生权限、计费行为、更新签名、Runtime 与 Provider 适配；未合并 `main`、未发布、未启动真实 Provider 请求；B2 / PTY 关闭，`AUTH-B3 REJECTED`、`AUTH-B4-T1A HOLD` 维持。
7. ~~**浏览器 harness 的 IPC 桩落后于 provider 驱动**~~ **已在本轮修复**（见第 10.11 节）：`harness/stub.js` 增加可选的 provider 传输（`?transport=provider`），浏览器 harness 现在能真正连上并跑起 1 Hz 时钟。默认行为不变，已交付的视觉矩阵取证基线仍然可复现。

## 7. 追加轮次与当前状态

同一分支上的后续交付（PR #54），每一轮都以固定 SHA 回传：

| 轮次 | 提交 | 内容 |
| --- | --- | --- |
| Build 308 适配 | `5375d4a` | 基线换到已合并的 `a96aa91`，令牌重调，设计体系成文 |
| 窄窗口漂移 + 原生构建 | `ad55a0f` | harness 与真实界面同构，窄窗口矩阵全绿 |
| 阅读面（Markdown） | `4eeb4f9` | 零依赖 Markdown 阅读器，回答成为可读版面 |
| 工作流规范与隔离原型 | `2afaffa` | 规范 + 原型，原型不进出厂包、不建立伪造执行路径 |
| 交互与无障碍 + 渲染性能 | 本次 | 焦点陷阱、流式播报、快捷键标注、控件收纳、渲染热点 |

当前验证状态（截至第 10 节）：`npm run typecheck` 通过 · `npm run build` 通过 · `npm test` **544 / 544** · 窄窗口矩阵 **0 / 87 失败** · `visual-matrix` shots=6 problems=0 consoleErrors=0 · 令牌契约 **12 / 12** · 一次整树重渲染 2.308 ms → 1.235 ms（60 会话）。

### 7.1 焦点管理

- 收件箱浮层此前是 `role="dialog" aria-modal="true"` 的普通元素。浏览器不会把焦点留在这种元素里：Tab 会走到浮层背后的页面，而浮层仍然宣称自己是模态。新增 `src/overlayFocus.ts`，浮层自己处理 Tab / Shift+Tab，在控件两端循环；浮层没有可达控件时，焦点留在浮层自身。规则只写在一处，浮层只负责调用。
- 关闭浮层后焦点归还给打开它的控件——这一条原本就有，本轮保留并补上断言。

### 7.2 播报

- 流式回复此前没有任何 live region：屏幕阅读器既不知道「正在回复」，也不知道「已收到回复」。新增 `aria-live="polite"` 状态区，**只播报回合变化**（正在回复… / 已收到回复），不朗读答案正文——否则每个流式分片都会被读一遍。
- 会话打开中的占位文案补上 `role="status"`。

### 7.3 快捷键

- 新建会话、搜索两处入口补 `aria-keyshortcuts`（`Meta+N Control+N` / `Meta+K Control+K`），搜索入口另加 `title`。
- 收件箱浮层补 `tabIndex={-1}`，浮层自身可以承接焦点。

### 7.4 控件收纳

- 输入区的「对话模式」提示与顶栏的「对话模式 · 本地」是同一句话、同一份说明，在会话视图里同时出现。现在输入区只留顶栏那一份；对应的 `.alpha2-scope-note` 样式一并删除，不留死规则。
- 会话的恢复类操作（连接 / 断开 / 恢复原会话 / 只读核对结果）归入一个带名字的 `role="group"`，与发送控件区分开。

### 7.5 渲染性能（长对话 / 大量事件）

- `Markdown` 此前在每次渲染时重新解析整段答案，答案没变也会重绘。现在解析结果按内容记忆化，组件本身 `memo`。
- 会话列表改为逐条 `memo` 的消息组件：流式输出只重绘发生变化的那条消息，不再重建整条会话。
- 外壳里可派生的列表（可用 Agent、会话筛选、运行中与最近会话）改为 `useMemo`，会话状态判断改为 `useCallback`。
- 底栏设置入口此前每次渲染都是新函数，底栏因此在**每次渲染**拆装 9 个 window 监听器；现在入口身份稳定。
- 工程面板的文件变更按路径做 key（此前按数组下标），额度桶按自身标识做 key。

### 7.6 测试

- 新增 `test/overlay-focus.test.mjs`（5 条）：焦点在两端循环、焦点在浮层外时被拉回、空浮层自持焦点、Tab 之外的按键不受影响。
- 新增 4 条交互断言：收件箱浮层键盘不外逃、加载占位是 live region、流式回合播报且不朗读正文、恢复操作是带名字的分组。
- 窄窗口 harness 新增 `focus.inboxKeepsFocus`：在真实浏览器里把焦点放到浮层最后一个控件，Tab 必须由浮层接管（`defaultPrevented`）且焦点仍在浮层内。
- 既有的一条测试改为向**所有** keydown 监听器派发（与浏览器一致）：它此前只捕获最后注册的那个监听器，等于依赖了「每次渲染都重装监听器」这个实现细节。断言强度未降低。
- 再加一条断言：底栏的设置入口在重渲染后仍是同一个函数——否则底栏会在每次渲染拆装它的 9 个 window 监听器。

### 7.6b 圆角令牌化

装载中的样式表里此前还有 **54 处**圆角字面量（含 2 处 `999px` 拼写错误，正确值是 `9999px`）。现在 `alpha2.css` / `engineering.css` / `workbench.css` / `quota.css` / `desktop.css` / `styles.css` 中的圆角**全部走 `--lr-radius-*` 令牌**，装载的样式表里不再剩任何 `border-radius: Npx` 字面量。落在刻度外的值（5px / 7px / 10px）就近吸附到最接近的一档（4px / 8px / 12px）。

### 7.7 本轮未做

- **CSS 合并**剩余两项：重复选择器（同一规则在多个文件里各写一遍，后写的覆盖先写的）与字号令牌化（216 处 `font-size` 字面量）。字号会改变版面观感，需要逐条比对视觉并配合原生窗口取证，**本轮没有做**；本轮做的是圆角（见 7.6b）与 `engineering.css` 的命名色 `white` → `var(--lr-text-on-brand)`。装载的样式表里现在没有命名色、没有 hex/rgba 颜色、也没有 px 圆角字面量。
- **1 Hz 时钟驱动的整树重渲染**、`workbenchActivity` 每秒重建映射、`Desktop.tsx` 的派生数组记忆化：这些落在运行时会话层，与 Kody 的模块边界相邻，本轮只在前端层处理，未改 Runtime、Provider 与计费路径。
## 8. 原生 WebKit 取证（本轮新增，解除长期阻塞）

此前原生观感一直标「待验」，原因是本机终端没有「屏幕录制」权限，`screencapture` 产出全黑；而 computer-use 工具在本会话不可用。本轮换了一条**不需要屏幕录制**的路：让 **WebKit 自己**渲染产品前端并给自己拍照。

### 8.1 工具

- `apps/desktop/harness/webkit-snapshot.swift`：用 `WKWebView` 加载页面，等待 harness 自己宣布就绪，量测页面数字，再用 `WKWebView.takeSnapshot` 出 PNG。截图由渲染引擎自己产生，**不经过屏幕录制**。
- `apps/desktop/harness/webkit-matrix.mjs`：起 Vite 服务，按尺寸 × 视图 × 主题 × 边界态跑完整矩阵，产出 `webkit-matrix.json` 与截图；任一状态出现横向溢出、元素越界或 harness 报错即失败退出。

两处必要的工程说明：

- 窗口必须**在屏幕上**：用户看不见的窗口拿不到 `requestAnimationFrame`，而 harness 的启动流程要等两帧。工具在文档起始注入一个**帧信号垫片**（`requestAnimationFrame` → 16ms 定时器），只改变帧的时序，不改变被量测与被拍摄的版面。
- 窗口保持全透明并置于屏幕内，用户看不到任何东西。

### 8.2 矩阵结果（真实 WebKit，Retina 2x）

`WEBKIT_MATRIX states=21 failed=0`

覆盖 **1440×900**（大窗口）、**1040×700**（应用默认窗口）、**900×700**（窄窗口）、**820×560**（应用最小窗口）四个尺寸 × 首页/会话 × 深浅主题，另加四个边界态（状态待确认 / 进程退出 / 运行时断开 / 会话加载中）与一个空会话态。

每个状态都读到：

| 指标 | 结果 |
| --- | --- |
| `devicePixelRatio` | **2**（Liquid Retina，真实高 DPI 渲染） |
| 横向溢出（`scrollWidth > clientWidth`） | **0 / 21** |
| 越界元素（排除可横向滚动容器） | **0 / 21** |
| 页面字体族 | `-apple-system … PingFang SC …` → 中文由系统苹方渲染 |
| 经典滚动条占位 | 0（该状态下无纵向滚动条） |
| harness 启动状态 | `harnessReady=1`，0 报错 |

最小窗口 820×560 下，输入区控件**换行而不挤压**：Agent、模型、思考强度分成两行，发送按钮右对齐；侧栏长标题按省略号截断。

### 8.3 拖拽区与窗口参数（源码事实）

- 原生窗口在 `mac_chat.rs` 创建：标题 `Libravion · Codex`、`inner_size 1040×700`、`min_inner_size 820×560`、`devtools(false)`、原生「窗口」菜单（最小化 / 全屏）。
- 窗口使用**系统标准标题栏**（未设 `title_bar_style`），因此拖拽区由系统标题栏承担；WebKit 矩阵测得 `data-tauri-drag-region` 元素数为 **0**，与该设计一致，网页无需自行交接拖拽区。

### 8.4 仍未覆盖（不隐瞒）

- **打包后的原生窗口外壳**（标题栏、交通灯、窗口阴影、与系统深浅主题的联动、真实拖拽与缩放手感）仍需目标机人工看一眼：给**窗口**拍照需要「屏幕录制」权限，本会话拿不到。本轮证据覆盖的是**同一 WebKit 引擎下的网页内容渲染**（版面、字体、高 DPI、溢出），不是窗口照片。
- **中文输入法的候选框行为**（真实按键输入时的 composition 过程）仍需人工验证；代码层面的 IME 门禁有单元测试覆盖。

## 9. 重复选择器收敛（本轮新增）

### 9.1 问题

同一选择器在多处重复声明：后写的覆盖先写的，先写的那份是**死代码**；互补的声明被拆进两三条规则，则让同一个组件散落在文件里，改一处要记得改另一处。

### 9.2 方法

- 解析全部出厂样式表（清单从 `src/` 目录派生，新增样式表无法绕过），列出「**同一文件 + 同一 at-rule 上下文 + 同一选择器**」的全部重复，并逐条判定胜出规则。
- 合并原则：**只保留胜出值**。互补声明并入同一条规则；被覆盖的属性从较早的规则里删掉；被拆散的组件写回它自己的规则。
- 选择器列表按**顶层逗号**拆分（`:is(...)` 括号内不拆），引号统一，避免 `:root[data-theme="light"]` 与 `:root[data-theme='light']` 被当成两条。
- 两个脚本交叉核对，结论一致（检测逻辑同源，交叉的是统计口径：一个按选择器组计，一个按属性对计）。

### 9.3 结果

| 指标 | 改前 | 改后 |
| --- | --- | --- |
| 同文件重复选择器组 | 104 | 60（全部属性互补） |
| **属性级冲突（同一属性两个值）** | **33** | **0** |

分布（改前）：`styles.css` 29 组、`alpha2.css` 22 组、`localResources.css` 15 组、`projectContext.css` 12 组，其余 9 张表共 26 组。

顺带把 `color-scheme` 从 4 处收敛到令牌层 1 处（`design-tokens.css` 的 `:root` 与 `:root[data-theme='light']`）——主题色系归令牌层所有，与「所有颜色走 `--lr-*`」一致。

### 9.4 验证：计算样式逐项比对

截图比不了悬停与聚焦态，因此加了一个**计算样式探针**：

- `apps/desktop/harness/style-probe.html` + `style-probe.tsx`：静态夹具，带着出厂样式表**按出厂顺序**加载，承载真实类名（会话行、快捷卡片、输入区、本地资源、工程面板、执行可见性、软件更新卡片、旧外壳控件……）。
- `apps/desktop/harness/css-cascade-probe.mjs`：Chromium headless over CDP，读每个探针元素的**全部**计算样式；悬停用**真实指针移动**触发，聚焦用输入框**真实获得焦点**触发（探针自报 `matches(':hover')` / `matches(':focus-within')` 为真才算数）。

结果：**636 个节点 × 深浅 2 主题 × 基础/悬停/聚焦 3 态，差异 0**。`docs/delivery/evidence/meridian-visual/css-cascade-probe-summary.json` 存了每个节点改前改后的 sha256，可独立复核。

其余复验：

| 检查 | 结果 |
| --- | --- |
| 视觉回归（6 张：深浅 × 3 尺寸） | 改前改后**逐字节一致** |
| 窄窗口矩阵 | 0 / 87 失败 |
| 原生 WebKit 矩阵 | 21 / 21，dpr=2，横向溢出 0 |
| 全量测试 | **538 / 538**（新增 3 条契约） |
| `typecheck` / `build` | 通过 |

### 9.5 新增契约（防回归）

`apps/desktop/test/css-cascade-contract.test.mjs`，3 条：

1. 每张出厂样式表都必须被某个模块或样式表引入；五张全局表在 `main.tsx` 与 `harness/main.tsx` 中的**顺序一致**（否则浏览器验收量的是旧版面）。
2. 同一文件、同一 at-rule 上下文下，一个选择器**不得用不同的值声明同一个属性两次**。这条就是本轮 33 处冲突的守门人；同一选择器出现在多条规则里是允许的，只要各条规则拥有不同属性——那正是「基础配方 + 局部微调」的写法。
3. 主题色系 `color-scheme` 只归令牌层所有。

### 9.6 保留的分层（不是重复）

跨文件仍有 **5 组**同名选择器：

- 4 组是**窄屏收容层与工作台层**的同名选择器：`.alpha2 .alpha2-drawer`、`.alpha2 .alpha2-drawer-head`、`.alpha2 .alpha2-side-scroll`、`.alpha2 .alpha2-topbar-right`。`alpha2-narrow-window.css` 文件头已写明它靠**特异性**而不是源码顺序取胜，两层各管各的属性。
- 1 组是 `:root` 的**三层令牌分层**：`design-tokens.css`（原始令牌）、`component-tokens.css`（组件令牌）、`styles.css`（旧别名层）。

5 组的属性**全部互不重叠**，因此保留，不做跨文件搬运。

> 更正：本节初稿写的是「3 组」，且当时用了一个**朴素逗号拆分**的跨文件检测脚本——它会在 `:is(...)` 内部拆开，于是把 `.primary`、`.alpha2-drawer-empty`、`.alpha2-drawer-foot`、`.alpha2-activity-risk` 误报成跨文件同名选择器。改用括号感知拆分后，真实情况是上表的 5 组，且不存在属性重叠。

### 9.7 探针可复现

入库的只有带 sha256 的摘要（`css-cascade-probe-summary.json`）。完整探针 JSON 体积超过 20 MB，不入库，但可以随时复现：

```sh
cd apps/desktop
LIBRAVION_CHECK_BROWSER='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'   node harness/css-cascade-probe.mjs --out <dir> --sizes 1440x900
```

### 9.8 与 Kody 分支

- 远端仍是 `809783f`，`git merge-tree --write-tree` **零冲突**。
- 重叠文件只有 1 个：`apps/desktop/src/projectGit.css`。我改的是 `.project-git .pg-new` 那条重复声明；Kody 改的是新增的 `.pg-recovery` 规则块，行段不交叠。
- ⚠ 合并后 Kody 的 `.project-git .pg-recovery code { font-size: 12px }` 会触发字号刻度契约，请改为 `var(--lr-type-12)`。
## 10. 渲染性能：把会话列表移出时钟路径（本轮新增）

### 10.1 问题

`Desktop.tsx` 保留一个 1 Hz 时钟（`Desktop.tsx:897-902`）：连接中或忙碌时，每秒 `setNowMs(Date.now())` 一次。它有三个消费者——活动面板的已用时（秒级）、账户就绪度与额度窗口（15 分钟 / 分钟级），以及 `useWorkbenchActivity` 的 `observedAt`。最后一个决定**审批是否过期**，属于治理语义。

于是整个外壳每秒重渲染一次，而跨厂商会话列表每次都会被重新算一遍：`codexSessionsToUnified` + `previewSessionsToUnified` + 两次 filter + 分组，复杂度 O(会话数)。工作区越大，每个 tick 越贵。

> 这一项在上一轮被明确列为「本轮未做」（见第 7.7 节），理由是它落在运行时会话层。本轮只动前端层：没有改 Runtime、Provider 与计费路径，也没有改审批语义。

### 10.2 方法

- 探针：`apps/desktop/harness/render-cost-probe.mjs`。它用**仓库自带的 React 渲染器**渲染**真实的 `<Desktop/>`**，IPC 层沿用 `test/providerFixture.mjs` 的连接夹具；测量期间**屏蔽应用自己的 1 秒定时器**，于是「一次重渲染」就是时钟每秒做的事本身。
- 一次重渲染 = 用不变的证据强制更新外壳根节点，取多次更新的**中位数**。
- 改前 / 改后用同一探针、同一夹具、同一会话规模跑；改前的 Desktop 用 `git stash` 临时回退到 `fea000a` 的状态再测。
- 引擎口径：**Node + react-test-renderer**。它不是浏览器，也不是原生 WKWebView——它只证明 React 侧的渲染成本，原生窗口级取证仍待人工（第 6 节）。
- 另有一套**浏览器引擎口径**的探针（`harness/perf-probe.mjs`）：真实外壳 + 真实浏览器引擎，取引擎自己的 scripting / style recalc / layout 指标。它依赖本轮修好的 provider 传输（见第 10.11 节）。

```sh
cd apps/desktop
node harness/render-cost-probe.mjs --out <dir> --sessions 60 --turns 6 --renders 24
```

### 10.3 结果

| 会话数 | 轮次 | 改前一次重渲染 | 改后一次重渲染 | 降幅 |
| --- | --- | --- | --- | --- |
| 60 | 360 | 2.308 ms | 1.235 ms | −46.5% |
| 240 | 1440 | 6.332 ms | 2.190 ms | −65.4% |

同一件事在**浏览器引擎**里的口径（Chromium headless，`harness/perf-probe.mjs`，取引擎自己的 scripting 指标，每组 3 轮取中位数）：

| 负载 | 改前时钟成本 | 改后时钟成本 | 读法 |
| --- | --- | --- | --- |
| 默认 harness（2 会话 / 301 DOM 节点） | 1.833 ms/s | 1.833 ms/s | **落在引擎噪声底以下**，中位数相同，这个负载分辨不出差异 |
| 60 会话（1021 DOM 节点） | 3.834 ms/s | 2.167 ms/s | 每侧 5 轮：改前 3.33–4.00、改后 1.83–2.67，**取值区间不重叠**，**−43.5%** |

两侧是分两次会话测的，机器自身的慢漂移理论上也能贡献一点差值；但这个量级的漂移不会造成区间不重叠，所以差异是真的。默认负载那一行是**如实报告测不出**，不是当作赢面。

时钟确实在跑，不是空转：`?clock=off` 的那一跑会拦掉应用自己的 1 秒定时器并计数，每一轮都拦到 **2** 个。

证据：`docs/delivery/evidence/meridian-visual/render-cost-probe.json`（React 口径）与 `render-cost-engine-probe.json`（引擎口径）。

派生本身的**单次成本没有变**（60 会话 0.039 ms、240 会话 0.136 ms）；变的是**时钟不再调用它**——改前每个 tick 都要付这笔，改后不用了。

### 10.4 改了什么

1. **派生列表记忆化**（新增 `src/sessionDerivation.ts`）：跨厂商会话列表的推导从 `Desktop.tsx` 主体搬进一个纯函数 + `useDerivedSessions`，记忆键是它真正读到的证据（工作区快照、运行时状态、预览快照、分组当天日期）。一个 tick 不再重做 O(会话数) 的推导。
2. **会话行 memo 化**（`src/ProjectSessionTree.tsx`）：会话行抽成 `SessionLeaf = memo(...)`，只依赖它自己那条记录。侧边栏因此不必在每个 tick 上重建整张列表。
3. **稳定身份**（`src/Alpha2App.tsx` / `src/Alpha2Sidebar.tsx` / `src/Desktop.tsx`）：会话选择入口改为 `useCallback`；`Desktop` 侧用「ref 指向当前实现 + 恒定身份」的写法，入口身份稳定而不持有过期闭包；项目标签数组按工作区快照记忆化；分组展开只算一次。

### 10.5 新增契约（防回归）

`apps/desktop/test/session-derivation.test.mjs`（4 条）与 `apps/desktop/test/session-row-memo.test.mjs`（2 条），全部是**引用同一性**与**源码契约**，没有任何 wall-clock 断言：

1. 证据不变时，会话列表保持同一个引用；证据变化时必须重建。
2. 可见 / 已归档拆分正确。
3. 已记录的发送问题仍然压制旧控件。
4. 外壳必须经由记忆化 hook 推导会话列表（源码契约：`Desktop.tsx` 不得再直接调用 `groupUnifiedSessions` / `codexSessionsToUnified` / `previewSessionsToUnified`）。
5. 列表被重建时，会话行保持它已渲染的输出；记录变化时必须重绘；行仍然选中自己的那条记录。
6. 会话行确实是 memo 组件（源码契约）。

> 第 5 条做过反向验证：把 memo 的比较器改成「永远不等」后，该条在 6 ms 内干净失败。断言用 `assert.ok` 而不是 `assert.equal`——对 React props 生成 diff 又慢又难读，实测会把一次失败拖成 86 秒。

### 10.6 保留的部分与理由

- **1 Hz 时钟本身保持不变。** `observedAt` 决定审批是否过期：过期审批必须及时失去可操作性，这是治理语义，不属于渲染性能范畴，本轮不改。
- `useWorkbenchActivity` 每秒重建映射、返回新的 `canStop` / `stillOwnsStop` 闭包身份：属于同一治理面，未改。
- 剩余成本是 React 对顶栏、活动抽屉与诊断区的协调。要彻底消除，需要把活动观测搬进带 context 的子组件，让 tick 不再触及整棵外壳——那是治理相邻的重构，本轮**不擅自做**，作为建议提交给 Kody / Asuka（第 10.7 节）。

### 10.7 与 Kody 分支

- 远端已到 `1f0def6`（此前 `809783f`）。`git merge-tree --write-tree FETCH_HEAD HEAD` **零冲突**。
- 重叠文件 2 个：`apps/desktop/src/Desktop.tsx`（Kody 新增 `workflowDestinations` / `dispatchWorkflow`，读取 `unifiedSessions`；本轮把它改为记忆化派生，取值语义不变，合并无冲突）与 `apps/desktop/src/projectGit.css`（上一轮已记录）。
- Kody 的工作流派发读到的 `unifiedSessions` 现在是记忆化数组，元素内容与顺序不变。

### 10.8 合并结果上跑通测试（独立工作树）

此前只做了 `merge-tree` 的**冲突**检查，从未在合并结果上跑过测试。本轮补上：在两个**独立工作树**里各跑一次（工作树在本仓库之外，`node_modules` 用符号链接指回本仓库，不检出也不改写任何一侧分支）。

| 侧 | 测试 | 通过 | 失败 | typecheck | build |
| --- | --- | --- | --- | --- | --- |
| 本分支单独 | 550 | 550 | 0 | 通过 | 通过 |
| Kody 单独（`1f0def6`） | 541 | 541 | 0 | 通过 | — |
| **合并结果** | **588** | **588** | **0** | 通过 | 通过 |

588 = 本分支的 550 + Kody 在他分支上新增的 38 条。两侧的测试在合并结果上全部通过，没有跳过、删除或削弱任何一条。

合并提交：`fd8935cb5a7a4ecaad8331eabe984dea2a7c4837`（merge tree `8896ee7feb2266714a34d23c704abba850c6e4c1`，冲突 0）。证据：`docs/delivery/evidence/meridian-visual/merge-compatibility.json`。

> 这组数字随本分支推进重取过一次：上一版是基于 `cb516d1`（546 条）测的，本节已是 `f1b4cd1` 的重测结果。

### 10.9 原生 WebKit 矩阵复验

本轮改了 React 的渲染路径，因此**原生 WebKit 矩阵重新跑了一遍**：**21 / 21**，dpr=2，横向溢出 0。证据：`docs/delivery/evidence/meridian-visual/render-cost-webkit-matrix.json`。

> 它验的是同一个 WebKit 引擎下的网页内容层；原生窗口外壳（标题栏、交通灯、阴影、与系统主题联动）仍待人工验收，原因见第 6 节第 1 条。

### 10.10 像素不变

本轮改了 React 的渲染路径，因此重新跑了视觉矩阵与窄窗口矩阵：视觉矩阵 6 张全部无横向溢出、无底栏遮挡、无术语泄漏；窄窗口矩阵 **0 / 87** 失败。

更关键的是**像素**：6 张截图的 sha256 与第 9 节已验证的基线**逐张一致**；把本轮改动的三个组件文件回退到 `fea000a` 的状态再跑一次，**同样 6 张逐字节一致**（`docs/delivery/evidence/meridian-visual/render-cost-visual-matrix.json` 记录了两组比对）。这轮只改了「什么时候重算」，没有改「渲染成什么样」。

> 仓库里另有 `before-*.png` / `after-*.png` 一组，那是更早一轮（版面与底栏改造）的取证，不是第 9 节的 cascade 对比；第 9 节的对比证据是 `cascade-visual-matrix.json`。

### 10.11 浏览器 harness 的 provider 传输（此前缺口，已修）

`harness/stub.js` 只实现了旧版 IPC 命令（`connect` / `send_text` 等），而 `providers/driver.ts` 现在走 `provider_request` / `provider_stream`。结果是浏览器 harness 里的外壳**永远停在未连接态**：1 Hz 时钟根本不启动，任何浏览器口径的性能测量都测不到东西。

修法：把 provider 传输映射到桩已有的旧命令上，做成**可选开关** `?transport=provider`。

- 默认行为**完全不变**，已交付的视觉矩阵取证基线仍然可复现（本轮复跑 6 张截图，sha256 与基线逐张一致）。
- 打开后外壳真的连上、1 Hz 时钟真的启动（`?clock=off` 那一跑每轮拦到 2 个 1 秒定时器），浏览器口径的 A/B 才成立。
- 顺带加了 `?perf=N`：给外壳一条长会话列表，把负载放大到引擎噪声之上。它放大的是 **Codex 一侧**的工作区会话与轮次；预览宿主一侧没有放大。

桩里仍然**没有**实现 agent 授权与账户读取命令（会抛错），这与 Node 连接测试夹具的行为一致；外壳因此显示「未核对授权」，不影响性能测量。
