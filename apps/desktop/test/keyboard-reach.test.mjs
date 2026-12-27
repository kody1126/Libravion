import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

// WKWebView - the engine the macOS app ships with - leaves a plain <button>
// or <a> out of the sequential focus order. Only the form controls and the
// elements that carry an explicit tab index are in it.
//
// The measurement is in the delivery evidence: on the session page the
// browser engine stops at 36 buttons, the native engine stops at none of
// them, and the only difference between the two pages is the tab index the
// buttons declare.
//
// So every interactive control of the app states its place in the order.
// A control that forgets it is unreachable by keyboard in the app the user
// actually runs, and that is a defect no later fix can undo quietly.

const srcDir = fileURLToPath(new URL('../src/', import.meta.url))

function sources(dir) {
  const found = []
  for (const name of readdirSync(dir).sort()) {
    const full = path.join(dir, name)
    if (statSync(full).isDirectory()) found.push(...sources(full))
    else if (name.endsWith('.tsx')) found.push(full)
  }
  return found
}

const files = sources(srcDir)

test('every button and link of the app states its place in the focus order', () => {
  const missing = []
  for (const file of files) {
    const source = readFileSync(file, 'utf8')
    const line = index => source.slice(0, index).split('\n').length
    for (const match of source.matchAll(/<button(?!\s+tabIndex)(?=[\s>/])/g)) {
      missing.push(path.basename(file) + ':' + line(match.index) + ' button')
    }
    for (const match of source.matchAll(/<a(?!\s+tabIndex)(?=\s+[A-Za-z][A-Za-z0-9]*\s*=)/g)) {
      missing.push(path.basename(file) + ':' + line(match.index) + ' link')
    }
  }
  assert.deepEqual(
    missing,
    [],
    'these controls never join the keyboard order in WKWebView: ' + missing.join(', '),
  )
})

test('the declarations and the controls of the app add up', () => {
  // The same invariant, counted a second way: a control that is written
  // somewhere else - through a shared element, a spread of props or a
  // fragment - shows up as a difference between the two counts.
  let controls = 0
  let declared = 0
  for (const file of files) {
    const source = readFileSync(file, 'utf8')
    controls += (source.match(/<button/g) || []).length
    declared += (source.match(/<button tabIndex=\{0\}/g) || []).length
    controls += (source.match(/<a(?=\s+[A-Za-z][A-Za-z0-9]*\s*=)/g) || []).length
    declared += (source.match(/<a tabIndex=\{0\}/g) || []).length
  }
  assert.ok(controls > 200, 'the app has this many interactive controls: ' + controls)
  assert.equal(declared, controls, 'every control has to declare its place in the focus order')
})
