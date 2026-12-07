#!/usr/bin/env python3
"""Exercise app-set persistence with a fake loader and no calculator."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class InstallerTest(unittest.TestCase):
    def test_merge_replace_and_failed_transfer(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / "state/numworks/default/apps.json"
            trace = root / "sent.json"
            loader = root / "nwlink"
            loader.write_text(f"#!{sys.executable}\n" + """
from pathlib import Path
import json, os, sys
command, *args = sys.argv[1:]
if command == "nwa-name":
    print(Path(args[0]).read_text().splitlines()[0])
elif command == "nwa-bin":
    if "broken-link" not in Path(args[0]).read_text():
        Path(args[1]).write_bytes(b"linked")
elif command == "install-nwa":
    if os.environ.get("FAIL_INSTALL"):
        sys.exit(4)
    Path(os.environ["TRACE"]).write_text(json.dumps([Path(p).read_text() for p in args]))
else:
    sys.exit(88)
""")
            loader.chmod(0o700)
            env = dict(os.environ, PATH=f"{root}:{os.environ['PATH']}",
                       XDG_STATE_HOME=str(root / "state"), TRACE=str(trace),
                       NUMWORKS_BASH=shutil.which("bash"),
                       NUMWORKS_PROFILE="default")
            def call(*args, ok=True, **kwargs):
                r = subprocess.run(
                    [env["NUMWORKS_BASH"], "-c",
                     'numworks_doctor() { :; }; export -f numworks_doctor; exec "$@"', "test",
                     sys.executable, str(Path(__file__).with_name("app-set.py")), *map(str, args)],
                    env=env | kwargs, text=True, capture_output=True,
                )
                self.assertEqual(r.returncode == 0, ok, r.stdout + r.stderr)
                return r.stdout + r.stderr

            a = root / "first app.nwa"
            a.write_text("Algebra II\nold")
            b = root / "second app.nwa"
            b.write_text("Ag Banking\nkeep")
            self.assertIn("No local app set", call(a, ok=False))
            self.assertIn("Dry run", call("--dry-run", "--replace-set", a, b))
            self.assertFalse(trace.exists())
            self.assertFalse(manifest.exists())
            self.assertIn("requires a terminal", call("--confirm", a, ok=False))
            self.assertFalse(trace.exists())
            self.assertFalse(manifest.exists())
            call("--replace-set", a, b)
            self.assertEqual(list(json.loads(manifest.read_text())), ["Algebra II", "Ag Banking"])

            b.unlink()
            a.write_text("Algebra II\nnew")
            call(a)
            self.assertEqual(json.loads(trace.read_text()), ["Algebra II\nnew", "Ag Banking\nkeep"])
            self.assertIn("Ag Banking", call("--list"))
            self.assertNotIn("Ag Banking", call("--list", NUMWORKS_PROFILE="other"))
            before = manifest.read_bytes()
            a.write_text("Algebra II\nbroken-link")
            self.assertIn("No apps were sent", call(a, ok=False))
            a.write_text("Algebra II\nthird")
            call(a, ok=False, FAIL_INSTALL="1")
            self.assertEqual(manifest.read_bytes(), before)
            self.assertIn("same launcher name", call(a, a, ok=False))


if __name__ == "__main__":
    unittest.main()
