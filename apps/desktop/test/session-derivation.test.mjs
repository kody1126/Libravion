import { test, after } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { act, closeComponentServer, loadDesktopModule, React, TestRenderer } from './componentHarness.mjs'

const { deriveSessions, useDerivedSessions } = await loadDesktopModule('/src/sessionDerivation.ts')
const { createActivityState } = await loadDesktopModule('/src/runtime.ts')
after(closeComponentServer)

const desktopSource = readFileSync(
  fileURLToPath(new URL('../src/Desktop.tsx', import.meta.url)), 'utf8',
)

const sessions = [
  { id: 1, name: '会话一' },
  { id: 2, name: '会话二', archived: true, lifecycleRevision: 1, lifecycleBlocked: false },
]
const turns = [{ id: 1, requestId: 'r1', state: 'completed' }]
const activityState = createActivityState()

// One evidence set. The shell passes a fresh input object on every clock
// tick, but the evidence inside it is the same object.
const evidence = {
  codexSessions: sessions,
  codexTurns: turns,
  selectedSessionId: 1,
  activityState,
  codexBusy: false,
  submittingSessionId: null,
  projectId: 1,
  previewSnapshot: null,
  previewStream: null,
  previewTimings: [],
  activityOrigin: null,
  codexIssues: {},
}
const input = (overrides = {}) => ({ ...evidence, ...overrides })

async function observe(initial) {
  let value
  function Probe({ state }) {
    value = useDerivedSessions(state)
    return null
  }
  let renderer
  await act(async () => {
    renderer = TestRenderer.create(React.createElement(Probe, { state: initial }))
  })
  return {
    current: () => value,
    update: async next => act(async () => { renderer.update(React.createElement(Probe, { state: next })) }),
    unmount: async () => act(async () => { renderer.unmount() }),
  }
}

test('the session lists keep their identity while the evidence is unchanged', async () => {
  const probe = await observe(input())
  const first = probe.current()

  // A fresh input object carrying the same evidence is exactly what the
  // shell passes on every clock tick. The lists must not be rebuilt.
  await probe.update(input())
  const second = probe.current()
  assert.equal(second.unifiedSessions, first.unifiedSessions)
  assert.equal(second.archivedSessions, first.archivedSessions)
  assert.equal(second.sessionGroups, first.sessionGroups)
  assert.equal(second.allSessions, first.allSessions)

  // New evidence rebuilds them.
  await probe.update(input({ codexTurns: [{ id: 1, requestId: 'r1', state: 'unknown' }] }))
  const third = probe.current()
  assert.notEqual(third.unifiedSessions, second.unifiedSessions)
  await probe.unmount()
})

test('the derived lists separate visible from archived sessions', () => {
  const derived = deriveSessions(input(), 1766000000000)
  assert.deepEqual(derived.unifiedSessions.map(item => item.key), ['codex:1'])
  assert.deepEqual(derived.archivedSessions.map(item => item.key), ['codex:2'])
  assert.deepEqual(derived.allSessions.map(item => item.key), ['codex:1', 'codex:2'])
  assert.equal(derived.codexSessions.length, 2)
  assert.equal(derived.sessionGroups.length >= 1, true)
})

test('a recorded send problem still suppresses the stale controls', () => {
  const derived = deriveSessions(input({
    codexIssues: { 1: { kind: 'send', request: 'another-request' } },
  }), 1766000000000)
  const session = derived.unifiedSessions[0]
  assert.equal(session.status, 'needs_human')
  assert.deepEqual(session.activity, { stage: 'unknown', requestId: null, startedAt: null, finishedAt: null })
})

test('the shell derives its session lists through the memoized hook', () => {
  assert.match(desktopSource, /useDerivedSessions\(/)
  assert.doesNotMatch(desktopSource, /groupUnifiedSessions\(/)
  assert.doesNotMatch(desktopSource, /codexSessionsToUnified\(/)
  assert.doesNotMatch(desktopSource, /previewSessionsToUnified\(/)
})
