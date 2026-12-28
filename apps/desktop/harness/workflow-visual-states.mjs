// Dev-only: the states of the workflow surface, measured in the engine the
// macOS app renders in.
//
// The workflow library belongs to the branch of Kody, so these states only
// mount in a tree that has it. On a tree without it every state fails with
// "the surface did not mount", which is the honest answer instead of a
// picture of a shell that stayed closed.
//
//   node harness/webkit-matrix.mjs --states harness/workflow-visual-states.mjs \
//     --label workflow-native --out <dir> --sizes 1440x900,1040x700,900x700,820x560
//
// The lag probe is the reason these states carry a sampling window: the
// shell re-renders on its own clock, and the longest block of the main
// thread is what that re-render costs the user.

const MANY = 'perf=60'

// The project row opens the project, the toggle opens the workflow panel.
const openLibrary = `(() => {
  const rows = [...document.querySelectorAll('.alpha2-project-row')]
  const row = rows.find(r => (r.textContent || '').includes('Libravion')) || rows[rows.length - 1]
  if (!row) return false
  row.click()
  const timer = setInterval(() => {
    const toggle = document.querySelector('.wf-toggle')
    if (!toggle) return
    clearInterval(timer)
    window.__lvToggleT0 = performance.now()
    toggle.click()
  }, 60)
  return true
})()`

// The first saved workflow opens the run view.
const openRun = `(() => {
  const rows = [...document.querySelectorAll('.alpha2-project-row')]
  const row = rows.find(r => (r.textContent || '').includes('Libravion')) || rows[rows.length - 1]
  if (!row) return false
  row.click()
  const timer = setInterval(() => {
    const toggle = document.querySelector('.wf-toggle')
    if (!toggle) return
    clearInterval(timer)
    window.__lvToggleT0 = performance.now()
    toggle.click()
    const next = setInterval(() => {
      const item = document.querySelector('.workflow-panel .lr-row')
      if (!item) return
      clearInterval(next)
      window.__lvRowT0 = performance.now()
      item.click()
    }, 60)
  }, 60)
  return true
})()`

// The reading, taken when the surface is on the page.
const readSurface = `(() => {
  const panel = document.querySelector('.workflow-panel')
  const page = document.querySelector('.workflow-panel .lr-page')
  const picker = document.querySelector('nav[aria-label="节点与依赖"]')
  const events = document.querySelector('section[aria-label="事件记录"]')
  const label = events && events.querySelector('.wf-line strong')
  const now = performance.now()
  const toggleAt = window.__lvToggleT0 || 0
  const rowAt = window.__lvRowT0 || 0
  return JSON.stringify({
    panel: !!panel,
    openMs: toggleAt ? Math.round(now - toggleAt) : null,
    runMs: rowAt ? Math.round(now - rowAt) : null,
    domNodes: document.querySelectorAll('*').length,
    libraryRows: panel ? panel.querySelectorAll('.lr-row').length : null,
    nodeButtons: picker ? picker.querySelectorAll('button').length : null,
    eventRows: events ? events.querySelectorAll('.wf-event').length : null,
    eventLabel: label ? label.textContent : null,
    pageHeight: page ? page.scrollHeight : null,
    pageVisible: page ? page.clientHeight : null,
    scrollable: page ? page.scrollHeight > page.clientHeight + 1 : null,
  })
})()`

// The diagnostics surface holds the activity panel, which shows how long
// the runtime has been connected. That text moves every second, so the
// samples prove that the shell's own clock is running in this engine.
const openDiagnostics = `(() => {
  window.dispatchEvent(new Event('libravion:open-diagnostics'))
  return true
})()`

const watchClock = `(() => {
  window.__lvWatch = { samples: [] }
  const read = () => {
    const panel = document.querySelector('.activity-panel')
    const codes = panel ? [...panel.querySelectorAll('code')].map(node => node.textContent) : []
    window.__lvWatch.samples.push(codes)
  }
  read()
  window.__lvWatchTimer = setInterval(read, 400)
  return true
})()`

// The probe page asks the stub for the shipped provider transport, so the
// shell really connects and its own one-second clock really starts. The
// page can switch that clock off, so the two runs differ by the clock.
const probePage = extra => '/harness/perf-probe.html?transport=provider&view=session&turns=40&perf=60' + extra

export const states = sizes => {
  const list = []
  // The shell follows the system appearance unless the theme is pinned, so
  // the pictures are pinned to one theme.
  const theme = 'dark'
  for (const size of sizes) {
    // The comparison: the same shell without the workflow surface.
    list.push({
      name: 'baseline-session',
      size,
      path: '/harness/index.html?view=session&turns=40&' + MANY,
      theme,
      afterScript: readSurface,
      lag: true,
      sampleMs: 4000,
    })
    // The clock: the shell re-renders on its own every second, and the
    // reading says how long that re-render held the main thread.
    list.push({
      name: 'clock-tick',
      size,
      path: '/harness/index.html?view=session&turns=40&' + MANY,
      theme,
      script: openDiagnostics,
      expect: '.diagnostic-commands',
      watch: watchClock,
      lag: true,
      sampleMs: 4000,
    })
    list.push({
      name: 'workflow-library',
      size,
      path: '/harness/index.html?view=session&turns=40&' + MANY,
      theme,
      script: openLibrary,
      expect: '.workflow-panel .lr-row',
      afterScript: readSurface,
      lag: true,
      sampleMs: 4000,
    })
    list.push({
      name: 'workflow-run',
      size,
      path: '/harness/index.html?view=session&turns=40&' + MANY,
      theme,
      script: openRun,
      expect: 'section[aria-label="事件记录"]',
      afterScript: readSurface,
      lag: true,
      sampleMs: 4000,
    })
    list.push({
      name: 'workflow-run-32-nodes',
      size,
      path: '/harness/index.html?view=session&turns=40&' + MANY + '&workflow_scale=32',
      theme,
      script: openRun,
      expect: 'section[aria-label="事件记录"]',
      afterScript: readSurface,
      lag: true,
      sampleMs: 4000,
    })
  }
  // The clock of the shell, with and without. These states are measured
  // at one size: the reading is about the clock, not about the window.
  const first = sizes[0]
  list.push({
    name: 'clock-on-baseline',
    size: first,
    path: probePage(''),
    theme,
    afterScript: readSurface,
    lag: true,
    sampleMs: 4000,
  })
  list.push({
    name: 'clock-off-baseline',
    size: first,
    path: probePage('&clock=off'),
    theme,
    afterScript: readSurface,
    lag: true,
    sampleMs: 4000,
  })
  list.push({
    name: 'clock-on-workflow-32',
    size: first,
    path: probePage('&workflow_scale=32'),
    theme,
    script: openRun,
    expect: 'section[aria-label="事件记录"]',
    afterScript: readSurface,
    lag: true,
    sampleMs: 4000,
  })
  list.push({
    name: 'clock-off-workflow-32',
    size: first,
    path: probePage('&workflow_scale=32&clock=off'),
    theme,
    script: openRun,
    expect: 'section[aria-label="事件记录"]',
    afterScript: readSurface,
    lag: true,
    sampleMs: 4000,
  })
  return list
}
