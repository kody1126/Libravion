// Dev-only: the same layout matrix as narrow-window-check.mjs, rendered by a
// real WKWebView instead of Chromium.
//
// The shipping macOS app renders in WebKit. There the classic scrollbar takes
// layout width, the font fallback differs and the boot order differs, so a
// Chromium pass cannot stand in for the native engine. This matrix measures
// the same pages in the engine the app actually uses.
//
//   node harness/webkit-matrix.mjs --out ../../reports/webkit --sizes 1440x900,1280x800,900x700
//
// Needs the Xcode command line tools for swiftc. No screen recording
// permission is needed: WebKit takes the picture of itself.

import { createRequire } from 'node:module'
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
require('../scripts/viteWindowsGuard.cjs')
const { createServer } = await import('vite')

const desktopRoot = fileURLToPath(new URL('../', import.meta.url))
const repoRoot = path.resolve(desktopRoot, '..', '..')
const swiftSource = path.join(desktopRoot, 'harness', 'webkit-snapshot.swift')

function argument(name, fallback) {
  const index = process.argv.indexOf('--' + name)
  return index === -1 ? fallback : process.argv[index + 1]
}
const label = argument('label', 'run')
const outDir = path.resolve(argument('out', path.join(repoRoot, 'reports', 'webkit', label)))
const sizes = (argument('sizes', '1440x900,1280x800,900x700')).split(',').map(item => {
  const [width, height] = item.split('x').map(Number)
  return { width, height }
})
const only = argument('only', null)

function buildTool() {
  const binary = path.join(tmpdir(), 'libravion-webkit-snapshot')
  const source = readFileSync(swiftSource, 'utf8')
  const stamp = path.join(tmpdir(), 'libravion-webkit-snapshot.stamp')
  if (existsSync(binary) && existsSync(stamp) && readFileSync(stamp, 'utf8') === source) return binary
  const build = spawnSync('swiftc', ['-O', swiftSource, '-o', binary], { encoding: 'utf8' })
  if (build.status !== 0) {
    console.error(build.stderr || 'swiftc failed')
    process.exit(2)
  }
  writeFileSync(stamp, source)
  return binary
}

function states() {
  const list = []
  for (const size of sizes) {
    for (const view of ['home', 'session']) {
      for (const theme of ['dark', 'light']) {
        list.push({ size, view, theme, sidebar: 'expanded', drawer: 'open', notice: null, empty: null })
      }
    }
  }
  // The boundary states a user meets when the host misbehaves.
  const first = sizes[0]
  for (const notice of ['pending', 'failed', 'disconnected', 'loading']) {
    list.push({ size: first, view: 'session', theme: 'dark', sidebar: 'expanded', drawer: 'closed', notice, empty: null })
  }
  list.push({ size: first, view: 'session', theme: 'light', sidebar: 'expanded', drawer: 'closed', notice: null, empty: 'messages' })
  return list
}

function name(state) {
  const parts = [
    state.size.width + 'x' + state.size.height,
    state.view,
    'sb-' + state.sidebar,
    'dw-' + state.drawer,
    state.theme,
  ]
  if (state.notice) parts.push(state.notice)
  if (state.empty) parts.push('empty-' + state.empty)
  return parts.join('_')
}

function url(origin, state) {
  const params = new URLSearchParams({
    view: state.view,
    theme: state.theme,
    sidebar: state.sidebar,
    drawer: state.drawer,
  })
  if (state.notice) params.set('notice', state.notice)
  if (state.empty) params.set('empty', state.empty)
  return origin + '/harness/narrow-window.html?' + params.toString()
}

// The page is served by the Vite server in this same process, so the tool has
// to run without blocking the event loop.
function shoot(binary, target, state) {
  const png = path.join(outDir, name(state) + '.png')
  const json = path.join(outDir, name(state) + '.json')
  return new Promise(resolve => {
    const child = spawn(binary, [
      '--url', target,
      '--out', png,
      '--json', json,
      '--width', String(state.size.width),
      '--height', String(state.size.height),
      '--wait-ms', '12000',
      // The probe runs in a temporary directory: a command line tool without
      // a bundle identifier can resolve its data container against the
      // working directory, and that folder has no business in the tree.
    ], { cwd: tmpdir() })
    let stderr = ''
    child.stderr.on('data', chunk => { stderr += String(chunk) })
    const timer = setTimeout(() => { child.kill('SIGKILL') }, 120_000)
    child.on('close', code => {
      clearTimeout(timer)
      if (code !== 0) {
        resolve({ name: name(state), error: (stderr.trim() || 'the snapshot tool failed with code ' + code) })
        return
      }
      let measurement
      try {
        measurement = JSON.parse(readFileSync(json, 'utf8'))
      } catch {
        resolve({ name: name(state), error: 'the snapshot tool wrote no measurement' })
        return
      }
      rmSync(json, { force: true })
      resolve({ name: name(state), file: path.basename(png), ...measurement })
    })
  })
}

async function main() {
  const watchdog = setTimeout(() => {
    console.error('webkit-matrix exceeded 15 minutes')
    process.exit(4)
  }, 15 * 60_000)
  mkdirSync(outDir, { recursive: true })
  const binary = buildTool()
  const server = await createServer({
    root: desktopRoot,
    configLoader: 'native',
    logLevel: 'error',
    server: { host: '127.0.0.1', port: 0, strictPort: false },
  })
  await server.listen()
  const origin = 'http://127.0.0.1:' + server.httpServer.address().port
  const results = {
    label,
    engine: 'WKWebView (WebKit) — the engine the macOS app renders in',
    generatedAt: new Date().toISOString(),
    node: process.version,
    platform: process.platform,
    sizes,
    states: [],
  }
  try {
    for (const state of states()) {
      if (only && !name(state).includes(only)) continue
      const shot = await shoot(binary, url(origin, state), state)
      results.states.push(shot)
      if (shot.error) {
        console.log('FAIL ' + shot.name + '  ' + shot.error)
        continue
      }
      console.log(
        'ok   ' + shot.name +
        '  dpr=' + shot.devicePixelRatio +
        '  overflowX=' + (shot.scrollWidth > shot.clientWidth) +
        '  elements=' + shot.overflowCount +
        '  scrollbar=' + shot.scrollbarWidth +
        '  ready=' + shot.harnessReady +
        (shot.harnessError ? '  error=' + shot.harnessError : ''),
      )
    }
  } finally {
    await server.close()
  }
  writeFileSync(path.join(outDir, 'webkit-matrix.json'), JSON.stringify(results, null, 2))
  const failed = results.states.filter(state =>
    state.error || state.overflowCount > 0 || state.scrollWidth > state.clientWidth ||
    state.harnessError || state.harnessReady !== '1')
  console.log('WEBKIT_MATRIX states=' + results.states.length + ' failed=' + failed.length + ' out=' + outDir)
  clearTimeout(watchdog)
  if (failed.length) {
    for (const state of failed) console.log('  failed: ' + state.name + ' ' + JSON.stringify(state.error || state.overflow))
    process.exit(1)
  }
}

await main()
