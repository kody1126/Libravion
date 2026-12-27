export const sources = {
  shared: '共享目录',
  codex: 'Codex',
  cursor: 'Cursor',
  antigravity: 'Antigravity',
  claude: 'Claude',
} as const

export type LocalResource = {
  id: string
  revision: string
  kind: 'skill' | 'mcp'
  source: keyof typeof sources
  name: string
  bytes: number
  modifiedAt: number | null
}
export type ResourceInventory = { items: LocalResource[]; partial: boolean }
export type ResourceFilter = 'all' | 'skill' | 'mcp' | 'favorite' | 'hidden'
export type ResourceMark = 'favorite' | 'hidden'
export type ResourcePreferences = ReadonlyMap<string, ResourceMark>
const validId = (value: unknown): value is string => typeof value === 'string' && /^[0-9a-f]{64}$/.test(value)
const isObject = (value: unknown): value is Record<string, unknown> => !!value && typeof value === 'object' && !Array.isArray(value)

function safeName(value: string) {
  return /^[a-z0-9\u4e00-\u9fff][a-z0-9_.\u4e00-\u9fff-]{0,47}$/i.test(value) &&
    !value.includes('..') && value.split(/[._-]/).every(part => part.length <= 24) &&
    !/sk-|ghp_|github_pat_|xox|eyj|akia|bearer|token|secret|password|credential|api[-_]key/i.test(value)
}

// Reconstruct the narrow, fixed schema instead of passing raw IPC through.
export function parseLocalResources(value: unknown): ResourceInventory | null {
  if (!isObject(value) || typeof value.partial !== 'boolean' || !Array.isArray(value.items) ||
      value.items.length > 512 || Object.keys(value).length !== 2) return null
  const ids = new Set<string>()
  const items: LocalResource[] = []
  for (const raw of value.items) {
    if (!isObject(raw) || Object.keys(raw).length !== 7) return null
    const { id, revision, name, kind, source, bytes, modifiedAt } = raw
    if (!validId(id) || !validId(revision) || ids.has(id) || typeof name !== 'string' || !safeName(name) ||
        (kind !== 'mcp' && kind !== 'skill') || typeof source !== 'string' || !Object.hasOwn(sources, source) ||
        typeof bytes !== 'number' || !Number.isSafeInteger(bytes) || bytes < 0 ||
        !(modifiedAt === null || (typeof modifiedAt === 'number' && Number.isSafeInteger(modifiedAt) &&
          modifiedAt > 0 && modifiedAt <= 253402300799))) return null
    if (kind === 'mcp' && !((source === 'antigravity' && name === 'mcp_config.json') ||
      ((source === 'cursor' || source === 'claude') && name === 'mcp.json'))) return null
    ids.add(id)
    items.push({ id, revision, kind, name, source: source as keyof typeof sources, bytes, modifiedAt })
  }
  return { items, partial: value.partial }
}

export function parseResourcePreferences(raw: string | null): ResourcePreferences {
  const result = new Map<string, ResourceMark>()
  if (!raw || raw.length > 100_000) return result
  try {
    const value: unknown = JSON.parse(raw)
    if (Array.isArray(value)) {
      for (const pair of value.slice(-1024)) {
        if (Array.isArray(pair) && pair.length === 2 && validId(pair[0]) &&
          (pair[1] === 'favorite' || pair[1] === 'hidden')) result.set(pair[0], pair[1])
      }
    }
  } catch { /* Unsupported preferences never grant access or hide all items. */ }
  return result
}

export function toggleResourceMark(previous: ResourcePreferences, id: string, mark: ResourceMark) {
  const next = new Map(previous)
  next.delete(id)
  if (previous.get(id) !== mark && validId(id)) next.set(id, mark)
  return new Map(Array.from(next).slice(-1024))
}

export function filterResources(items: LocalResource[], preferences: ResourcePreferences,
  filter: ResourceFilter, query: string) {
  const needle = query.trim().normalize('NFKC').toLowerCase()
  return items.filter(item => {
    const mark = preferences.get(item.id)
    if ((mark === 'hidden') !== (filter === 'hidden')) return false
    if (filter === 'favorite' && mark !== 'favorite') return false
    if ((filter === 'skill' || filter === 'mcp') && filter !== item.kind) return false
    return !needle || [item.name, item.kind, sources[item.source]].some(text => text.toLowerCase().includes(needle))
  }).sort((a, b) => Number(preferences.get(b.id) === 'favorite') - Number(preferences.get(a.id) === 'favorite') ||
    a.name.localeCompare(b.name, 'zh-CN') || a.source.localeCompare(b.source))
}
