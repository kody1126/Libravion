// Dev-only: measure the keyboard behaviour of the scroll panes in the engine
// the macOS app ships with.
//
// The Chromium probe measures where the Tab key stops and whether the arrow
// keys move the conversation. This tool answers the same two questions in
// WKWebView, by sending real key events to the web view and reading what the
// page reports afterwards. It needs no screen recording permission: the
// window is transparent and the page is measured, not photographed.
//
//   swiftc -O harness/webkit-keyboard.swift -o /tmp/webkit-keyboard
//   /tmp/webkit-keyboard --url http://127.0.0.1:5173/harness/index.html?view=session --out /tmp/kb-native.json

import Cocoa
import WebKit

let focusPaneScript = """
(() => {
  const el = document.querySelector('__PANE__')
  if (!el) return JSON.stringify({ error: 'no conversation pane' })
  const child = __FOCUS_CHILD__ ? el.querySelector('a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])') : null
  const target = child || el
  target.focus({ preventScroll: true })
  el.scrollTop = 400
  el.scrollLeft = 0
  const descendants = [...el.querySelectorAll('*')].filter(child => child.tabIndex >= 0)
  return JSON.stringify({
    focused: document.activeElement === el,
    tabIndex: el.tabIndex,
    role: el.getAttribute('role'),
    label: el.getAttribute('aria-label'),
    scrollTop: el.scrollTop,
    scrollLeft: el.scrollLeft,
    scrollWidth: el.scrollWidth,
    scrollHeight: el.scrollHeight,
    clientHeight: el.clientHeight,
    scrollable: el.scrollHeight > el.clientHeight + 1,
    focusableDescendants: descendants.length,
  })
})()
"""

let scrollScript = """
(() => {
  const el = document.querySelector('__PANE__')
  const doc = document.scrollingElement || document.documentElement
  return el ? JSON.stringify({
    scrollTop: el.scrollTop,
    scrollLeft: el.scrollLeft,
    focused: document.activeElement === el,
    documentScrollTop: doc ? doc.scrollTop : null,
  }) : 'null'
})()
"""

let focusScript = """
(() => {
  const el = document.activeElement
  if (!el) return 'none'
  if (el === document.body) return 'body'
  const cls = typeof el.className === 'string' ? el.className : ''
  const pane = ['.alpha2-stream', '.alpha2-side-scroll', '.alpha2-drawer-body']
    .find(selector => el.matches(selector))
  return (pane ? 'PANE:' : '') + el.tagName.toLowerCase() + '.' + cls.split(/\\s+/).slice(0, 2).join('.')
})()
"""

// The page records the keys it receives, so a key that arrives as something
// else is visible instead of guessed.
let installLogger = """
(() => {
  window.__libravionKeys = []
  document.addEventListener('keydown', event => {
    window.__libravionKeys.push({
      key: event.key, code: event.code, keyCode: event.keyCode,
      prevented: event.defaultPrevented,
      target: event.target && event.target.className ? String(event.target.className).split(' ')[0] : String(event.target && event.target.tagName),
    })
  }, true)
  return true
})()
"""

let keysScript = """
(() => JSON.stringify(window.__libravionKeys || []))()
"""

let panesScript = """
(() => {
  const out = {}
  for (const [name, selector] of [['conversation', '.alpha2-stream'], ['rail', '.alpha2-side-scroll'], ['activity', '.alpha2-drawer-body']]) {
    const el = document.querySelector(selector)
    if (!el) { out[name] = null; continue }
    out[name] = {
      tabIndex: el.tabIndex,
      role: el.getAttribute('role'),
      label: el.getAttribute('aria-label'),
      scrollable: el.scrollHeight > el.clientHeight + 1,
    }
  }
  return JSON.stringify(out)
})()
"""

func argument(_ name: String, _ fallback: String) -> String {
    guard let index = CommandLine.arguments.firstIndex(of: "--" + name) else { return fallback }
    let next = index + 1
    if next >= CommandLine.arguments.count { return fallback }
    return CommandLine.arguments[next]
}

guard let url = URL(string: argument("url", "")) else {
    FileHandle.standardError.write("a valid --url is required\n".data(using: .utf8)!)
    exit(2)
}
let outPath = argument("out", "")
let width = Double(argument("width", "1440")) ?? 1440
let height = Double(argument("height", "900")) ?? 900
let tabPresses = Int(argument("tabs", "60")) ?? 60
// The pane under test: the conversation by default, a code block or a table
// when the reading surface is the subject.
let paneSelector = argument("pane", ".alpha2-stream")
// A surface can be made to overflow on purpose, so the focus contract of a
// surface that does not overflow today can still be measured.
let widenSelector = argument("widen", "")
let widenWidth = argument("width", "2400")
// Focus a child of the surface instead of the surface itself.
let focusChild = argument("focus-child", "false")
let arrowPresses = Int(argument("arrows", "5")) ?? 5

final class Run: NSObject, WKNavigationDelegate {
    let webView: WKWebView
    let url: URL
    let outPath: String
    var result: [String: Any] = [:]
    var tabStops: [String] = []
    var arrowReadings: [[String: Any]] = []
    var arrowTrace: [[Double]] = []
    var currentBefore: [String: Any] = [:]
    weak var window: NSWindow?

    // Every key is tried on its own and its own trace, so the result says
    // which keys move the conversation and how far.
    let arrowKeys: [(name: String, characters: String, keyCode: UInt16)] = [
        ("arrowDown", "\u{F701}", 125),
        ("arrowUp", "\u{F700}", 126),
        ("arrowRight", "\u{F703}", 124),
        ("arrowLeft", "\u{F702}", 123),
        ("pageDown", "\u{F72B}", 121),
        ("space", " ", 49),
    ]

    init(url: URL, outPath: String, width: Double, height: Double) {
        self.url = url
        self.outPath = outPath
        let config = WKWebViewConfiguration()
        // The harness boots through two animation frames. A window that the
        // user cannot see does not get them, so the frame signal is a timer.
        let frames = WKUserScript(source: """
        (function () {
          if (window.__libravionFrameSignal) return;
          window.__libravionFrameSignal = true;
          window.requestAnimationFrame = function (callback) {
            return setTimeout(function () { callback(performance.now()); }, 16);
          };
          window.cancelAnimationFrame = function (handle) { clearTimeout(handle); };
        })()
        """, injectionTime: .atDocumentStart, forMainFrameOnly: true)
        config.userContentController.addUserScript(frames)
        self.webView = WKWebView(frame: NSRect(x: 0, y: 0, width: width, height: height), configuration: config)
        super.init()
        webView.navigationDelegate = self
    }

    func start() {
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(60000)) {
            FileHandle.standardError.write("the run did not finish in time\n".data(using: .utf8)!)
            exit(5)
        }
        webView.load(URLRequest(url: url))
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        waitReady(remaining: 25000)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        FileHandle.standardError.write("navigation failed: \(error.localizedDescription)\n".data(using: .utf8)!)
        exit(3)
    }

    func waitReady(remaining: Int) {
        webView.evaluateJavaScript("document.documentElement.dataset.harnessReady === '1' || document.documentElement.dataset.harnessError !== undefined || !!document.querySelector('.alpha2-stream')") { [weak self] result, _ in
            guard let self else { return }
            if (result as? Bool) == true {
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(500)) { self.startKeys() }
                return
            }
            if remaining <= 0 {
                FileHandle.standardError.write("the page did not mount in time\n".data(using: .utf8)!)
                exit(6)
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(100)) {
                self.waitReady(remaining: remaining - 100)
            }
        }
    }

    func evaluate(_ script: String, then: @escaping (Any?) -> Void) {
        let prepared = script
            .replacingOccurrences(of: "__PANE__", with: paneSelector)
            .replacingOccurrences(of: "__FOCUS_CHILD__", with: focusChild)
        webView.evaluateJavaScript(prepared) { value, _ in then(value) }
    }

    func decode(_ value: Any?) -> [String: Any] {
        let text = (value as? String) ?? "{}"
        return (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any] ?? [:]
    }

    func startKeys() {
        if widenSelector.isEmpty {
            self.beginKeys()
            return
        }
        let widenScript = """
        (() => {
          const el = document.querySelector('__WIDEN__')
          if (el) { el.style.width = '__WIDTH__'; el.style.minWidth = '__WIDTH__' }
          // The shell re-renders on its clock, which can replace the node, so
          // the width is kept on whatever table is there.
          if (window.__libravionWiden) clearInterval(window.__libravionWiden)
          window.__libravionWidenCount = 0
          window.__libravionWiden = setInterval(() => {
            const table = document.querySelector('__WIDEN__')
            if (table) { table.style.width = '__WIDTH__'; table.style.minWidth = '__WIDTH__' }
            window.__libravionWidenCount += 1
          }, 50)
          const wrap = document.querySelector('__PANE__')
          return JSON.stringify({
            widened: !!el,
            widenedWidth: el ? Math.round(el.getBoundingClientRect().width) : null,
            wrapScrollWidth: wrap ? wrap.scrollWidth : null,
            wrapClientWidth: wrap ? wrap.clientWidth : null,
            wrapTabIndex: wrap ? wrap.tabIndex : null,
            wrapLabel: wrap ? wrap.getAttribute('aria-label') : null,
          })
        })()
        """
        let prepared = widenScript
            .replacingOccurrences(of: "__WIDEN__", with: widenSelector)
            .replacingOccurrences(of: "__WIDTH__", with: widenWidth)
        evaluate(prepared) { [weak self] value in
            guard let self else { return }
            self.result["widened"] = self.decode(value)
            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(600)) { self.beginKeys() }
        }
    }

    func beginKeys() {
        let afterWiden = """
        (() => {
          const wrap = document.querySelector('__PANE__')
          const table = document.querySelector('.lr-md-table')
          return JSON.stringify({
            tableWidth: table ? Math.round(table.getBoundingClientRect().width) : null,
            tableInlineStyle: table ? table.getAttribute('style') : null,
            widenCount: window.__libravionWidenCount || 0,
            tableCount: document.querySelectorAll('.lr-md-table').length,
            wrapScrollWidth: wrap ? wrap.scrollWidth : null,
            wrapClientWidth: wrap ? wrap.clientWidth : null,
            wrapTabIndex: wrap ? wrap.tabIndex : null,
            wrapLabel: wrap ? wrap.getAttribute('aria-label') : null,
          })
        })()
        """
        evaluate(afterWiden) { [weak self] value in
            guard let self else { return }
            self.result["afterWiden"] = self.decode(value)
            self.beginKeysNow()
        }
    }

    func beginKeysNow() {
        evaluate(installLogger) { [weak self] _ in
            guard let self else { return }
            self.evaluate(focusPaneScript) { value in
                let data = self.decode(value)
                self.runKey(index: 0)
            }
        }
    }

    func runKey(index: Int) {
        guard index < arrowKeys.count else {
            let moved = arrowReadings.contains { entry in
                let trace = entry["trace"] as? [[Double]] ?? []
                guard let first = trace.first, let last = trace.last else { return false }
                return last[0] != first[0] || last[1] != first[1]
            }
            result["arrowMoved"] = moved
            runTabWalk(index: 0)
            return
        }
        let key = arrowKeys[index]
        // The pane is put back to the same place, so every key starts from
        // the same position.
        evaluate(focusPaneScript) { [weak self] value in
            guard let self else { return }
            self.currentBefore = self.decode(value)
            self.arrowTrace = []
            self.pressAndRead(index: 0, key: key)
        }
    }

    // The position is read after every single press, so the trace says how
    // much one key moves the conversation.
    func pressAndRead(index: Int, key: (name: String, characters: String, keyCode: UInt16)) {
        if index >= arrowPresses {
            finishKey(key: key)
            return
        }
        sendKey(character: key.characters, keyCode: key.keyCode)
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(140)) { [weak self] in
            guard let self else { return }
            self.evaluate(scrollScript) { value in
                let data = self.decode(value)
                // The trace holds both axes: a code block scrolls sideways,
                // the conversation scrolls down.
                self.arrowTrace.append([data["scrollTop"] as? Double ?? 0, data["scrollLeft"] as? Double ?? 0])
                self.pressAndRead(index: index + 1, key: key)
            }
        }
    }

    func finishKey(key: (name: String, characters: String, keyCode: UInt16)) {
        evaluate(keysScript) { [weak self] value in
            guard let self else { return }
            let log = (value as? String) ?? "[]"
            let trace = self.arrowTrace
            let before = self.currentBefore
            let last = trace.last ?? [0.0, 0.0]
            let after: [String: Any] = ["scrollTop": last[0], "scrollLeft": last[1]]
            self.arrowReadings.append([
                "key": key.name,
                "before": before,
                "after": ["scrollTop": after],
                "trace": trace,
                "keys": log,
            ])
            self.runKey(index: self.arrowKeys.firstIndex(where: { $0.name == key.name })! + 1)
        }
    }

    // The Tab walk: where does the focus actually stop?
    func runTabWalk(index: Int) {
        guard index < tabPresses else {
            finish()
            return
        }
        sendKey(character: "\t", keyCode: 48)
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(60)) { [weak self] in
            guard let self else { return }
            self.evaluate(focusScript) { value in
                let stop = (value as? String) ?? "none"
                self.tabStops.append(stop)
                if self.tabStops.count > 1 && self.tabStops[self.tabStops.count - 1] == self.tabStops[0] {
                    self.finish()
                    return
                }
                self.runTabWalk(index: index + 1)
            }
        }
    }

    func sendKey(character: String, keyCode: UInt16) {
        guard let window = window else { return }
        let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [],
                                     timestamp: ProcessInfo.processInfo.systemUptime,
                                     windowNumber: window.windowNumber, context: nil,
                                     characters: character, charactersIgnoringModifiers: character,
                                     isARepeat: false, keyCode: keyCode)
        guard let event else { return }
        window.sendEvent(event)
        let up = NSEvent.keyEvent(with: .keyUp, location: .zero, modifierFlags: [],
                                  timestamp: ProcessInfo.processInfo.systemUptime,
                                  windowNumber: window.windowNumber, context: nil,
                                  characters: character, charactersIgnoringModifiers: character,
                                  isARepeat: false, keyCode: keyCode)
        if let up { window.sendEvent(up) }
    }

    func finish() {
        evaluate(panesScript) { [weak self] value in
            guard let self else { return }
            let panes = self.decode(value)
            let payload: [String: Any] = [
                "schema": "libravion.webkit-keyboard.v1",
                "engine": "WKWebView (the engine the macOS app ships with)",
                "url": self.url.absoluteString,
                "panes": panes,
                "widened": self.result["widened"] as? [String: Any] ?? [:],
                "afterWiden": self.result["afterWiden"] as? [String: Any] ?? [:],
                "arrowMoved": self.result["arrowMoved"] as? Bool ?? false,
                "arrowKeys": self.arrowReadings,
                "tabPresses": self.tabStops.count,
                "tabStops": self.tabStops,
                "panesReached": Array(Set(self.tabStops.compactMap { stop in
                    stop.hasPrefix("PANE:") ? String(stop.dropFirst(5)) : nil
                })).sorted(),
            ]
            let json = (try? JSONSerialization.data(withJSONObject: payload, options: [.prettyPrinted, .sortedKeys])) ?? Data()
            if !self.outPath.isEmpty {
                try? json.write(to: URL(fileURLWithPath: self.outPath))
            }
            print(String(data: json, encoding: .utf8) ?? "{}")
            exit(0)
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)

let run = Run(url: url, outPath: outPath, width: width, height: height)
let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: width, height: height),
                      styleMask: [.borderless], backing: .buffered, defer: false)
window.contentView = run.webView
run.window = window
// The window has to be on screen and key: an off screen window stops the page
// from running requestAnimationFrame, and only the key window receives the key
// events the walk sends. It stays fully transparent, so the user sees nothing.
let screenFrame = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: width, height: height)
window.setFrameOrigin(NSPoint(x: screenFrame.minX, y: screenFrame.minY))
window.alphaValue = 0
window.isOpaque = false
window.backgroundColor = .clear
window.orderFrontRegardless()
window.makeKey()
app.activate(ignoringOtherApps: true)
run.start()
app.run()
