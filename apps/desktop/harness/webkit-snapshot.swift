// Dev-only: render a page in a real WKWebView and write a PNG plus the
// layout numbers the page reports.
//
// The Chrome harness measures Chromium. The shipping macOS app renders in
// WebKit, where the classic scrollbar takes layout width, the font fallback
// differs and the boot order of the harness differs. This tool measures the
// same page in the engine the app actually uses, and it needs no screen
// recording permission: the snapshot is taken by WebKit itself.
//
//   swiftc -O harness/webkit-snapshot.swift -o /tmp/webkit-snapshot
//   /tmp/webkit-snapshot --url http://127.0.0.1:5173/harness/index.html \
//     --out /tmp/shot.png --json /tmp/shot.json --width 1440 --height 900
//
// The page is expected to announce its own readiness through
// documentElement.dataset.harnessReady (or harnessError), the way the
// harness pages do.

import Cocoa
import WebKit

let measureScript = """
(() => {
  const de = document.documentElement
  const vw = de.clientWidth
  const inScroller = el => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const s = getComputedStyle(p)
      if (s.overflowX === 'auto' || s.overflowX === 'scroll') return true
    }
    return false
  }
  const overflow = []
  for (const el of document.querySelectorAll('body *')) {
    const cs = getComputedStyle(el)
    if (cs.display === 'none' || cs.visibility === 'hidden') continue
    if (cs.overflowX === 'auto' || cs.overflowX === 'scroll') continue
    if (inScroller(el)) continue
    const r = el.getBoundingClientRect()
    if (r.width < 1 || r.height < 1) continue
    if (r.right > vw + 1 || r.left < -1) {
      overflow.push({
        tag: el.tagName.toLowerCase(),
        cls: (el.getAttribute('class') || '').slice(0, 60),
        left: Math.round(r.left),
        right: Math.round(r.right),
        position: cs.position,
      })
    }
  }
  const body = getComputedStyle(document.body)
  // The window drag region belongs to the native shell, so the web content
  // has to hand it over explicitly.
  const drag = [...document.querySelectorAll('[data-tauri-drag-region]')].map(el => {
    const r = el.getBoundingClientRect()
    return {
      cls: (el.getAttribute('class') || '').slice(0, 50),
      x: Math.round(r.left), y: Math.round(r.top),
      w: Math.round(r.width), h: Math.round(r.height),
    }
  })
  // The scroll panes have to be reachable by the keyboard on their own: a
  // long conversation cannot be read with the keyboard otherwise. Whether a
  // scroll container is focusable is an engine decision, so the fact is
  // measured here instead of assumed. The focus is restored right away, so
  // the snapshot is not taken from a focused pane.
  const keyboardPanes = {}
  for (const [name, selector] of [['conversation', '.alpha2-stream'], ['rail', '.alpha2-side-scroll'], ['activity', '.alpha2-drawer-body']]) {
    const el = document.querySelector(selector)
    if (!el) { keyboardPanes[name] = null; continue }
    const restore = document.activeElement
    let takesFocus = false
    try {
      el.focus({ preventScroll: true })
      takesFocus = document.activeElement === el
    } catch (error) {
      takesFocus = false
    }
    if (document.activeElement === el) {
      if (restore && restore !== el && restore !== document.body && typeof restore.focus === 'function') {
        restore.focus({ preventScroll: true })
      } else {
        el.blur()
      }
    }
    keyboardPanes[name] = {
      tabIndex: el.tabIndex,
      tabIndexAttr: el.getAttribute('tabindex'),
      role: el.getAttribute('role'),
      label: el.getAttribute('aria-label'),
      scrollable: el.scrollHeight > el.clientHeight + 1,
      takesFocus: takesFocus,
    }
  }
  return JSON.stringify({
    keyboardPanes: keyboardPanes,
    dragRegions: drag.length,
    drag: drag.slice(0, 6),
    title: document.title,
    theme: de.getAttribute('data-theme'),
    harnessReady: de.getAttribute('data-harness-ready'),
    harnessError: de.getAttribute('data-harness-error'),
    devicePixelRatio: window.devicePixelRatio,
    innerWidth: window.innerWidth,
    clientWidth: de.clientWidth,
    scrollWidth: de.scrollWidth,
    clientHeight: de.clientHeight,
    scrollHeight: de.scrollHeight,
    scrollbarWidth: window.innerWidth - de.clientWidth,
    bodyFontFamily: body.fontFamily,
    overflowCount: overflow.length,
    overflow: overflow.slice(0, 20),
  })
})()
"""

let readyScript = """
document.documentElement.dataset.harnessReady === '1' ||
document.documentElement.dataset.harnessError !== undefined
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
let outPath = argument("out", "snapshot.png")
let jsonPath = argument("json", "")
let width = Double(argument("width", "1440")) ?? 1440
let height = Double(argument("height", "900")) ?? 900
let settleMs = Int(argument("settle-ms", "400")) ?? 400
let waitMs = Int(argument("wait-ms", "25000")) ?? 25000

final class Shot: NSObject, WKNavigationDelegate {
    let webView: WKWebView
    let url: URL
    let outPath: String
    let jsonPath: String
    let settleMs: Int
    let waitMs: Int
    var captured = false

    init(url: URL, outPath: String, jsonPath: String, width: Double, height: Double, settleMs: Int, waitMs: Int) {
        self.url = url
        self.outPath = outPath
        self.jsonPath = jsonPath
        self.settleMs = settleMs
        self.waitMs = waitMs
        let config = WKWebViewConfiguration()
        // A command line tool has no bundle identifier, so the default data
        // store resolves to a folder named 'undefined' in the working
        // directory and pollutes the tree. The probes measure a page, they
        // do not need a store that survives the run.
        config.websiteDataStore = WKWebsiteDataStore.nonPersistent()
        // The harness boots through two animation frames. A window that the
        // user cannot see does not get them, so the frame signal is a timer.
        // Only the timing of the frame changes; the layout that is measured
        // and photographed is the layout the engine produced.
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
        // A page that never finishes loading must not park the run.
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(waitMs + settleMs + 15000)) {
            if !self.captured {
                FileHandle.standardError.write("the page did not load in time\n".data(using: .utf8)!)
                exit(5)
            }
        }
        webView.load(URLRequest(url: url))
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        waitReady(remaining: waitMs)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        FileHandle.standardError.write("navigation failed: \(error.localizedDescription)\n".data(using: .utf8)!)
        exit(3)
    }

    // The harness announces its own readiness; a snapshot taken earlier would
    // show a half mounted shell.
    func waitReady(remaining: Int) {
        webView.evaluateJavaScript(readyScript) { [weak self] result, _ in
            guard let self else { return }
            let ready = (result as? Bool) ?? false
            if ready {
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(self.settleMs)) { self.capture() }
                return
            }
            if remaining <= 0 {
                self.capture()
                return
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(100)) {
                self.waitReady(remaining: remaining - 100)
            }
        }
    }

    func capture() {
        webView.evaluateJavaScript(measureScript) { [weak self] result, _ in
            guard let self else { return }
            self.captured = true
            let text = (result as? String) ?? "{}"
            if !self.jsonPath.isEmpty {
                try? text.write(toFile: self.jsonPath, atomically: true, encoding: .utf8)
            }
            self.webView.takeSnapshot(with: nil) { image, snapError in
                if let image, let tiff = image.tiffRepresentation,
                   let rep = NSBitmapImageRep(data: tiff),
                   let png = rep.representation(using: .png, properties: [:]) {
                    try? png.write(to: URL(fileURLWithPath: self.outPath))
                    print(text)
                    exit(0)
                }
                FileHandle.standardError.write("snapshot failed: \(String(describing: snapError))\n".data(using: .utf8)!)
                exit(4)
            }
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)

let shot = Shot(url: url, outPath: outPath, jsonPath: jsonPath, width: width, height: height,
                settleMs: settleMs, waitMs: waitMs)
let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: width, height: height),
                      styleMask: [.borderless], backing: .buffered, defer: false)
window.contentView = shot.webView
// The window has to be on screen: an off screen window stops the page from
// running requestAnimationFrame, and the harness boots through two frames.
// It stays fully transparent, so the user sees nothing while the page is
// measured and photographed.
let screenFrame = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: width, height: height)
window.setFrameOrigin(NSPoint(x: screenFrame.minX, y: screenFrame.minY))
window.alphaValue = 0
window.isOpaque = false
window.backgroundColor = .clear
window.orderFrontRegardless()
shot.start()
app.run()
