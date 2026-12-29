import { transportFixture } from './providerFixture.mjs'
import { after, afterEach, test } from 'node:test'
import assert from 'node:assert/strict'
import { act, buttonByText, closeComponentServer, loadDesktopModule, React, TestRenderer, textOf } from './componentHarness.mjs'

globalThis.window = globalThis
globalThis.document = { documentElement: { dataset: {} }, title: '' }
const events = new EventTarget()
for (const key of ['addEventListener', 'removeEventListener', 'dispatchEvent']) globalThis[key] = events[key].bind(events)

const calls = []
const callbacks = new Map()
let nextCb = 1
globalThis.__TAURI_INTERNALS__ = {
  transformCallback(fn) {
    const id = nextCb++
    callbacks.set(id, fn)
    return id
  },
  unregisterCallback(id) {
    callbacks.delete(id)
  },
  async invoke(cmd, args) {
    if (cmd === 'enable_mac_agent_runtime' || cmd === 'disable_mac_agent_runtime') {
      calls.push([cmd, args?.agent, args?.personalProfile])
      return { agents: {} }
    }
    const [mappedCmd, mappedArgs] = transportFixture(cmd, args)
    calls.push([mappedCmd, mappedArgs?.request?.op, mappedArgs?.request?.agent])
    return { ok: true }
  },
}

const { AgentAccountCenter } = await loadDesktopModule('/src/AgentAccountCenter.tsx')
let screen
afterEach(async () => {
  if (screen) await act(async () => screen.unmount())
  screen = null
  calls.length = 0
})
after(closeComponentServer)

const makePreview = (agyExtra = {}) => ({
  schema: 1,
  mode: 'persistent-preview',
  productionAdmission: false,
  autoDispatch: false,
  strongIsolation: false,
  stopConfirmed: false,
  storeError: null,
  agents: {
    antigravity: {
      label: 'Antigravity',
      connected: false,
      blocked: true,
      safeToStart: false,
      connecting: false,
      authState: 'unknown',
      install: { available: false, detail: 'closed' },
      quota: { status: 'notRead', buckets: [] },
      ...agyExtra,
    },
  },
  sessions: [],
})

const baseProps = (previewSnapshot, onAfterAuthProbe) => ({
  macHost: true,
  macB1Chat: false,
  previewSnapshot,
  codexDiscovered: false,
  noProviderMode: false,
  onAfterAuthProbe,
  macEnvironment: {
    refresh() {},
    report: { personal: true, offline: false, enabled: true, approved: true, permitted: true, package: 'missing', antigravity: 'bound' },
  },
  manifests: [],
})

test('MacAgentCard exposes enable -> connect -> disconnect/disable and refreshes preview snapshot', async () => {
  let refreshes = 0
  const onAfterAuthProbe = async () => { refreshes += 1 }

  await act(async () => {
    screen = TestRenderer.create(React.createElement(AgentAccountCenter, baseProps(makePreview(), onAfterAuthProbe)))
  })
  const enableBtn = screen.root.findByProps({ id: 'agent-account-enableRuntime-antigravity' })
  await act(async () => { enableBtn.props.onClick() })
  assert.deepEqual(calls, [['enable_mac_agent_runtime', 'antigravity', true]])
  assert.equal(refreshes, 1)

  calls.length = 0
  await act(async () => {
    screen.update(React.createElement(
      AgentAccountCenter,
      baseProps(makePreview({ safeToStart: true, blocked: false, install: { available: true } }), onAfterAuthProbe),
    ))
  })
  assert.match(textOf(screen.root), /已授权 · 可连接/)
  const connectBtn = screen.root.findByProps({ id: 'agent-account-connectPreview-antigravity' })
  await act(async () => { connectBtn.props.onClick() })
  assert.ok(calls.some(([, op, agent]) => op === 'connect' && agent === 'antigravity'))
  assert.equal(calls.filter(([, op]) => op === 'quota').length, 0, 'host prefetches once, UI must not launch a second CLI')
  assert.equal(refreshes, 2)

  calls.length = 0
  await act(async () => {
    screen.update(React.createElement(
      AgentAccountCenter,
      baseProps(makePreview({ safeToStart: true, blocked: false, connected: true, install: { available: true } }), onAfterAuthProbe),
    ))
  })
  assert.match(textOf(screen.root), /已连接/)
  const disconnectBtn = buttonByText(screen.root, '断开连接')
  await act(async () => { disconnectBtn.props.onClick() })
  assert.ok(calls.some(([, op, agent]) => op === 'disconnect' && agent === 'antigravity'))
  assert.equal(refreshes, 3)

  calls.length = 0
  const disableBtn = screen.root.findByProps({ id: 'agent-account-disableRuntime-antigravity' })
  await act(async () => { disableBtn.props.onClick() })
  assert.ok(calls.some(([, op, agent]) => op === 'disconnect' && agent === 'antigravity'))
  assert.ok(calls.some(([cmd, agent]) => cmd === 'disable_mac_agent_runtime' && agent === 'antigravity'))
  assert.equal(refreshes, 4)
})

test('MacAgentCard exposes MiniMax isolated login copy command without touching ~/.minimax', async () => {
  await act(async () => {
    screen = TestRenderer.create(React.createElement(AgentAccountCenter, baseProps(makePreview(), async () => {})))
  })
  const btn = screen.root.findByProps({ id: 'agent-account-copyMinimaxLogin-minimax-code' })
  assert.ok(btn, 'MiniMax isolated login copy button should exist')
  await act(async () => { btn.props.onClick() })
  assert.match(textOf(screen.root), /mcode --profile libravion-iso login/)
})

test('opted-in macOS Antigravity reports live quota and exposes workflow destination while Grok and historical host keys remain excluded', async () => {
  const { buildAgyManifest, buildGrokManifest, agyIsolationGate } =
    await loadDesktopModule('/src/agentCapability.ts')
  const { destinations } = await loadDesktopModule('/src/workflow/destination.ts')

  const snap = makePreview({
    safeToStart: true,
    blocked: false,
    connected: true,
    runtime: 'rt-agy-1',
    next: 'rt-agy-1-1',
    authState: 'verified',
    install: {
      available: true,
      isolation: {
        mode: 'mac-personal-opt-in',
        safe: true,
        proven: true,
        verifiedCliVersion: '1.6.4',
        quotaAllowed: true,
        stateFileContention: false,
        blockedReason: null,
      },
    },
    quota: {
      status: 'ok',
      runtimeId: 'rt-agy-1',
      sampledAt: 1798480000,
      buckets: [
        { group: 'Gemini Models', bucketId: 'g-week', bucketName: 'Weekly Limit Remaining', remainingPercent: 75, usedPercent: 25, disabled: false },
      ],
    },
  })
  snap.sessions = [{
    id: 'agy-s1',
    agent: 'antigravity',
    projectId: 1,
    title: 'AGY Review',
    nativeSessionId: 'native-agy-1',
    cwd: '/tmp/p',
    createdAt: 1,
    model: 'gemini-4-neon',
    effort: null,
    config: {
      modelConfigId: 'model',
      effortConfigId: null,
      models: [{ group: 'gemini', groupName: 'Gemini', value: 'gemini-4-neon', name: 'Gemini 4 Neon' }],
      efforts: [],
      currentModel: 'gemini-4-neon',
      currentEffort: null,
    },
    open: true,
    present: true,
    locked: false,
    archived: false,
    configRecheckNeeded: false,
    history: [],
  }]

  const gate = agyIsolationGate(snap)
  const agyManifest = buildAgyManifest({
    state: snap.agents.antigravity,
    catalog: snap.sessions[0].config,
    isolation: gate.isolation,
    authStatus: 'signedIn',
  })
  assert.equal(agyManifest.availability, 'ready')
  assert.equal(agyManifest.capabilities.plainTextChat, true)
  assert.equal(agyManifest.capabilities.quotaReporting, 'known')
  const stale = buildAgyManifest({ state: { ...snap.agents.antigravity, runtime: 'rt-agy-2' },
    catalog: null, isolation: gate.isolation, authStatus: 'signedIn' })
  assert.notEqual(stale.capabilities.quotaReporting, 'known')

  const grokManifest = buildGrokManifest({
    state: {
      ...snap.agents.antigravity,
      label: 'Cursor',
      install: { available: true, verifiedProduct: 'cursor-agent' },
      authState: 'needsLogin',
    },
    catalog: null,
    authStatus: null,
  })
  assert.equal(grokManifest.agentId, 'grok-build')
  assert.equal(grokManifest.capabilities.plainTextChat, false)

  const list = destinations({
    projectId: 1,
    manifests: [agyManifest, grokManifest],
    sessions: [
      { projectId: 1, sourceId: 'agy-s1', agentId: 'antigravity', title: 'AGY Review', status: 'idle', lifecycle: { archived: false, blocked: false } },
      { projectId: 1, sourceId: 'cur-s1', agentId: 'cursor-agent', title: 'Cursor Legacy', status: 'idle', lifecycle: { archived: false, blocked: false } },
      { projectId: 1, sourceId: 'grok-s1', agentId: 'grok-build', title: 'Grok', status: 'idle', lifecycle: { archived: false, blocked: false } },
    ],
    snapshot: snap,
    host: () => 'antigravity',
    codex: () => null,
    blocked: () => '',
  })
  assert.equal(list.length, 1)
  assert.equal(list[0].agent, 'antigravity')
  assert.equal(list[0].available, true)
  assert.equal(list[0].target.model, 'gemini-4-neon')
})
