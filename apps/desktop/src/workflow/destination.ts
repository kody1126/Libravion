import type { AgentCapabilityManifest } from '../agentCapability'
import type { UnifiedSession } from '../unifiedSession'
import type { PreviewAgent, PreviewSnapshot } from '../nativePreviewModel'
import type { Agent, Destination, SessionChoice, SendSelection, WorkflowBinding } from './contract'

type Scope = {
  projectId: number
  manifests: readonly AgentCapabilityManifest[]
  sessions: readonly UnifiedSession[]
  snapshot: PreviewSnapshot | null
  host: (agent: Exclude<Agent, 'codex' | 'cursor' | 'grok-build'>) => PreviewAgent
  codex: (id: number) => Destination | null
  blocked: (row: UnifiedSession) => string
}

// The workspace can include multiple products in the legacy cursor-agent
// ledger. It cannot provide an unambiguous workflow identity.
export function destinations(scope: Scope): SessionChoice[] {
  const choices: SessionChoice[] = []
  for (const row of scope.sessions) {
    if (row.projectId !== scope.projectId || row.lifecycle?.archived ||
        row.agentId === 'cursor-agent' || row.agentId === 'grok-build') continue
    const { sourceId: id, agentId: agent, title } = row
    const manifest = scope.manifests.find(item => item.agentId === agent)
    const unavailable = scope.blocked(row) ||
      (row.status === 'running' || row.status === 'needs_human' || row.lifecycle?.blocked
        ? '请先核对这段会话中未完成的操作。' : '') ||
      (manifest?.availability !== 'ready' || !manifest.capabilities.plainTextChat
        ? manifest?.blockReasonUserCopy || '请先核对该 Agent 的连接、账户和权限。' : '')
    let target: Destination | null = null
    if (!unavailable && agent === 'codex') {
      const local = Number(id)
      if (Number.isSafeInteger(local) && local > 0 && String(local) === id) target = scope.codex(local)
    } else if (!unavailable && agent !== 'codex') {
      const host = scope.host(agent)
      const snapshot = scope.snapshot
      const active = snapshot?.agents[host]
      const matches = snapshot?.sessions.filter(s => s.id === id)
      const session = matches?.length === 1 ? matches[0] : null
      if (snapshot && !snapshot.closed && !snapshot.noProviderMode && !snapshot.storeError &&
          active?.runtime && active.connected && !active.connecting && active.blocked === false &&
          active.authState !== 'needsLogin' && active.next && session?.projectId === scope.projectId &&
          session.agent === host && session.nativeSessionId && session.open && session.locked === false &&
          !session.archived && !session.configRecheckNeeded && session.model &&
          session.config?.currentModel === session.model && session.config.currentEffort === session.effort) {
        target = { runtimeId: active.runtime, catalogEpoch: null, model: session.model, effort: session.effort }
      }
    }
    choices.push(target ? { id, agent, title, available: true, reason: '', target }
      : { id, agent, title, available: false, reason: unavailable || '请在该会话中确认模型并恢复连接。' })
  }
  return choices
}

export function resolveDispatch(projectId: number, selection: SendSelection, choices: readonly SessionChoice[]) {
  const { flow, nodeId, preview } = selection
  const matches = choices.filter(row => row.agent === preview.agent && row.id === preview.sessionId)
  const selected = matches.length === 1 ? matches[0] : null
  const current = selected?.target
  const prior = preview.target
  if (!selected?.available || !prior || !current || prior.model !== current.model ||
      prior.effort !== current.effort || prior.runtimeId !== current.runtimeId ||
      prior.catalogEpoch !== current.catalogEpoch) throw new Error('请重新预览当前会话和模型。')
  const binding: WorkflowBinding = { projectId, flow, nodeId, digest: preview.digest }
  if (preview.reviewInputs) {
    if (!preview.digest || selection.reviewedInputs !== preview.digest) throw new Error('请核对独立复算的共用资料。')
    binding.reviewedInputs = selection.reviewedInputs
  } else if (selection.reviewedInputs !== undefined) throw new Error('请重新预览当前任务。')
  return { selected, target: current, binding }
}
