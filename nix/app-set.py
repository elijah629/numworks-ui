#!/usr/bin/env python3
"""Manage a local, ordered copy of the external-app set sent with nwlink."""
import argparse
import contextlib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as blob:
        for block in iter(lambda: blob.read(65536), b""):
            sha.update(block)
    return sha.hexdigest()


def load_set(root):
    manifest = root / "apps.json"
    if not manifest.exists():
        return None
    entries = json.loads(manifest.read_text())
    if not isinstance(entries, dict) or not entries:
        raise ValueError("The local app list is invalid. Restore it or use --replace-set.")
    prepared = {}
    for name, sha in entries.items():
        if not isinstance(name, str) or not re.fullmatch("[0-9a-f]{64}", sha):
            raise ValueError("Invalid local app metadata.")
        path = root / "files" / f"{sha}.nwa"
        if not path.is_file() or digest(path) != sha:
            raise ValueError(f"Saved app is missing or damaged: {name}. No upload performed.")
        prepared[name] = path
    return prepared


def invoke(*args, **kwargs):
    return subprocess.run(["nwlink", *map(str, args)], check=True, **kwargs)


def staged_app(raw, scratch, index):
    path = Path(raw)
    if path.suffix != ".nwa" or not path.is_file():
        raise ValueError(f"Not an NWA file: {raw}")
    copy = scratch / f"input-{index}.nwa"
    shutil.copyfile(path, copy)
    name = invoke("nwa-name", copy, capture_output=True, text=True).stdout.strip()
    if not name or not name.isprintable():
        raise ValueError(f"No valid launcher name in {raw}")
    return name, copy


def show(apps, title):
    print(f"{title} ({len(apps)}):", flush=True)
    for name in apps:
        print(f"  {name}", flush=True)


def validate_links(apps, scratch):
    output = scratch / "linked.bin"
    for name, path in apps.items():
        output.unlink(missing_ok=True)
        invoke("nwa-bin", path, output)
        if not output.is_file() or output.stat().st_size == 0:
            raise ValueError(f"Could not link {name}. No apps were sent.")


def save_set(root, apps):
    files = root / "files"
    files.mkdir(exist_ok=True)
    entries = {}
    for name, path in apps.items():
        sha = digest(path)
        destination = files / f"{sha}.nwa"
        if not destination.exists() or digest(destination) != sha:
            with tempfile.NamedTemporaryFile(dir=files, delete=False) as blob:
                temp = Path(blob.name)
            try:
                shutil.copyfile(path, temp)
                temp.replace(destination)
            finally:
                temp.unlink(missing_ok=True)
        entries[name] = sha

    with tempfile.NamedTemporaryFile(mode="w", dir=root, delete=False) as manifest:
        json.dump(entries, manifest, ensure_ascii=False, indent=2)
        manifest.write("\n")
        manifest.flush()
        os.fsync(manifest.fileno())
    Path(manifest.name).replace(root / "apps.json")


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--list", action="store_true")
    modes.add_argument("--dry-run", action="store_true")
    parser.add_argument("--replace-set", action="store_true")
    parser.add_argument("--confirm", action="store_true",
                        help="Require terminal confirmation of the validated full set.")
    parser.add_argument("apps", nargs="*")
    args = parser.parse_args()

    profile = os.environ.get("NUMWORKS_PROFILE", "default")
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]{0,63}", profile):
        raise ValueError("NUMWORKS_PROFILE must contain 1–64 letters, digits, dashes, or underscores.")
    xdg = os.environ.get("XDG_STATE_HOME")
    state = Path(xdg) if xdg and Path(xdg).is_absolute() else Path.home() / ".local/state"
    root = state / "numworks" / profile

    with contextlib.ExitStack() as stack:
        if not (args.list or args.dry_run):
            root.mkdir(mode=0o700, parents=True, exist_ok=True)
            lock = stack.enter_context((root / "install.lock").open("a"))
            fcntl.flock(lock.fileno(), fcntl.LOCK_EX)
        saved = None if args.replace_set else load_set(root)
        if args.list:
            if args.apps or args.replace_set or args.confirm:
                parser.error("--list does not take app files or install options")
            if saved is None:
                print(f"No app set has been recorded for {profile!r}.")
            else:
                show(saved, f"Last set sent from this computer ({profile})")
            return
        if not args.apps:
            parser.error("an NWA app is required")
        if saved is None and not (args.dry_run or args.replace_set or args.confirm):
            raise ValueError("No local app set is known. First use --replace-set --dry-run -- "
                             "other-app.nwa ... to list every app you want to keep, "
                             "then run again without --dry-run when ready.")
        scratch = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="numworks-install-")))
        incoming = {}
        for index, arg in enumerate(args.apps):
            name, path = staged_app(arg, scratch, index)
            if name in incoming:
                raise ValueError(f"Two input files use the same launcher name: {name}")
            incoming[name] = path

        apps = dict(saved or {})
        apps.update(incoming)
        show(apps, f"Planned external app set ({profile})")
        if saved is None:
            if args.replace_set:
                print("Replacement mode: only the listed apps will remain.", flush=True)
            elif args.confirm:
                print("No saved set on this computer. Installing this list removes any external apps not shown above.", flush=True)
            else:
                print("No local baseline. A noninteractive first install requires --replace-set.", flush=True)
        else:
            print("Unselected apps from the saved set are kept. Apps installed elsewhere are not detected.", flush=True)
        validate_links(apps, scratch)
        if args.dry_run:
            print("Dry run: no USB access or saved-list changes.")
            return
        if args.confirm:
            if not (sys.stdin.isatty() and sys.stderr.isatty()):
                raise ValueError("Interactive confirmation requires a terminal. No apps were sent.")
            decision = subprocess.run(
                ["gum", "confirm", "--default=false", "--affirmative", "Install", "--negative",
                 "Cancel", f"Send this full set of {len(apps)} app(s) to the calculator?"],
                check=False,
            )
            if decision.returncode in {1, 130, -2}:
                print("Cancelled. No apps were sent.", flush=True)
                return
            decision.check_returncode()
        print("Sending this full set. Apps added outside this tool are not automatically included.", flush=True)
        subprocess.run([os.environ["NUMWORKS_BASH"], "-c", "numworks_doctor"], check=True)
        invoke("install-nwa", *apps.values())
        save_set(root, apps)
        print(f"Saved the requested set for {profile!r} after nwlink returned successfully.")


if __name__ == "__main__":
    try:
        run()
    except (OSError, TypeError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"NumWorks install: {error}")
