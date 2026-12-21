"""Materialize only the media omitted from the release runner's sparse checkout."""

import hashlib
import os
from pathlib import Path
import re
import stat
import subprocess
import tempfile
import time

from check_release_notes import source_env


MEDIA = ("game/public/translations", "game/public/historical-hd", "game/public/voice",
         "game/public/heist-art", "game/data/faceArchive", "library/art/objects")
MAX_CACHED_BYTES = 16 * 1024**2


def sources(repo, sha):
    if (not re.fullmatch("[0-9a-f]{40}", sha)
            or subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo).decode().strip() != sha):
        raise ValueError("Unexpected media checkout revision.")
    tree = subprocess.check_output(["git", "ls-tree", "-rz", sha, "--", *MEDIA], cwd=repo)
    paths = {}
    for entry in tree.split(b"\0")[:-1]:
        meta, name = entry.decode().split("\t", 1)
        mode, kind, oid = meta.split()
        if (mode != "100644" or kind != "blob" or not re.fullmatch("[0-9a-f]{40}", oid)
                or not name.startswith(tuple(d + "/" for d in MEDIA)) or ".." in Path(name).parts):
            raise ValueError("Invalid source in media tree.")
        paths.setdefault(oid, []).append(repo / name)
    return paths


def verified(data, oid):
    # Git hashes the type and decimal length along with the exact file bytes.
    digest = hashlib.sha1(f"blob {len(data)}\0".encode())
    digest.update(data)
    return digest.hexdigest() == oid


def cache_files(cache, wanted):
    # This private volume is disposable. Never follow links or prune unrelated files.
    try:
        if not cache or not cache.is_absolute() or cache.is_symlink() or not cache.is_dir():
            return {}
        root = cache / "v1"
        if root.is_symlink():
            return {}
        root.mkdir(exist_ok=True)
    except OSError:
        return {}
    files = {}
    for prefix in {oid[:2] for oid in wanted}:
        try:
            shard = root / prefix
            if shard.is_symlink():
                continue
            shard.mkdir(exist_ok=True)
            files[prefix] = shard
            for file in shard.iterdir():
                if (re.fullmatch("[0-9a-f]{38}", file.name) and prefix + file.name not in wanted
                        and not file.is_symlink() and file.is_file()):
                    file.unlink()
        except OSError:
            continue
    return {oid: files[oid[:2]] / oid[2:] for oid in wanted if oid[:2] in files}


def cached(file, oid):
    if not file:
        return None
    try:
        info = file.lstat()
        if stat.S_ISREG(info.st_mode) and info.st_size <= MAX_CACHED_BYTES:
            with file.open("rb") as handle:
                data = handle.read(info.st_size + 1)
            if len(data) == info.st_size and verified(data, oid):
                return data
    except OSError:
        pass
    return None


def save(file, data):
    if not file or len(data) > MAX_CACHED_BYTES:
        return False
    try:
        tmp = tempfile.NamedTemporaryFile(dir=file.parent, delete=False)
        try:
            with tmp:
                tmp.write(data)
            os.replace(tmp.name, file)
        finally:
            Path(tmp.name).unlink(missing_ok=True)
        return True
    except OSError:
        return False


def fetch(repo, missing, token):
    if token:
        origin = subprocess.check_output(["git", "remote", "get-url", "origin"], cwd=repo).decode().strip().lower()
        if origin not in ("https://github.com/penguintoast/trace-seven", "https://github.com/penguintoast/trace-seven.git"):
            raise ValueError("Unexpected media source remote.")
    # Request reachable blobs together, never a network round trip per file.
    request = ("\n".join(missing) + "\n").encode()
    subprocess.run(["git", "-c", "fetch.negotiationAlgorithm=noop", "fetch", "--no-tags",
                    "--no-write-fetch-head", "--stdin", "origin"], cwd=repo, env=source_env(token),
                   input=request, check=True, timeout=900)
    # A file for stdin avoids blocking a full pipe while streaming the output.
    with tempfile.TemporaryFile() as ids:
        ids.write(request)
        ids.seek(0)
        with subprocess.Popen(["git", "cat-file", "--batch"], cwd=repo, stdin=ids, stdout=subprocess.PIPE) as git:
            for oid in missing:
                actual, kind, size = git.stdout.readline().decode().split()
                if actual != oid or kind != "blob":
                    raise ValueError("Incorrect media object returned by Git.")
                data = git.stdout.read(int(size))
                if git.stdout.read(1) != b"\n" or not verified(data, oid):
                    raise ValueError("Invalid Git media bytes.")
                yield oid, data
            if git.wait():
                raise ValueError("Failed to read Git media objects.")


def install(paths, data):
    for path in paths:
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as handle:
            handle.write(data)


def checkout(repo, sha, cache, token=None):
    start = time.monotonic()
    paths = sources(repo, sha)
    files = cache_files(cache, paths)
    missing = []
    reused = fetched = saved = 0
    for oid, targets in paths.items():
        data = cached(files.get(oid), oid)
        if data is None:
            missing.append(oid)
        else:
            install(targets, data)
            reused += len(data)
    if missing:
        for oid, data in fetch(repo, missing, token):
            install(paths[oid], data)
            fetched += len(data)
            saved += save(files.get(oid), data)
    print(f"Media {sha[:12]}: reused {len(paths) - len(missing)} blobs ({reused:,} bytes), "
          f"fetched {len(missing)} ({fetched:,} bytes), cached {saved} in {time.monotonic() - start:.1f}s.")
    return len(missing)


if __name__ == "__main__":
    token = os.environ.pop("GH_RELEASE_SOURCE_TOKEN")
    directory = os.environ.get("TRACE7_MEDIA_CACHE")
    checkout(Path.cwd(), os.environ["GITHUB_SHA"], Path(directory) if directory else None, token)
