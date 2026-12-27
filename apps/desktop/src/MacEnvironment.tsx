import { useCallback, useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { AccountAgentId } from './agentAccountModel'

type Installation = {
  id: AccountAgentId
  app: boolean
  version: string | null
  cli: boolean
  embedded: boolean
}
type LocalTools = {
  agents: Installation[]
  git: boolean
  gh: boolean
  node: boolean
  nvmVersion: string | null
  npm: boolean
  python: boolean
  rust: boolean
  localSkills: number | null
  sharedSkills: number | null
  mcpConfig: boolean
  systemProxy: boolean | null
}
type Inspection = {
  offline: boolean
  personal: boolean
  package?: 'missing' | 'verified' | 'rejected'
  permitted?: boolean
  enabled?: boolean
  approved?: boolean
  tools?: LocalTools | null
}

function validReport(value: Inspection) {
  if (value?.offline === true) return true
  const tools = value?.tools
  const ids = new Set(['codex', 'antigravity', 'deepseek-harness', 'minimax-code', 'cursor'])
  return value?.offline === false && typeof value.personal === 'boolean' &&
    typeof value.permitted === 'boolean' && typeof value.enabled === 'boolean' && typeof value.approved === 'boolean' &&
    ['missing', 'verified', 'rejected'].includes(value.package ?? '') &&
    !!tools && Array.isArray(tools.agents) && tools.agents.length === ids.size &&
    tools.agents.every(item => item && ids.delete(item.id) &&
      [item.app, item.cli, item.embedded].every(b => typeof b === 'boolean') &&
      (item.version === null || (typeof item.version === 'string' && /^[\w.+-]{1,40}$/.test(item.version)))) &&
    [tools.gh, tools.git, tools.node, tools.npm, tools.python, tools.rust, tools.mcpConfig]
      .every(b => typeof b === 'boolean') &&
    (tools.systemProxy === null || typeof tools.systemProxy === 'boolean') &&
    [tools.localSkills, tools.sharedSkills].every(n => n === null || (Number.isSafeInteger(n) && n >= 0)) &&
    (tools.nvmVersion === null || (typeof tools.nvmVersion === 'string' && /^[\w.+-]{1,80}$/.test(tools.nvmVersion)))
}

export function useMacEnvironment(mac: boolean, offline: boolean) {
  const [report, setReport] = useState<Inspection | null>()
  const [revision, setRevision] = useState(0)
  const refresh = useCallback(() => {
    setReport(undefined)
    setRevision(n => n + 1)
  }, [])
  useEffect(() => {
    if (!mac || offline) return
    window.addEventListener('libravion:mac-preference', refresh)
    return () => window.removeEventListener('libravion:mac-preference', refresh)
  }, [mac, offline, refresh])
  useEffect(() => {
    setReport(undefined)
    if (!mac || offline) return
    let current = true
    const timer = setTimeout(() => {
      current = false
      setReport(null)
    }, 20_000)
    invoke<Inspection>('desktop_environment').then(value => {
      if (current) setReport(validReport(value) ? value : null)
    }).catch(() => { if (current) setReport(null) }).finally(() => clearTimeout(timer))
    return () => { current = false; clearTimeout(timer) }
  }, [mac, offline, revision])
  return { report: mac && !offline ? report : undefined, refresh }
}

export function installationLabel(report: Inspection | null | undefined, id: AccountAgentId) {
  if (!report || report.offline) return '未核对'
  if (id === 'codex' && report.package === 'verified') return '独立版 0.179.0'
  if (id === 'codex' && report.package === 'rejected') return '校验未通过'
  const item = report.tools?.agents.find(a => a.id === id)
  if (!item) return '未知'
  if (item.embedded) return '仅发现内嵌工具'
  if (item.app && item.cli) return '应用与 CLI'
  if (item.app) return item.version ? `应用 ${item.version}` : '已发现应用'
  return item.cli ? '已发现 CLI' : '常用位置未发现'
}

export type MacInspection = ReturnType<typeof useMacEnvironment>

function b1Text(report: Inspection, canEnable: boolean) {
  if (report.offline) return '离线限制已生效，本次不检查账户或本机工具。'
  if (!report.permitted) return '本次启动已限制连接，隔离聊天未启用。可以查看安装状态和本地记录。'
  if (report.package === 'rejected') return '独立包校验失败。请核对安装来源、版本和权限，连接已阻止。'
  if (report.package === 'missing') return '缺少官方 Codex 0.179.0 独立包。打开安装映像中的 Codex 文件夹，双击 Libravion-Codex-0.179.0-arm64.pkg，在系统安装器中确认后点「重新检查」。若系统拦截，请停止安装。'
  if (report.package !== 'verified') return '独立包状态未知，请重新检查。'
  if (!report.personal) return '已核验独立包。开发环境的连接权限由启动方式决定。'
  if (canEnable) return '已核验 Codex 0.179.0。确认后将在独立目录连接，之后可使用官方账号登录。不会读取其他应用的登录信息或自动发送消息。'
  if (report.enabled !== report.approved) return report.approved
    ? '隔离聊天已获确认。请退出并重开应用，再核对账号和额度。'
    : '下次启动将关闭隔离聊天。当前连接保持原状。'
  if (!report.enabled) return '独立包已核验。请在菜单栏选择「Libravion → Codex 隔离聊天偏好…」，确认后退出并重开。'
  return '已启用 Codex 隔离聊天。请读取账号与额度，需要时使用官方登录。重启后保留本地记录，原生临时线程不会自动续接。'
}

export function MacEnvironment({ report, refresh, activation }: MacInspection & {
  activation?: import('./MacConnection').MacActivation | undefined
}) {
  const tools = report?.offline ? null : report?.tools
  const supported = tools && [
    tools.git && 'Git', tools.gh && 'GitHub CLI', tools.node && (tools.nvmVersion ? `Node.js ${tools.nvmVersion}` : 'Node.js'),
    tools.npm && 'npm', tools.python && 'Python', tools.rust && 'Rust',
  ].filter(Boolean)
  return (
    <div className="alpha2-card mac-environment">
      <div className="alpha2-card-row">
        <strong>这台 Mac</strong>
        <button type="button" className="control-chip" onClick={refresh} disabled={report === undefined || activation?.pending}>
          {report === undefined ? '正在检查…' : '重新检查'}
        </button>
      </div>
      <p role="status">{report === null ? '本机状态读取失败，请重新检查。'
        : report ? b1Text(report, !!activation?.available) : '正在检查本机安装和签名。'}</p>
      {activation?.available && (
        <button type="button" className="primary" disabled={activation.disabled}
          onClick={() => void activation.enable()}>
          {activation.pending ? '正在确认连接…' : '连接 Codex'}
        </button>
      )}
      {activation?.available && activation.blocker && <p role="status">{activation.blocker}</p>}
      {activation?.notice && <p role="status">{activation.notice}</p>}
      {tools && (
        <details>
          <summary>本地工具与扩展</summary>
          <p>{supported?.length ? supported.join(' · ') : '常用位置暂未发现开发工具。'}</p>
          <p>本地 Skill {tools.localSkills ?? '未确认'} · 共享 Skill {tools.sharedSkills ?? '未确认'}。
            {tools.mcpConfig ? '检测到 MCP 配置文件，未载入。' : '常用位置未发现 MCP 配置文件。'}</p>
          <p>系统网页代理{tools.systemProxy === null ? '未确认' : tools.systemProxy ? '已配置' : '未启用'}。
            隔离聊天不会继承终端代理变量，实际连通性取决于官方客户端。</p>
          <p>仅核对安装位置。隔离聊天不加载外部 Skill 或插件。GitHub MCP 需在项目内单独绑定并启用，只读访问。</p>
        </details>
      )}
    </div>
  )
}
