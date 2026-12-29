import { useLayoutEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { parseMcpInventory, type McpInventory, type ProjectResource, type McpServer } from './localResourcesModel'

function problem(reason: unknown) {
  switch (reason) {
    case 'cancelled': return '已取消，未启动服务。'
    case 'changed': return '程序、配置或选择已变更，请重新扫描并核对。'
    case 'project': return '请回到当前项目，重新确认服务选择。'
    case 'restricted': return '当前运行模式不允许启动服务。'
    case 'unsafe': case 'unsupported': return '仅支持从可信目录直接运行的独立本地 MCP 程序。脚本、启动器、自定义环境和远程地址不可在此运行。'
    case 'timeout': return '服务未在时限内应答，已结束本次核对。'
    case 'limit': return '返回内容过大，已停止读取。'
    case 'busy': return '有其他操作正在进行，请稍后再试。'
    case 'unsettled': return '无法确认本次进程已退出，请先检查本机运行状态。'
    default: return '未能确认工具列表，请检查配置和协议支持。'
  }
}

export function LocalMcpCheck({ projectId, item, server, busy }: {
  projectId: number; item: ProjectResource; server: McpServer; busy: boolean
}) {
  const [pending, setPending] = useState(false)
  const [result, setResult] = useState<McpInventory | string | null>(null)
  const [blocked, setBlocked] = useState(false)
  const active = useRef(false)
  const locked = useRef(false)
  const allowed = useRef(false)
  useLayoutEffect(() => {
    active.current = true
    allowed.current = !busy && !blocked
    return () => { active.current = false; allowed.current = false }
  }, [busy, blocked])

  async function inspect() {
    if (!active.current || !allowed.current || locked.current) return
    locked.current = true
    setPending(true)
    setResult(null)
    try {
      const reply = await invoke<unknown>('inspect_local_mcp', { request: { projectId, item } })
      if (active.current) setResult(parseMcpInventory(reply, projectId, item, server) ?? problem(null))
    } catch (reason) {
      if (active.current) {
        if (reason === 'unsettled') setBlocked(true)
        setResult(problem(reason))
      }
    } finally {
      locked.current = false
      if (active.current) setPending(false)
    }
  }

  return <div className="local-tool-check">
    <button tabIndex={0} type="button" className="control-chip" aria-label={'核对工具列表 ' + server.name}
      disabled={busy || pending || blocked} onClick={inspect}>
      {pending ? '等待确认或服务响应…' : '核对工具列表'}
    </button>
    <p>确认后临时启动一次，不调用工具，不授权给 Agent。</p>
    {result && <div role="status">{typeof result === 'string' ? result : <>
      <strong>已结束 · MCP {result.protocol}</strong>
      <p>{result.tools.length ? '本次发现　' + result.tools.join('、') : '本次没有可显示的工具。'}</p>
      {result.partial && <p>仅显示首批符合配置和安全限制的工具。</p>}
    </>}</div>}
  </div>
}
