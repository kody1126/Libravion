import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { Search, Star, EyeOff, Eye, RefreshCw, FileText, Plug } from 'lucide-react'
import {
  filterResources, parseLocalResources, parseResourcePreferences, sources, toggleResourceMark,
  type LocalResource, type ResourceFilter, type ResourceInventory, type ResourceMark, type ResourcePreferences,
} from './localResourcesModel'
import './localResources.css'

const preferenceKey = 'libravion.localResources.v1'
const filters: [ResourceFilter, string][] = [
  ['all', '全部'], ['skill', 'Skills'], ['mcp', 'MCP 配置'], ['favorite', '收藏'], ['hidden', '已隐藏'],
]

function readPreferences(): ResourcePreferences {
  try { return parseResourcePreferences(localStorage.getItem(preferenceKey)) } catch { return new Map() }
}

function RevealResource({ item, label }: { item: LocalResource; label: string }) {
  const mounted = useRef(false)
  const busy = useRef(false)
  const [state, setState] = useState<'idle' | 'busy' | 'failed' | 'shown'>('idle')
  useLayoutEffect(() => {
    mounted.current = true
    return () => { mounted.current = false }
  }, [])
  async function reveal() {
    if (!mounted.current || busy.current) return
    busy.current = true
    setState('busy')
    let shown = false
    try {
      shown = await invoke<unknown>('reveal_local_resource', { id: item.id, revision: item.revision }) === true
    } catch { /* never expose native paths or errors */ }
    if (mounted.current) setState(shown ? 'shown' : 'failed')
    busy.current = false
  }
  return <>
    <button type="button" className="control-chip" aria-label={'在 Finder 中显示 ' + label}
      disabled={state === 'busy'} onClick={reveal}>
      {state === 'busy' ? '正在核对…' : '在 Finder 中显示'}
    </button>
    {state === 'failed' && <p role="status">未能定位该文件。文件可能已变更，请重新扫描后再试。</p>}
    {state === 'shown' && <p role="status">已在 Finder 中选中。</p>}
  </>
}

export function LocalResources({ macHost, noProviderMode }: {
  macHost: boolean
  noProviderMode: boolean | null
}) {
  const permitted = macHost && noProviderMode === false
  const [revision, setRevision] = useState(0)
  const [result, setResult] = useState<ResourceInventory | null>()
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState<ResourceFilter>('all')
  const [preferences, setPreferences] = useState(readPreferences)
  const [temporary, setTemporary] = useState(false)
  useEffect(() => {
    setResult(undefined)
    if (!permitted) return
    let current = true
    const timer = setTimeout(() => {
      current = false
      setResult(null)
    }, 15_000)
    invoke<unknown>('local_resources_snapshot').then(value => {
      if (current) setResult(parseLocalResources(value))
    }).catch(() => { if (current) setResult(null) }).finally(() => clearTimeout(timer))
    return () => { current = false; clearTimeout(timer) }
  }, [permitted, revision])

  function mark(id: string, kind: ResourceMark) {
    if (!permitted || !result?.items.some(item => item.id === id)) return
    const next = toggleResourceMark(preferences, id, kind)
    setPreferences(next)
    try {
      // Names, file information and search terms never enter browser storage.
      localStorage.setItem(preferenceKey, JSON.stringify(Array.from(next)))
      setTemporary(false)
    } catch { setTemporary(true) }
  }
  const shown = result && permitted ? filterResources(result.items, preferences, filter, query) : []
  return (
    <section className="workbench-page alpha2-settings-section local-resources" aria-label="本地资源库">
      <div className="local-resource-header">
        <h2>本地资源库</h2>
        {permitted && <button type="button" className="control-chip" disabled={result === undefined}
          onClick={() => { setResult(undefined); setRevision(n => n + 1) }}>
          <RefreshCw size={14} aria-hidden="true" />重新扫描
        </button>}
      </div>
      {!permitted ? <p role="status">{!macHost ? '此版本仅支持在 Mac 上检查本地资源。'
        : noProviderMode === null ? '正在确认本机权限。' : '离线模式下暂停扫描本地资源。'}</p>
        : result === undefined ? <p role="status">正在检查常用资源目录…</p>
        : result === null ? <p role="status">扫描未完成，请稍后重新扫描。</p>
        : <>
          <p>查看本机 Skill 和 MCP 配置文件的基本信息。收藏和隐藏只影响此列表，不会修改原文件。</p>
          <div className="local-resource-filters" role="group" aria-label="筛选资源">
            {filters.map(([key, label]) => <button key={key} type="button" aria-pressed={filter === key}
              onClick={() => setFilter(key)}>{label}</button>)}
          </div>
          <label className="local-resource-search">
            <Search size={15} aria-hidden="true" />
            <input type="search" aria-label="搜索本地资源" placeholder="搜索名称或来源" value={query} maxLength={96}
              onChange={event => setQuery(event.currentTarget.value)} />
          </label>
          <p role="status">显示 {shown.length} 项{result.partial && ' · 部分目录或文件无法安全列出，结果不完整。'}</p>
          {temporary && <p role="status">无法保存偏好，本次更改仅在当前页面生效。</p>}
          {shown.length === 0 ? <div className="alpha2-card local-resource-empty">
            {query ? <><p>没有匹配的资源。</p>
              <button type="button" className="control-link" onClick={() => setQuery('')}>清除搜索</button></>
              : filter === 'favorite' ? <p>暂无收藏。点击资源右侧的星标可将它置顶。</p>
              : filter === 'hidden' ? <p>暂无隐藏的资源。</p>
              : <p>本次扫描没有可显示的资源。可查看下方扫描范围，添加资源后重新扫描。</p>}
          </div> : <ul className="local-resource-list">
            {shown.map(item => {
              const skill = item.kind === 'skill'
              const Icon = skill ? FileText : Plug
              const favorite = preferences.get(item.id) === 'favorite'
              const hidden = preferences.get(item.id) === 'hidden'
              const label = sources[item.source] + ' · ' + item.name
              return (
                <li key={item.id}>
                  <details>
                    <summary>
                      <Icon size={16} aria-hidden="true" />
                      <span className="local-resource-name">{item.name}
                        <small>{sources[item.source]} · {skill ? 'Skill' : 'MCP 配置'}</small>
                      </span>
                    </summary>
                    <div className="local-resource-details">
                      <p>{skill ? 'SKILL.md' : '配置文件'} · {item.bytes.toLocaleString('zh-CN')} 字节</p>
                      <p>修改时间 {item.modifiedAt ? new Date(item.modifiedAt * 1000).toLocaleString('zh-CN') : '未知'}</p>
                      <p>{skill ? '未加载到对话。' : '未连接服务，服务运行状态未知。'}</p>
                      {!hidden && <RevealResource key={item.revision} item={item} label={label} />}
                    </div>
                  </details>
                  {!hidden && <button type="button" className="local-mark" aria-pressed={favorite}
                    aria-label={`${favorite ? '取消收藏' : '收藏'} ${label}`} title={favorite ? '取消收藏' : '收藏'}
                    onClick={() => mark(item.id, 'favorite')}>
                    <Star size={16} fill={favorite ? 'currentColor' : 'none'} aria-hidden="true" />
                  </button>}
                  <button type="button" className="local-mark" title={hidden ? '恢复显示' : '隐藏'}
                    aria-label={`${hidden ? '恢复显示' : '隐藏'} ${label}`} onClick={() => mark(item.id, 'hidden')}>
                    {hidden ? <Eye size={16} aria-hidden="true" /> : <EyeOff size={16} aria-hidden="true" />}
                  </button>
                </li>
              )
            })}
          </ul>}
          <details className="local-resource-scope">
            <summary>扫描范围与权限</summary>
            <p>检查共享目录以及 Codex、Cursor、Antigravity 和 Claude 常用目录中的 SKILL.md。
              MCP 只检查 Cursor、Antigravity 和 Claude 的专用配置文件。</p>
            <p>不读取文件正文、命令或密钥。隔离对话暂不加载本地扩展。项目的 GitHub 只读连接需在对应项目内管理。</p>
          </details>
        </>}
    </section>
  )
}
