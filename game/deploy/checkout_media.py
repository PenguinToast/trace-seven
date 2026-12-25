"""Restore pinned inputs for CI and identify the handoff's file-backed routes."""

import hashlib
import os
from pathlib import Path
import re
import subprocess
import time

import source_assets
from source_assets import LOCK


def git(repo, *args):
    env = os.environ.copy()
    env.pop("TRACE7_SOURCE_R2", None)
    return subprocess.check_output(["git", *args], cwd=repo, env=env)


def check_revision(repo, sha):
    lock = repo / LOCK
    if (not re.fullmatch("[0-9a-f]{40}", sha)
            or git(repo, "rev-parse", "HEAD").decode().strip() != sha
            or git(repo, "remote", "get-url", "origin").decode().strip().lower() not in (
                "https://github.com/penguintoast/trace-seven",
                "https://github.com/penguintoast/trace-seven.git")
            or lock.is_symlink() or not lock.is_file()
            or lock.read_bytes() != git(repo, "cat-file", "blob", f"{sha}:{LOCK}")):
        raise ValueError("Media sources do not match the expected release commit.")


def runner_cache(volume, files):
    """Use only this version's raw object directory on the optional runner volume."""
    if not volume or not volume.is_absolute():
        return None
    try:
        if not source_assets.regular(volume, directory=True):
            return None
        cache = volume / "sources-v1"
        cache.mkdir(mode=0o700, exist_ok=True)
        source_assets.regular(cache, directory=True)
        keep = {record["sha256"] for record in files.values()}
        # Bound this disposable copy to one release. Older pins remain in R2.
        for entry in cache.iterdir():
            if (entry.name not in keep and re.fullmatch("[0-9a-f]{64}", entry.name)
                    and not entry.is_symlink() and entry.is_file()):
                entry.unlink()
        return cache
    except (OSError, ValueError):
        print("Runner media cache unavailable. Using the source bucket.")
        return None


def checkout(repo, sha, temporary, volume=None):
    start = time.monotonic()
    check_revision(repo, sha)
    source_assets.check_tracked(repo)
    files = source_assets.read_lock(repo)
    cache = runner_cache(volume, files)
    fetched = source_assets.sync(repo, cache=cache, paths=set(files))
    source_assets.verify(repo)

    # Preserve the handoff format. A directly served file must be pinned by
    # either Git (e.g. fonts) or the source lock. Generated faces use neither.
    tracked = git(repo, "ls-files", "-z", "--", "game/public")
    pinned = (name for name in files if name.startswith(("game/public/", "library/art/objects/")))
    (temporary / "tracked-paths").write_bytes(tracked + b"".join(p.encode() + b"\0" for p in pinned))
    digest = hashlib.sha256((repo / LOCK).read_bytes()).hexdigest()
    print(f"Verified {len(files)} sources for {sha[:12]} in {time.monotonic() - start:.1f}s "
          f"({fetched} objects fetched). {LOCK} SHA-256 {digest}")


if __name__ == "__main__":
    volume = os.environ.get("TRACE7_MEDIA_CACHE")
    checkout(Path.cwd(), os.environ["GITHUB_SHA"], Path(os.environ["RUNNER_TEMP"]),
             Path(volume) if volume else None)
