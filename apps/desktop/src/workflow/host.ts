import { invoke } from '@tauri-apps/api/core'
import { conversationText } from '../conversationText.ts'
import { agents, type Agent, type Command, type Destination, type Definition, type DispatchPreview, type Flow,
  type Proposal, type Ref, type Summary } from './contract.ts'
import { kinds, layers, limits, policyFields } from './model.ts'

export type Mutation = Extract<Command, { op: 'control' | 'node' }>

const ask = <T>(projectId: number, request: Command) => invoke<T>('workflow_request', { projectId, request })
const int = (n: number) => Number.isSafeInteger(n) && n >= 0
const text = (value: unknown) => typeof value === 'string'
const texts = (value: unknown) => Array.isArray(value) && value.every(text)
const agent = (value: Agent | null) => value === null || agents.includes(value)
const runStates = ['draft', 'active', 'paused', 'stopping', 'stopped', 'done', 'failed', 'unknown']
const nodeStates = ['pending', 'running', 'waiting', 'done', 'failed', 'blocked', 'unknown', 'stopped']

function check(condition: unknown): asserts condition {
  if (!condition) throw new Error('Invalid workflow response')
}

function checkSummary(row: Summary, projectId: number) {
  check(row && row.projectId === projectId && int(row.id) && row.id > 0 && int(row.revision) &&
    row.revision > 0 && text(row.name) && runStates.includes(row.state) && int(row.updatedAt))
}

function checkDefinition(def: Definition) {
  check(def && text(def.name) && text(def.goal) && def.policy &&
    policyFields.every(([key]) => int(def.policy[key])) && Array.isArray(def.nodes) &&
    def.nodes.length && def.nodes.length <= limits.nodes)
  for (const node of def.nodes) {
    check(node && text(node.id) && /^[A-Za-z][A-Za-z0-9_-]{0,39}$/.test(node.id) &&
      Object.hasOwn(kinds, node.kind) && agent(node.agent) && texts(node.dependsOn) &&
      text(node.title) && text(node.goal) && text(node.context) && text(node.acceptance) &&
      int(node.priority) && texts(node.links))
  }
  check(layers(def.nodes))
}

// The IPC type alone cannot bind a receipt to its project, workflow and node.
// Reject incomplete or unrelated responses instead of inferring a state.
function checked(flow: Flow, projectId: number, id?: number): Flow {
  checkSummary(flow, projectId)
  check(id === undefined || flow.id === id)
  checkDefinition(flow.definition)
  check(Array.isArray(flow.nodes) && flow.nodes.length === flow.definition.nodes.length &&
    int(flow.usedAgentTurns) && (flow.expiresAt === null || int(flow.expiresAt)) &&
    texts(flow.controls) && Array.isArray(flow.events))
  const remaining = new Set(flow.definition.nodes.map(node => node.id))
  for (const node of flow.nodes) {
    check(node && remaining.delete(node.id) && nodeStates.includes(node.state) &&
      text(node.detail) && int(node.attempt) && text(node.result) && texts(node.evidence) &&
      (node.requestId === null || text(node.requestId)) && (node.sessionId === null || text(node.sessionId)) &&
      texts(node.allowed))
  }
  for (const event of flow.events) {
    check(event && int(event.seq) && int(event.time) && text(event.label) && int(event.attempt) &&
      (event.nodeId === null || text(event.nodeId)) && agent(event.agent) && texts(event.evidence) &&
      (event.result === undefined || text(event.result)) &&
      (event.requestId == null || text(event.requestId)) && (event.sessionId == null || text(event.sessionId)) &&
      (nodeStates.includes(event.state) || runStates.includes(event.state)))
  }
  return flow
}

export async function list(projectId: number) {
  const rows = await ask<Summary[]>(projectId, { op: 'list' })
  check(Array.isArray(rows))
  for (const item of rows) checkSummary(item, projectId)
  check(new Set(rows.map(item => item.id)).size === rows.length)
  return rows
}

export async function read(projectId: number, id: number) {
  return checked(await ask<Flow>(projectId, { op: 'read', id }), projectId, id)
}

export async function propose(projectId: number, goal: string) {
  const proposal = await ask<Proposal>(projectId, { op: 'propose', goal })
  checkDefinition(proposal.definition)
  check(texts(proposal.reasons))
  return proposal
}

export async function save(projectId: number, prior: Ref | null, definition: Definition) {
  const flow = checked(await ask<Flow>(projectId, { op: 'save', prior, definition }), projectId, prior?.id)
  check(flow.state === 'draft' && (!prior || flow.revision > prior.revision))
  return flow
}

export async function change(projectId: number, request: Mutation) {
  const result = await ask<Flow | null>(projectId, request)
  if (request.action === 'delete') {
    check(result === null)
    return null
  }
  check(result && result.revision >= request.flow.revision)
  return checked(result, projectId, request.flow.id)
}

export async function preview(projectId: number, flow: Ref, nodeId: string, sessionId: string, agent: Agent, target?: Destination) {
  const result = await ask<DispatchPreview>(projectId, { op: 'preview', flow, nodeId, sessionId, ...(target && { target }) })
  check(result && result.sessionId === sessionId && result.agent === agent &&
    text(result.digest) && /^[0-9a-f]{64}$/.test(result.digest) && text(result.prompt) && result.prompt.trim() &&
    conversationText(result.prompt) === result.prompt)
  return target ? { ...result, target } : result
}

// Only the host's short public messages may be shown. Transport errors may
// contain a command, a path or a raw response body.
export function problem(error: unknown, fallback: string) {
  return typeof error === 'string' && /^[\u3400-\u9fff][^\n\r<>]{0,180}$/.test(error)
    ? error : fallback
}
