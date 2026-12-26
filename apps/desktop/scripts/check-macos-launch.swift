// Exercise the actual signed bundle via LaunchServices with no browser,
// shell launcher, Accessibility access or user account. The optional personal
// mode is for a clean first installation only. Existing data is never adopted.
import AppKit
import Foundation
import Darwin

func require(_ condition: Bool, _ message: String) {
    if !condition {
        FileHandle.standardError.write(Data((message + "\n").utf8))
        exit(1)
    }
}

let args = CommandLine.arguments
require(args.count == 4, "Expected app-path, commit and scratch or first-install")
let installed = args[3] == "first-install"
require(installed || args[3] == "scratch", "Unknown profile")
let app = URL(fileURLWithPath: args[1]).standardizedFileURL
let fm = FileManager.default
let id = "com.libravion.desktop.personal"
let existing = NSRunningApplication.runningApplications(withBundleIdentifier: id)
require(existing.isEmpty, "Already running. No launch or termination attempted.")
require(app.lastPathComponent == "Libravion.app" && app.resolvingSymlinksInPath().path == app.path,
        "Expected a canonical bundle")
require(!installed || app.path == "/Applications/Libravion.app", "Wrong Applications path")
let info = Bundle(url: app)?.infoDictionary
require(info?["CFBundleIdentifier"] as? String == id &&
        info?["LibravionSourceCommit"] as? String == args[2], "Incorrect source identity")
let signature = Process()
signature.executableURL = URL(fileURLWithPath: "/usr/bin/codesign")
signature.arguments = ["--verify", "--strict", "--deep", app.path]
try signature.run()
signature.waitUntilExit()
require(signature.terminationStatus == 0, "Invalid local seal")

let scratch = URL(fileURLWithPath: "/private/tmp/libravion-launch-\(UUID().uuidString)")
let personal = fm.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/\(id)")
let root = installed ? personal : scratch
var st = stat()
require(lstat(root.path, &st) == -1 && errno == ENOENT, "Existing or inaccessible data root")
if !installed {
    try fm.createDirectory(at: root, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
}
let database = root.appendingPathComponent("workspace-v1/workspace.sqlite3")
let marker = root.appendingPathComponent(".libravion-personal")
func until(_ seconds: Double, _ done: () -> Bool) -> Bool {
    let deadline = Date(timeIntervalSinceNow: seconds)
    while Date() < deadline && !done() {
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
    }
    return done()
}
func fileID(_ url: URL) throws -> UInt64 {
    let mode = try fm.attributesOfItem(atPath: url.path)
    require(mode[.type] as? FileAttributeType == .typeRegular, "Not a regular file")
    return (mode[.systemFileNumber] as! NSNumber).uint64Value
}

var dbID: UInt64?
var markerID: UInt64?
for pass in 1...2 {
    let config = NSWorkspace.OpenConfiguration()
    config.activates = false
    config.createsNewApplicationInstance = true
    config.addsToRecentItems = false
    config.promptsUserIfNeeded = false
    var env = ["LIBRAVION_GUI_NO_PROVIDER": "1"]
    if !installed { env["LIBRAVION_DATA_ROOT"] = root.path }
    config.environment = env
    var launched: NSRunningApplication?
    var returned = false
    NSWorkspace.shared.openApplication(at: app, configuration: config) { result, error in
        launched = result
        if let error = error as NSError? { print("LaunchServices error", error.domain, error.code) }
        returned = true
    }
    require(until(25, { returned }), "No LaunchServices response")
    guard let instance = launched, instance.bundleURL?.standardizedFileURL.path == app.path,
          instance.bundleIdentifier == id else {
        require(false, "Launch not confirmed for the selected bundle")
        break
    }
    let ready = until(32, {
        instance.isTerminated || (instance.isFinishedLaunching && fm.fileExists(atPath: database.path))
    })
    if ready && !instance.isTerminated { RunLoop.current.run(until: Date(timeIntervalSinceNow: 3)) }
    require(ready && instance.isFinishedLaunching && !instance.isTerminated, "Application did not stay ready")
    let thisDB = try fileID(database)
    require(dbID == nil || dbID == thisDB, "Workspace replaced on restart")
    dbID = thisDB
    let attrs = try fm.attributesOfItem(atPath: root.path)
    require((attrs[.posixPermissions] as? NSNumber)?.intValue == 0o700, "Unexpected root mode")
    if installed {
        let thisMarker = try fileID(marker)
        require(markerID == nil || thisMarker == markerID, "Personal profile replaced")
        markerID = thisMarker
    }
    require(!fm.fileExists(atPath: root.appendingPathComponent("providers").path),
            "Unexpected provider directory")
    require(instance.terminate() && until(25, { instance.isTerminated }), "Normal termination not confirmed")
    let check = Process()
    check.executableURL = URL(fileURLWithPath: "/usr/bin/sqlite3")
    check.arguments = ["-readonly", database.path, "PRAGMA quick_check; PRAGMA user_version;"]
    let stdout = Pipe()
    check.standardOutput = stdout
    try check.run()
    check.waitUntilExit()
    let values = String(decoding: stdout.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    require(check.terminationStatus == 0 && values == "ok\n10\n", "Unexpected workspace schema or integrity")
    print("launch=\(pass) mode=\(args[3]) ready=true normal_exit=true stable_database=true schema=10 quick_check=ok provider_directory=absent")
}
if !installed {
    try fm.removeItem(at: scratch)
}
