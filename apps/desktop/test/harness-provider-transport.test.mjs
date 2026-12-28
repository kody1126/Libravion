import { test } from 'node:test'
import assert from 'node:assert/strict'

// The stub is dev-only. Loading it twice with different page query strings
// gives two independent instances, so the opt-in switch can be exercised.
let instances = 0

async function loadStub(search) {
  globalThis.window = globalThis.window ?? { location: { search } }
  globalThis.window.location.search = search
  instances += 1
  // A fresh module instance per call, so the page query string is read again.
  await import('../harness/stub.js?instance=' + instances)
  const internals = globalThis.window.__TAURI_INTERNALS__
  return internals.invoke.bind(internals)
}

test('the provider transport is opt-in: the default harness keeps the older commands', async () => {
  const invoke = await loadStub('')
  await assert.rejects(
    () => invoke('provider_request', { request: { provider: 'codex', action: { op: 'discover' } } }),
    /未实现的命令/,
    'the default harness does not answer the provider transport',
  )
  // The older command names still work.
  const adapter = await invoke('adapter', {})
  assert.equal(typeof adapter.executable, 'string')
})

test('the provider transport maps the shipped commands onto the stub', async () => {
  const invoke = await loadStub('?transport=provider')
  const adapter = await invoke('provider_request', { request: { provider: 'codex', action: { op: 'discover' } } })
  assert.equal(typeof adapter.executable, 'string')
  const access = await invoke('provider_request', { request: { provider: null, action: { op: 'access' } } })
  assert.equal(access.noProvider, false)
})

test('the provider transport delivers the frames the driver expects', async () => {
  const invoke = await loadStub('?transport=provider')
  const frames = []
  const events = { onmessage: frame => frames.push(frame) }
  const catalog = await invoke('provider_stream', {
    request: { provider: 'codex', action: { op: 'connect' } },
    events,
  })
  assert.ok(Array.isArray(catalog.models))
  assert.ok(frames.length > 0)
  for (const frame of frames) {
    assert.equal(frame.provider, 'codex')
    assert.equal(typeof frame.event, 'object')
    assert.ok(frame.event.kind, 'the runtime event keeps its kind')
  }
})

test('the amplification knob is inert unless the page asks for it', async () => {
  const plain = await loadStub('?transport=provider')
  const before = await plain('workspace', {})
  assert.equal(before.sessions.length, 2)

  const amplified = await loadStub('?transport=provider&perf=5')
  const after = await amplified('workspace', {})
  assert.equal(after.sessions.length, 7)
})
