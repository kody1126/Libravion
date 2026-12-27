// Every interactive control of the app states its place in the sequential
// focus order.
//
// WKWebView - the engine the macOS app ships with - leaves a plain <button>
// or <a> out of the focus order. Only the form controls and the elements
// that carry an explicit tab index are in it. The measurement is in the
// delivery evidence: on the session page the browser engine stops at 36
// buttons and the native engine stops at none of them.
//
//   node scripts/ensure-focus-order.mjs --check   # report, change nothing
//   node scripts/ensure-focus-order.mjs            # declare the missing ones
//
// The rule is the one the contract test holds, and the one the focus order
// of the app depends on: a control that relies on the default order of the
// engine works in the browser and disappears in the app.

import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const srcDir = path.resolve(here, '..', 'src')

const BUTTON = /<button(?!\s+tabIndex)(?=[\s>/])/g
const LINK = /<a(?!\s+tabIndex)(?=\s+[A-Za-z][A-Za-z0-9]*\s*=)/g

/** The controls of a source that never join the focus order. */
export function missingDeclarations(source) {
  const missing = []
  for (const match of source.matchAll(BUTTON)) missing.push({ index: match.index, kind: 'button' })
  for (const match of source.matchAll(LINK)) missing.push({ index: match.index, kind: 'link' })
  return missing.sort((a, b) => a.index - b.index)
}

/** The same source with the missing places declared. */
export function declareFocusOrder(source) {
  let added = 0
  let out = source.replace(BUTTON, () => { added += 1; return '<button tabIndex={0}' })
  out = out.replace(LINK, () => { added += 1; return '<a tabIndex={0}' })
  return { source: out, added }
}

function sources(dir) {
  const found = []
  for (const name of readdirSync(dir).sort()) {
    const full = path.join(dir, name)
    if (statSync(full).isDirectory()) found.push(...sources(full))
    else if (name.endsWith('.tsx')) found.push(full)
  }
  return found
}

const check = process.argv.includes('--check')
const files = sources(srcDir)
const problems = []
let added = 0

for (const file of files) {
  const before = readFileSync(file, 'utf8')
  const missing = missingDeclarations(before)
  if (missing.length > 0) {
    const lines = before.split('\n')
    for (const item of missing) {
      const line = before.slice(0, item.index).split('\n').length
      problems.push(path.relative(srcDir, file) + ':' + line + ' ' + item.kind)
    }
    if (!check) {
      const result = declareFocusOrder(before)
      writeFileSync(file, result.source)
      added += result.added
    }
  }
}

if (check) {
  if (problems.length > 0) {
    console.error('these controls never join the keyboard order in WKWebView:')
    for (const problem of problems) console.error('  ' + problem)
    process.exit(1)
  }
  console.log('every interactive control declares its place in the focus order')
} else {
  console.log('declared ' + added + ' controls in ' + files.length + ' files')
}
