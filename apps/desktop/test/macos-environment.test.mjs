import { after, afterEach, test } from 'node:test'
import assert from 'node:assert/strict'
import { act, buttonByText, closeComponentServer, loadDesktopModule, React, TestRenderer, textOf } from './componentHarness.mjs'

globalThis.window = globalThis
globalThis.isTauri = true
globalThis.document = { documentElement: { dataset: {} }, title: '' }
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} }
globalThis.addEventListener = globalThis.removeEventListener = () => {}
const calls = []
let answer
globalThis.__TAURI_INTERNALS__ = {
  async invoke(command) {
    calls.push(command)
    assert.equal(command, 'desktop_environment')
    return answer()
  },
}
const { AgentAccountCenter } = await loadDesktopModule('/src/AgentAccountCenter.tsx')
const { installationLabel } = await loadDesktopModule('/src/MacEnvironment.tsx')
const ids = ['codex', 'deepseek-harness', 'antigravity', 'minimax-code', 'cursor']
const fixture = () => ({
  offline: false, personal: true, package: 'verified', permitted: true, enabled: false, approved: false,
  tools: {
    agents: ids.map(id => ({
      id, app: id === 'antigravity', version: id === 'antigravity' ? '2.43.1' : null,
      cli: false, embedded: false,
    })),
    git: true, gh: true, node: true, nvmVersion: '24.18.0', npm: true, python: true, rust: false,
    localSkills: 3, sharedSkills: null, mcpConfig: true, systemProxy: true,
  },
})
let screen
const root = () => screen.root
const read = () => root().findByProps({ id: 'agent-account-read-codex' })
async function update(props = {}) {
  await act(async () => {
    const element = React.createElement(AgentAccountCenter, {
      noProviderMode: false, macHost: true, previewSnapshot: null,
      googleIdentity: { macHost: true, view: { status: 'not_configured' } },
      ...props,
    })
    if (screen) screen.update(element)
    else screen = TestRenderer.create(element)
  })
}
afterEach(async () => {
  if (screen) await act(async () => { screen.unmount() })
  screen = null
  calls.length = 0
})
after(closeComponentServer)

test('Finder inventory is metadata only, no inherited login or Windows commands', async () => {
  answer = fixture
  await update()
  const copy = textOf(root())
  for (const label of ['独立版 0.179.0', '应用 2.43.1', 'GitHub CLI', 'Node.js 24.18.0',
    '系统网页代理已配置', 'Skill 3', 'MCP 配置文件，未载入', 'Google 登录尚未配置', 'Codex 隔离聊天偏好', '尚未准入'])
    assert.ok(copy.includes(label), label)
  assert.doesNotMatch(copy, /PowerShell|已授权|可运行|已连接到/)
  assert.equal(read().props.disabled, true)
  assert.equal(root().findAll(n => String(n.props.id).startsWith('agent-account-install-')).length, 0)
  assert.deepEqual(calls, ['desktop_environment'])
})

test('failed or malformed discovery can retry and never enables a connection by itself', async () => {
  answer = () => { throw new Error('private native detail') }
  await update()
  assert.match(textOf(root()), /本机状态读取失败/)
  const retry = () => act(async () => { buttonByText(root(), '重新检查').props.onClick() })
  const bad = fixture()
  bad.tools.agents[2] = bad.tools.agents[1]
  answer = () => bad
  await retry()
  assert.match(textOf(root()), /本机状态读取失败/)
  assert.doesNotMatch(textOf(root()), /private native detail|独立版 0.179.0/)
  answer = () => ({ ...fixture(), package: 'rejected' })
  await retry()
  assert.match(textOf(root()), /独立包校验失败/)
  answer = () => ({ ...fixture(), approved: true })
  await retry()
  assert.match(textOf(root()), /请退出并重开/)
  assert.equal(read().props.disabled, true)
  assert.deepEqual(calls, Array(4).fill('desktop_environment'))
})

test('offline and unknown permissions suppress discovery and discard stale callbacks', async () => {
  let resolve
  answer = () => new Promise(done => { resolve = done })
  await update({ noProviderMode: null })
  await update({ noProviderMode: true })
  assert.deepEqual(calls, [])
  await update()
  await update({ noProviderMode: true })
  await act(async () => { resolve(fixture()) })
  assert.doesNotMatch(textOf(root()), /独立版 0.179.0|Node.js|重新检查/)
  assert.equal(read().props.disabled, true)
  assert.deepEqual(calls, ['desktop_environment'])
})

test('only an admitted Codex adapter can read an account, other agents remain gated', async () => {
  answer = () => ({ ...fixture(), enabled: true, approved: true })
  await update({
    macB1Chat: true, codexDiscovered: true,
    codexRuntime: { connected: true, hasModels: true, blocked: false, epoch: 1 },
    googleIdentity: { macHost: true, view: { status: 'ready' } },
  })
  assert.match(textOf(root()), /使用 Google 登录/)
  assert.match(textOf(root()), /原生临时线程不会自动续接/)
  assert.equal(read().props.disabled, false)
  assert.equal(root().findByProps({ id: 'agent-account-probe-cursor-agent' }).props.disabled, true)
  assert.deepEqual(calls, ['desktop_environment'])
  assert.equal(installationLabel({ ...fixture(), package: 'missing' }, 'codex'), '常用位置未发现')
})
