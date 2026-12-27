import { test, after } from 'node:test'
import assert from 'node:assert/strict'
import { closeComponentServer, loadDesktopModule } from './componentHarness.mjs'

globalThis.window = globalThis
const calls = []
globalThis.__TAURI_INTERNALS__ = {
  transformCallback: () => 1,
  unregisterCallback() {},
  async invoke(command, args) {
    calls.push({ command, ...args })
    return null
  },
}
const { provider } = await loadDesktopModule('/src/providers/driver.ts')
after(closeComponentServer)

test('the desktop has one provider request boundary and one owner-checked stream', async () => {
  const received = []
  const input = { session: 8, runtimeId: 'r', catalogEpoch: 42, requestId: 'i', prompt: 'local fixture', model: 'fixture' }
  await provider.codex.connect(event => received.push(event))
  await provider.codex.send(input)
  await provider.acp({ op: 'cancel', agent: 'dsh', id: 's', request: 'req' }, event => received.push(event))
  await provider.codex.account()
  assert.deepEqual(calls.map(({ command, request }) => [command, request]), [
    ['provider_stream', { provider: 'codex', action: { op: 'connect' } }],
    ['provider_request', { provider: 'codex', action: { op: 'send', turn: { kind: 'appServer', input } } }],
    ['provider_stream', { provider: 'deepseek-harness', action: { op: 'cancel', binding: { kind: 'acp', id: 's', request: 'req' } } }],
    ['provider_request', { provider: 'codex', action: { op: 'readAccount', request: { op: 'read' } } }],
  ])
  const event = { runtimeId: 'r', seq: 7, kind: 'turn.unknown' }
  for (const owner of [null, 'dsh', 'deepseek-harness', 'cursor-agent', 'grok-build']) {
    calls[0].events.onmessage({ provider: owner, event })
  }
  calls[2].events.onmessage({ provider: 'codex', event })
  assert.equal(received.length, 0)
  calls[0].events.onmessage({ provider: 'codex', event })
  assert.deepEqual(received, [event])
  await assert.rejects(provider.acp({ op:'connect', agent:'grok' }, () => {}), /未识别/)
  assert.equal(calls.length, 4)
})
