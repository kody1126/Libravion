import { useLayoutEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { parseResourcePreview, type LocalResource, type ResourcePreview } from './localResourcesModel'
import { ProjectChoice, type useProjectChoices } from './LocalResourcesProject'

const transport = { command: '本地命令', endpoint: '服务地址', unknown: '连接方式未知' }

function previewFailure(code: unknown) {
  switch (code) {
    case 'private': return '没有可安全显示的公开名称和说明。可在 Finder 中核对原文件。'
    case 'changed': return '此文件已变更或已移除，请重新扫描。'
    case 'limit': return '此配置超过 256 KB，无法预览。'
    case 'unsupported': return '未识别可安全读取的 mcpServers 配置，请核对文件格式。'
    default: return '无法安全预览。请核对文件权限或重新扫描。'
  }
}

export function LocalResourcePreview({ item, label, preview, onPreview, choices }: {
  item: LocalResource
  label: string
  preview: ResourcePreview | undefined
  onPreview: (next: ResourcePreview | null) => void
  choices: ReturnType<typeof useProjectChoices>
}) {
  const active = useRef(false)
  const pending = useRef(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  useLayoutEffect(() => {
    active.current = true
    return () => { active.current = false }
  }, [])

  const { id, revision } = item
  async function inspect() {
    if (!active.current || pending.current) return
    if (preview) return onPreview(null)
    pending.current = true
    setBusy(true)
    setError('')
    try {
      const value = await invoke<unknown>('local_resource_request', { request: { op: 'preview', id, revision } })
      if (!active.current) return
      const parsed = parseResourcePreview(value, item)
      if (parsed) onPreview(parsed)
      else setError(previewFailure(null))
    } catch (cause) {
      if (active.current) setError(previewFailure(cause))
    } finally {
      pending.current = false
      if (active.current) setBusy(false)
    }
  }

  const action = preview ? '清除预览' : item.kind === 'skill' ? '预览公开说明' : '查看服务器与工具'
  return <>
    <button tabIndex={0} type="button" className="control-chip" disabled={busy} onClick={inspect}
      aria-label={action + ' ' + label} aria-expanded={!!preview}>{busy ? '正在核对…' : action}</button>
    {error && <p role="status">{error}</p>}
    {preview?.kind === 'skill' && <div className="local-public-preview">
      <strong>{preview.name}</strong>
      <p>{preview.description}</p>
      <ProjectChoice choices={choices} item={{ id, revision, serverId: null }} label={label} />
    </div>}
    {preview?.kind === 'mcp' && <div className="local-mcp-preview">
      {preview.partial && <p role="status">部分服务器或工具名无法安全列出，结果不完整。</p>}
      {preview.servers.length === 0 ? <p>没有可显示的服务器。</p>
        : <p>仅列出配置声明，实际可用工具未知。未启动或连接这些服务。</p>}
      {preview.servers.map(server => {
        const disabled = server.disabled === true
        const state = disabled ? '配置已停用' : server.disabled === false ? '配置已启用' : '配置未注明开关'
        return <div className="local-public-preview" key={server.id}>
          <strong>{server.name}</strong>
          <p>{transport[server.transport]} · {state} · 运行状态未知</p>
          <p>{server.tools.length ? '声明工具　' + server.tools.join('、') : '未列出工具名称'}</p>
          {server.excludedTools.length > 0 && <p>排除工具　{server.excludedTools.join('、')}</p>}
          {!disabled && server.transport !== 'unknown' &&
            <ProjectChoice choices={choices} item={{ id, revision, serverId: server.id }}
              label={label + ' · ' + server.name} />}
        </div>
      })}
    </div>}
  </>
}
