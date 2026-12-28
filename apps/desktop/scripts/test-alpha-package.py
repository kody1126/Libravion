"""Portable packaging configuration checks; no actual AppKit launch."""
import runpy
from pathlib import Path
import unittest

SCRIPTS = Path(__file__).resolve().parent

class PackageConfig(unittest.TestCase):
    def test_mac_icon_uses_native_bundle_configuration(self):
        packaging = runpy.run_path(str(SCRIPTS / 'build-macos-release.py'))
        self.assertEqual(packaging['mac_icon_source']().name, 'icon-macos.png')
        self.assertTrue(packaging['mac_icon_source']().is_file())

if __name__ == '__main__':
    unittest.main()
