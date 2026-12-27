import { invoke } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'
import { ArrowUpRight, CircleUserRound, Cpu, Gauge, Keyboard, Package, Palette, Settings2, ShieldCheck } from 'lucide-react'
import { AppearanceControl, useAppearance, type Appearance } from './appearance'

const pages = [
  ['general', '通用', Settings2],
  ['accounts', '账户与连接', CircleUserRound],
  ['privacy', '隐私与权限', ShieldCheck],
  ['keyboard', '快捷键', Keyboard],
] as const
type Page = typeof pages[number][0]
const themes = { light: 'themeLight', dark: 'themeDark', system: 'themeSystem' } as const
type Destination = 'readTheme' | 'quota' | 'agents' | 'resources' | 'identity' | 'updates' | 'diagnostics' | 'close' | typeof themes[Appearance]

// Never mount the desktop host in this window. All runtime actions stay on
// the original workspace, with its live interlocks and exactly one session.
export function PreferencesWindow() {
  const theme = useAppearance()
  const [page, setPage] = useState<Page>('general')
  const [error, setError] = useState(false)
  async function navigate(destination: Destination) {
    setError(false)
    try { await invoke('preferences_action', { destination }) } catch { setError(true) }
  }
  useEffect(() => {
    void navigate('readTheme')
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.isComposing && event.keyCode !== 229 && !event.defaultPrevented) {
        event.preventDefault()
        void navigate('close')
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])
  function route(destination: Destination, title: string, description: string) {
    return <button type="button" className="preferences-link" onClick={() => void navigate(destination)}>
      <span><strong>{title}</strong><small>{description}</small></span><ArrowUpRight size={16} aria-hidden="true" />
    </button>
  }
  return <div className="mac-preferences">
    <nav aria-label="设置分区">{pages.map(([id, title, Icon]) =>
      <button key={id} type="button" aria-current={page === id ? 'page' : undefined} onClick={() => setPage(id)}>
        <Icon size={16} aria-hidden="true" />{title}
      </button>)}
    </nav>
    <main key={page} aria-label="设置">
      <h1>{pages.find(([id]) => id === page)?.[1]}</h1>
      {error && <p role="alert">未能与工作台同步。请确认主窗口仍然打开后重试。</p>}
      {page === 'general' && <>
        <h2><Palette size={15}/>外观</h2>
        <AppearanceControl mode={theme.mode} onChange={next => {
          theme.select(next)
          void navigate(themes[next])
        }} />
        <p>跟随系统时，工作台会随 macOS 自动切换浅色与深色。</p>
        <h2><Package size={15}/>工作台</h2>
        <section>
          {route('updates', '软件更新', '核对此版本的改动、来源和更新条件')}
          {route('resources', '本机资源', '查看本机发现的工具、技能和 MCP 配置')}
        </section>
      </>}
      {page === 'accounts' && <>
        <h2><Cpu size={15}/>选择连接</h2>
        <section>
          {route('agents', 'Agent 与账户', '管理本机安装、登录与连接')}
          {route('identity', 'Libravion 主账户', '可选的 Google 身份，离线使用无需登录')}
        </section>
        <h2><Gauge size={15}/>用量</h2>
        <section>{route('quota', '额度中心', '核对已连接的账号、额度窗口与重置时间')}</section>
      </>}
      {page === 'privacy' && <>
        <h2><ShieldCheck size={15}/>本机工作区</h2>
        <p>项目、会话与确认过的上下文保存在本机。发送前可以核对项目和选中的内容。</p>
        <p>关联文件夹不会自动授予文件读写或终端权限。只有在确认后，应用才会使用指定的 Agent 连接。</p>
        <p>退出前请先在活动面板检查运行中的任务与结果未知的请求。</p>
        <details><summary>故障排查</summary><section>{route('diagnostics', '开发者诊断', '查看本机能力与故障详情')}</section></details>
      </>}
      {page === 'keyboard' && <section className="preferences-shortcuts">
        {([['新建会话', '⌘N'], ['搜索会话', '⌘K'], ['设置', '⌘,'], ['发送', 'Enter 或 ⌘Enter'], ['换行', '⇧Enter'],
          ['关闭弹层', 'Esc'], ['关闭窗口', '⌘W'], ['退出 Libravion', '⌘Q']] as const).map(([name, keys]) =>
          <div key={name}><span>{name}</span><kbd>{keys}</kbd></div>)}
      </section>}
    </main>
  </div>
}
