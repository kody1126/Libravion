"""Verify initial account UI with a new test profile on Apple Silicon.

Requires the pinned, preinstalled dependency and a built frontend. Uses a
hidden copy with no opt-in. Abort on every attempted agent/auth launch.
"""
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import tempfile

smoke = runpy.run_path(str(Path(__file__).with_name("stage02-macos-smoke.py")))
replace = smoke["replace_once"]
run_js = r"""  async function run() {
    await until('desktop', () => one('.alpha2'))
    await pause(500)
    window.dispatchEvent(new Event('libravion:open-agent-settings'))
    const panel = await until('accounts', () => one('.agent-account'))
    await until('verified', () => panel.textContent.includes('独立版 0.179.0'))
    expect('consent', panel.textContent.includes('Codex 隔离聊天偏好') &&
      panel.textContent.includes('隔离聊天未启用'))
    expect('cards', panel.querySelectorAll('article').length === 5)
    for (const more of panel.querySelectorAll('button[aria-expanded="false"]')) {
      more.click()
      await pause(100)
    }
    const buttons = [...panel.querySelectorAll('button[id^="agent-account-"]')]
    expect('noRun', buttons.length >= 5 && buttons.every(control => control.disabled))
    expect('fit', checkWidth() && [...panel.querySelectorAll('article')].every(card =>
      card.scrollWidth <= card.clientWidth + 1))
    await click('inspect', () => button('重新检查', panel))
    await until('repeat', () => panel.textContent.includes('独立版 0.179.0') &&
      panel.textContent.includes('隔离聊天未启用'))
    return 'OK-' + results.join(',')
  }
"""

if __name__ == "__main__":
    if not __debug__ or (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise RuntimeError("Use Python with assertions on macOS arm64")
    with tempfile.TemporaryDirectory(prefix="mac-initial-", dir="/private/tmp") as temp:
        root = Path(temp).resolve()
        home = root / "home"
        for folder in (home, home / "Library", home / "Library/Application Support", root / "tmp"):
            folder.mkdir(mode=0o700)
        crate = smoke["prepare"](root)
        entry = crate / "src/main.rs"
        source = entry.read_text()
        begin = source.index("    assert!(provider_stats::no_provider_mode());")
        end = source.index("    assert!(matches!(round, 1..=3));", begin)
        preflight = r'''    let round = 2u32;
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("home");
    assert_eq!(std::env::home_dir().unwrap(), home);
    assert!(std::env::var_os("LIBRAVION_DATA_ROOT").is_none());
    assert!(!native::personal_mac_b1_chat_enabled());
'''
        source = source[:begin] + preflight + source[end:]
        source = replace(source, "    let auth_host = agent_auth::Host::default();", r'''    assert_eq!(
        mac_desktop::root().unwrap(), home.join("Library/Application Support/com.libravion.desktop.personal"));
    assert!(!mac_desktop::next_launch());
    assert!(!native::personal_mac_b1_chat_enabled());
    let auth_host = agent_auth::Host::default();''')
        entry.write_text(replace(source, "safe && zero && provider_stats::no_provider_mode()",
                                 "safe && zero && !native::personal_mac_b1_chat_enabled()"))
        stats = crate / "src/provider_stats.rs"
        source = stats.read_text()
        for name in ("note_codex_start()", "note_auth_flow_start()", "note_agy_usage_start()",
                     "note_preview_start(agent: &str)"):
            header = "pub fn " + name + " {"
            source = replace(source, header, header + "\n    std::process::abort();")
        stats.write_text(source)
        driver = crate / "src/stage02-macos-ui.js"
        js = driver.read_text()
        driver.write_text(js[:js.index("  async function run() {")].replace("n < 80", "n < 300") +
                          run_js + js[js.index("  window.addEventListener('DOMContentLoaded'"):])
        build = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()
        env = {key: os.environ[key] for key in ("PATH", "CARGO_HOME", "RUSTUP_HOME", "HOME", "CARGO_BUILD_JOBS",
                                               "CARGO_INCREMENTAL", "CARGO_PROFILE_DEV_DEBUG") if key in os.environ}
        subprocess.run(["cargo", "build", "--locked", "--offline", "--bin", "Stage02OfflineSmoke",
                        "--target-dir", str(build)], env=env, cwd=crate, check=True)
        binary = root / "Contents/MacOS/Libravion"
        binary.parent.mkdir(parents=True)
        shutil.copyfile(build / "debug/Stage02OfflineSmoke", binary)
        binary.chmod(0o700)
        run_env = {"PATH": "/usr/bin:/bin", "HOME": str(home), "TMPDIR": str(root / "tmp"),
                   "LANG": "en_US.UTF-8", "LIBRAVION_PERSONAL_MVP_MAC_CHAT_B1": "0",
                   "LIBRAVION_NATIVE_PREVIEW_AUTOSTART": "0"}
        result = subprocess.run([binary], cwd=root, env=run_env, timeout=75, text=True, capture_output=True)
        reports = [line for line in result.stdout.splitlines() if line.startswith("S02_RESULT=")]
        starts = [json.loads(line.split("=", 1)[1]) for line in result.stdout.splitlines()
                  if line.startswith("S02_STARTS=")]
        print("exit", result.returncode, *reports, "providerStarts", starts)
        assert result.returncode == 0 and len(reports) == 1 and reports[0].startswith("S02_RESULT=OK-")
        assert len(starts) == 1 and len(starts[0]) == 7 and not any(starts[0].values())
        profile = home / "Library/Application Support/com.libravion.desktop.personal"
        assert (profile / ".libravion-personal").is_file() and not (profile / ".codex-b1-opt-in").exists()
        assert not (profile / "providers").exists()
        print("fresh profile, no consent and no provider directory confirmed")
