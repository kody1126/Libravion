#!/usr/bin/env python3
"""Build and verify an app-only ARM64 Alpha preview. Never install or publish.

The existing local Codex dependency package path is deliberately separate:
this image does not redistribute vendor binaries or enable an installer pin.
"""
import argparse
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
import tempfile
import tarfile
import hashlib
from types import SimpleNamespace

SCRIPTS = Path(__file__).resolve().parent
build = runpy.run_path(str(SCRIPTS / 'build-macos-release.py'))
verify = runpy.run_path(str(SCRIPTS / 'verify-macos-dmg.py'))
require, sha = build['require'], build['sha']


def package(destination, *, update_only=False, with_archive=False):
    require((platform.system(), platform.machine()) == ('Darwin', 'arm64'), 'Apple Silicon required')
    require(os.getuid() != 0, 'Normal user required')
    require(build['REPO'] not in (destination.resolve(), *destination.resolve().parents), 'Choose a new folder outside the checkout')
    commit = build['sources']()
    require(build['output']('git', 'rev-parse', '--is-shallow-repository') == 'false', 'Full history needed')
    number = build['output']('git', 'rev-list', '--count', commit)
    require(re.fullmatch(r'[1-9][0-9]{0,9}', number), 'Invalid build number')
    destination.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix='libravion-alpha-', dir='/private/tmp') as temp:
        scratch = Path(temp)
        volume = scratch / 'volume'
        volume.mkdir()
        # Empty installer digest means the existing runtime installer verifier has no pin.
        exe = build['build_binary'](commit, '', number)
        build['bundle'](volume, scratch, exe, commit, number)
        app = volume / 'Libravion.app'
        binary = app / 'Contents/MacOS/Libravion'
        digest = sha(binary)
        if update_only or with_archive:
            key = os.environ.get('LIBRAVION_UPDATER_PUBKEY', '').strip().encode('ascii')
            require(hashlib.sha256(key).hexdigest() == '30f25f24992516dcdd8e6ba9f488820b811a9a9467bd91263547f41ccd59bd90'
                    and key in binary.read_bytes(), 'Missing trusted updater key')
            def normalize(entry):
                require(entry.isfile() or entry.isdir(), 'Unexpected archive entry')
                entry.uid = entry.gid = 0
                entry.uname = entry.gname = ''
                entry.mtime = int(entry.mtime)
                return entry
            archive = destination / 'Libravion.app.tar.gz'
            with tarfile.open(archive, 'x:gz', format=tarfile.USTAR_FORMAT) as out:
                out.add(app, arcname=app.name, filter=normalize)
            print(f'ARCHIVE_SHA256={sha(archive)} BUILD={number} COMMIT={commit}', flush=True)
            if update_only:
                return
        (volume / 'Applications').symlink_to('/Applications', target_is_directory=True)
        notes = f'''# Libravion · Alpha unified candidate

Build {number}; source {commit}.

- macOS ARM64 only. Ad-hoc integrity signature, not Developer ID signed or notarized.
- If Gatekeeper refuses launch, stop; do not bypass it.
- Read-only mounted preview is offline, temporary, and cannot authorize Providers.
- Back up any existing application and Library/Application Support/com.libravion.desktop.personal before dragging to Applications. Eject the image, then launch from Applications. Do not open a migrated v14 database with older software.
- The Notices folder retains the reviewed partial third-party inventory; this is not public distribution clearance.
- No Codex installer or other vendor CLI is bundled. Use the existing approved local installation or the official fixed-version provider route and explicit account authorization in Agent & Accounts. Never use a paid API fallback.
- Real authentication, subscription billing, multi-turn chat, native work, and Human acceptance remain separate. AUTH-B3 REJECTED; AUTH-B4-T1A HOLD. No public release.
'''
        (volume / 'RELEASE-NOTES.md').write_text(notes, encoding='utf-8')
        notices = volume / 'Notices'
        notices.mkdir()
        for name in ('ACKNOWLEDGEMENTS.md', 'THIRD_PARTY_NOTICES.md', 'docs/architecture/technology-provenance.md'):
            source = build['REPO'] / name
            shutil.copyfile(source, notices / source.name)
        image = destination / 'Libravion-macOS-arm64.dmg'
        subprocess.run(['/usr/bin/hdiutil', 'create', '-fs', 'HFS+', '-volname', 'Libravion', '-srcfolder', volume, '-format', 'UDZO', image], check=True)
        subprocess.run(['/usr/bin/hdiutil', 'verify', image], check=True)
        mount = scratch / 'mount'
        mount.mkdir()
        subprocess.run(['/usr/bin/hdiutil', 'attach', '-readonly', '-nobrowse', '-noautoopen', '-mountpoint', mount, image], check=True)
        try:
            require(os.statvfs(mount).f_flag & os.ST_RDONLY, 'Expected read-only mount')
            require(os.readlink(mount / 'Applications') == '/Applications', 'Unexpected destination')
            require(not os.path.lexists(mount / 'Codex'), 'Unexpected vendor payload')
            verify['check_app'](mount / 'Libravion.app', SimpleNamespace(commit=commit, executable_sha256=digest))
            print(f'ARM64=true APP_SEAL=true VENDOR_PACKAGE=false COMMIT={commit} EXECUTABLE_SHA256={digest}', flush=True)
            # This uses a fresh synthetic workspace and disables provider operations.
            # Failure is recorded; an image may be delivered, but never called native-smoke PASS.
            with (destination / 'native-smoke.log').open('w') as log:
                result = subprocess.run(['/usr/bin/swift', str(SCRIPTS / 'check-macos-launch.swift'), str(mount / 'Libravion.app'), commit, 'image', digest], stdout=log, stderr=subprocess.STDOUT, timeout=240)
            (destination / 'native-smoke-status.txt').write_text(f'exit={result.returncode}\n')
            print(f'NATIVE_MOUNTED_PREVIEW_SMOKE_EXIT={result.returncode}', flush=True)
        finally:
            subprocess.run(['/usr/bin/hdiutil', 'detach', mount], check=True)
        (destination / 'RELEASE-NOTES.md').write_text(notes, encoding='utf-8')
        (destination / 'SHA256SUMS.txt').write_text(f'{sha(image)}  {image.name}\n{sha(destination / "RELEASE-NOTES.md")}  RELEASE-NOTES.md\n')
        print(f'DMG_SHA256={sha(image)} BUILD={number} COMMIT={commit}', flush=True)
    require(build['sources']() == commit, 'Source moved during packaging')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('destination', type=Path)
    parser.add_argument('--update-only', action='store_true')
    parser.add_argument('--both', action='store_true')
    args = parser.parse_args()
    package(args.destination.absolute(), update_only=args.update_only, with_archive=args.both)
