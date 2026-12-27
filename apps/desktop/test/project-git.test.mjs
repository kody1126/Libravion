import { test, after } from 'node:test'
import assert from 'node:assert/strict'
import { closeComponentServer, loadDesktopModule, buttonByText, textOf, React, TestRenderer, act } from './componentHarness.mjs'

globalThis.window = globalThis
const { ProjectFolderCard } = await loadDesktopModule('/src/ProjectFolderCard.tsx')
const { gitStatus, validBranch } = await loadDesktopModule('/src/projectGit.ts')
after(closeComponentServer)

const snapshot = 'b'.repeat(64)
const main = { name: 'repo', current: true, locked: false, branch: 'main', commit: 'a'.repeat(40) }
const review = { name: 'repo-review', current: false, locked: false, branch: 'review', commit: 'c'.repeat(40) }
const clean = { snapshot, trees: [main, review], changes: [], hidden: 0, truncated: false, partial: false, operation: false,
  branches: [{ name: 'main', commit: main.commit }, { name: 'topic/docs', commit: review.commit }], branchesPartial: false }
const dirty = { ...clean, changes: [{ path: 'src/中文 test.md', status: 'MM' }, { path: 'new.txt', status: '??' }] }
const folder = { projectId: 1, canonicalPath: '/synthetic/repo', boundAtMs: 11,
  git: { state: 'branch', branch: 'main', head: main.commit, canInspect: true } }
const card = projectId => React.createElement(ProjectFolderCard, { projectId })

async function fixture(handler, check) {
  const calls = []
  globalThis.__TAURI_INTERNALS__ = { async invoke(cmd, args) {
    calls.push([cmd, args])
    return handler(cmd, args)
  } }
  let view
  try {
    await act(async () => { view = TestRenderer.create(card(1)) })
    const click = async text => {
      const button = buttonByText(view.root, text)
      assert.equal(button.props.disabled === true, false, text)
      await act(async () => { button.props.onClick({ currentTarget: null }) })
    }
    const type = value => act(async () => view.root.findByType('input').props.onChange({ currentTarget: { value } }))
    await check({ view, calls, click, type, screen: () => textOf(view.root) })
  } finally {
    if (view) await act(async () => view.unmount())
    delete globalThis.__TAURI_INTERNALS__
  }
}

test('Git remains user-invoked and binds the diff to a fresh status and file index only', async () => {
  await fixture((cmd, args) => {
    if (cmd === 'read_project_folder') return folder
    assert.equal(cmd, 'project_git_request')
    return args.request.action.op === 'status' ? dirty : { snapshot, change: 0, patch: '+offline\n-local\n' }
  }, async ({ calls, click, view, screen }) => {
    assert.deepEqual(calls, [['read_project_folder', { projectId: 1 }]])
    await click('查看改动与工作树')
    assert.match(screen(), /已暂存修改 · 已修改/)
    assert.match(screen(), /未跟踪/)
    await click('src/中文 test.md')
    assert.match(screen(), /offline/)
    assert.deepEqual(calls.slice(1), [
      ['project_git_request', { projectId: 1, request: { boundAtMs: 11, action: { op: 'status' } } }],
      ['project_git_request', { projectId: 1, request: { boundAtMs: 11, action: { op: 'diff', snapshot, change: 0 } } }],
    ])
    await click('本地分支 2')
    assert.match(screen(), /topic\/docs/)
    await click('工作树 2')
    assert.doesNotMatch(screen(), /offline/)
    assert.equal(view.root.findByProps({ 'aria-label': '切换到 repo-review' }).props.disabled, true)
    assert.equal(view.root.findAllByType('input').length, 0)
    assert.match(screen(), /请先处理未提交/)
  })
})

test('switch and create require a live clean status and native confirmation; cancel preserves the existing folder', async () => {
  let selected = folder
  await fixture((cmd, args) => {
    if (cmd === 'read_project_folder') return selected
    const action = args.request.action
    if (action.op === 'status') return clean
    if (action.op === 'switch') return { changed: false }
    selected = { ...folder, canonicalPath: '/synthetic/repo-new', boundAtMs: 12,
      git: { state: 'unsupported_gitdir', canInspect: true } }
    return { changed: true }
  }, async ({ calls, click, type, view, screen }) => {
    await click('查看改动与工作树')
    await click('工作树 2')
    const oldSwitch = view.root.findByProps({ 'aria-label': '切换到 repo-review' }).props.onClick
    await act(async () => oldSwitch())
    assert.match(screen(), /已取消/)
    assert.equal(calls.at(-1)[1].request.action.worktree, 1)
    await type('../danger')
    assert.equal(buttonByText(view.root, '创建并切换').props.disabled, true)
    await type('new')
    await click('创建并切换')
    assert.deepEqual(calls.at(-2)[1], { projectId: 1, request: { boundAtMs: 11,
      action: { op: 'create', branch: 'new', snapshot } } })
    assert.deepEqual(calls.at(-1), ['read_project_folder', { projectId: 1 }])
    assert.match(screen(), /\/synthetic\/repo-new/)
    assert.match(screen(), /工作树已切换/)
    assert.match(screen(), /查看改动与工作树/)
    const count = calls.length
    await act(async () => oldSwitch())
    assert.equal(calls.length, count)
  })
})

test('an incomplete scan or in-flight read cannot authorize a worktree change', async () => {
  let result
  await fixture((cmd) => cmd === 'read_project_folder' ? folder : result,
    async ({ view, calls, click, screen }) => {
      result = { ...clean, hidden: 1 }
      await click('查看改动与工作树')
      assert.match(screen(), /已隐藏/)
      assert.doesNotMatch(screen(), /未发现已跟踪/)
      await click('工作树 2')
      for (result of [{ ...clean, operation: true }, { ...clean, partial: true }, { ...clean, truncated: true }]) {
        await click('刷新状态')
        assert.equal(view.root.findAllByType('input').length, 0)
        assert.equal(view.root.findByProps({ 'aria-label': '切换到 repo-review' }).props.disabled, true)
      }
      let resolve
      result = new Promise(done => { resolve = done })
      const refresh = buttonByText(view.root, '刷新状态').props.onClick
      const before = calls.length
      await act(async () => { refresh(); refresh() })
      assert.equal(calls.length, before + 1)
      assert.equal(buttonByText(view.root, '更换文件夹').props.disabled, true)
      await act(async () => { resolve(clean) })
      assert.equal(view.root.findAllByType('input').length, 1)
    })
})

test('stale or private Git replies are never rendered across refreshes or project changes', async () => {
  let reply
  await fixture((cmd, args) => cmd === 'read_project_folder' ? (args.projectId === 1 ? folder : null)
    : args.request.action.op === 'status' ? dirty : reply,
  async ({ view, click, screen }) => {
    await click('查看改动与工作树')
    reply = { change: 0, snapshot: 'f'.repeat(64), patch: 'never-render' }
    await click('src/中文 test.md')
    assert.doesNotMatch(screen(), /never-render/)
    assert.match(screen(), /未能确认/)
    await click('查看改动与工作树')
    let resolve
    reply = new Promise(done => { resolve = done })
    await click('src/中文 test.md')
    await act(async () => view.update(card(2)))
    await act(async () => view.update(card(1)))
    await act(async () => resolve({ change: 0, snapshot, patch: 'never-render' }))
    assert.doesNotMatch(screen(), /never-render|src\/中文 test.md/)
  })
})

test('malformed status rows and extra binding input fail closed before rendering', async () => {
  const bad = [
    { ...clean, trees: [{ ...main, current: false }] },
    { ...clean, trees: [main, { ...review, current: true }] },
    { ...clean, trees: [main, { ...review, name: '../outside' }] },
    { ...dirty, changes: [{ path: 'x/.env', status: '??' }] },
    { ...dirty, changes: [{ path: 'doc/\u202ehidden', status: ' M' }] },
    { ...dirty, changes: [{ path: 'doc', status: 'push' }] },
    { ...dirty, changes: Array(257).fill(dirty.changes[0]) },
    { ...clean, snapshot: null },
  ]
  for (const result of bad) {
    globalThis.__TAURI_INTERNALS__ = { async invoke() { return result } }
    try { await assert.rejects(gitStatus({ projectId: 1, boundAtMs: 11 })) }
    finally { delete globalThis.__TAURI_INTERNALS__ }
  }
  for (const invalid of ['HEAD', '..', 'feature/other', '-b', 'a.lock', 'a;b', 'a'.repeat(49)]) {
    assert.equal(validBranch(invalid), false, invalid)
  }
})
