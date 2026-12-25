"""Synchronize the private source tree. All manifest paths are repository-relative."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile
from threading import Lock

from source_store import SourceStore


LOCK = "game/assets.lock.json"
STATE = "game/.source-assets.json"
PENDING = "game/.source-assets-pending.json"
CACHE = Path.home() / ".cache/trace7/sources-v1"
MAX_SIZE = 64 * 1024 * 1024
TREES = {
    "game/public/translations": {".webp"},
    "game/public/historical-hd": {".webp"},
    "game/public/heist-art": {".webp", ".svg"},
    "game/public/home-art": {".webp"},
    "game/public/playmats": {".webp"},
    "game/public/portraits": {".webp"},
    "game/data/faceArchive": {".br", ".json", ".webp"},
    "game/data/languages": {".json"},
    "game/data/printCorrections": {".png"},
    "game/data/printFlavor": {".json"},
    "game/data/rebootTranslations": {".json"},
    "library": {".json", ".gz", ".pdf", ".html", ".txt", ".md", ".jpg", ".png", ".webp"},
    "reference": {".json"},
}
DATA = """
    cards historicalCards rebootCards historicalRulings rulingUpdates copyCaptions
    historicalCaptions rebootCaptions reprintSources gameTitles printedTitles translations
    zhHansAliases historicalPaper reprintPaper reprintEmblems rebootGuides rebootPreconstructed
    eternalSparring historicalStandard worlds originalDecks
""".split()
SINGLE = {f"game/data/{name}.json" for name in DATA} | {
    f"game/design/second-shift-{name}.mp3" for name in ("quiet-opening", "realtime-quiet", "switch")
}
PUBLIC = re.compile(r"game/public/(?:[^/]+\.jpg|(?:back|cel)-[^/]+\.webp|voice/(?:r1-[0-9a-f]{8}|silence)\.mp3)")


def is_source(name):
    if name in SINGLE or PUBLIC.fullmatch(name):
        return True
    if name.endswith("/README.md"):
        return False
    return any(name.startswith(root + "/") and Path(name).suffix in extensions
               for root, extensions in TREES.items())


def check_tracked(repo):
    env = os.environ.copy()
    env.pop("TRACE7_SOURCE_R2", None)
    tracked = subprocess.check_output(["git", "ls-files", "-z"], cwd=repo, env=env)
    for name in tracked.decode().split("\0"):
        if is_source(name):
            raise ValueError(f"Source asset is still tracked by Git: {name}")


def check_names(names):
    folded = {name.lower() for name in names}
    if len(folded) != len(names) or any(
            parent.as_posix() in folded for name in folded for parent in Path(name).parents):
        raise ValueError("Case or directory conflict between source paths.")


def validate(files):
    if not isinstance(files, dict) or not files:
        raise ValueError("Empty or malformed source manifest.")
    check_names(files)
    sizes = {}
    for name, record in files.items():
        if (not is_source(name)
                or not re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9._-]*(/[a-zA-Z0-9_-][a-zA-Z0-9._-]*)*", name)
                or any(part.endswith(".") for part in name.split("/"))
                or not isinstance(record, dict) or record.keys() != {"size", "sha256"}
                or type(record["size"]) is not int or not 0 <= record["size"] <= MAX_SIZE
                or not isinstance(record["sha256"], str) or not re.fullmatch("[0-9a-f]{64}", record["sha256"])):
            raise ValueError(f"Invalid source entry: {name}")
        if sizes.setdefault(record["sha256"], record["size"]) != record["size"]:
            raise ValueError(f"Conflicting sizes for the same object: {name}")
    return files


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Duplicate source manifest key.")
    return result


def read_lock(repo, path=LOCK):
    manifest = json.loads((repo / path).read_bytes(), object_pairs_hook=unique)
    if (not isinstance(manifest, dict) or manifest.keys() != {"files", "version"}
            or type(manifest["version"]) is not int or manifest["version"] != 1):
        raise ValueError("Unsupported source manifest version.")
    return validate(manifest["files"])


def encode(files):
    # One path per line keeps updates reviewable and mergeable.
    entries = [f"    {json.dumps(name)}: {json.dumps(record, sort_keys=True)}" for name, record in sorted(files.items())]
    return ('{\n  "version": 1,\n  "files": {\n' + ",\n".join(entries) + "\n  }\n}\n").encode()


def fingerprint(data):
    return {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def regular(path, directory=False):
    try:
        info = path.lstat()
    except FileNotFoundError:
        return False
    if (getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
            or not (stat.S_ISDIR if directory else stat.S_ISREG)(info.st_mode)):
        raise ValueError(f"Refusing link or unexpected file type: {path}")
    return True


def check_parents(root, names):
    parents = {parent for name in names for parent in Path(name).parents if parent != Path(".")}
    for parent in sorted(parents):
        regular(root / parent, directory=True)


def current(path):
    if regular(path):
        if path.stat().st_size > MAX_SIZE:
            raise ValueError(f"Oversize source: {path}")
        return fingerprint(path.read_bytes())
    return None


def scan(repo, names):
    # Overlap disk reads without retaining any source bytes in completed jobs.
    with ThreadPoolExecutor(max_workers=12) as pool:
        return dict(zip(names, pool.map(lambda name: current(repo / name), names)))


def atomic(path, data, *, checkout=False, before=None, container=False):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        tmp = Path(out.name)
        try:
            out.write(data)
            out.close()
            if container and os.name == "posix":
                # Docker COPY preserves these permissions for the non-root runtime.
                tmp.chmod(0o644)
            if checkout and current(path) != before:
                raise ValueError(f"Source changed during sync: {path}")
            os.replace(tmp, path)
        finally:
            tmp.unlink(missing_ok=True)


def discover(repo):
    names = set()
    for prefix in (*TREES, "game/public/voice", "game/public"):
        root = repo / prefix
        if not regular(root, directory=True):
            continue
        paths = root.iterdir() if prefix == "game/public" else root.rglob("*")
        for file in paths:
            name = file.relative_to(repo).as_posix()
            if is_source(name) and regular(file):
                names.add(name)
    names.update(name for name in SINGLE if regular(repo / name))
    check_parents(repo, names)
    return names


def verify(repo):
    files = read_lock(repo)
    extra = discover(repo) - files.keys()
    if extra:
        raise ValueError(f"Unpublished source: {min(extra)}")
    check_parents(repo, files)
    observed = scan(repo, files)
    for name, record in files.items():
        if observed[name] != record:
            raise ValueError(f"Missing or modified source: {name}")
    print(f"Verified {len(files):,} source files.")


def parallel(fn, items):
    with ThreadPoolExecutor(max_workers=24) as pool:
        try:
            for index, _ in enumerate(pool.map(fn, items), 1):
                if index % 1000 == 0:
                    print(f"Verified {index:,} of {len(items):,} objects", flush=True)
        except BaseException:
            pool.shutdown(wait=True, cancel_futures=True)
            raise


def save_cached(cache, record, data):
    if fingerprint(data) != record:
        raise ValueError("Source changed before caching.")
    atomic(cache / record["sha256"], data)


def publish(repo, remove=False):
    previous = read_lock(repo) if regular(repo / LOCK) else {}
    if regular(repo / PENDING) or (regular(repo / STATE) and read_lock(repo, STATE) != previous):
        raise ValueError("The source lock changed. Run ./assets sync before publishing.")
    names = discover(repo)
    missing = previous.keys() - names
    if missing and not remove:
        raise ValueError(f"{len(missing)} missing sources including {min(missing)}. "
                         "Sync to restore or use publish --remove-missing for intentional removals.")
    files = validate(scan(repo, names))
    check_names(previous.keys() | files.keys())
    known = {r["sha256"] for r in previous.values()}
    uploads = {r["sha256"]: name for name, r in files.items() if r["sha256"] not in known}
    if uploads:
        store = SourceStore()
        CACHE.mkdir(mode=0o700, parents=True, exist_ok=True)
        regular(CACHE, directory=True)

        def upload(name):
            data = (repo / name).read_bytes()
            store.publish(files[name], data)
            save_cached(CACHE, files[name], data)

        parallel(upload, list(uploads.values()))
    if (regular(repo / LOCK) and read_lock(repo) != previous) or (previous and not regular(repo / LOCK)):
        raise ValueError("The source lock changed during publication.")
    raw = encode(files)
    atomic(repo / LOCK, raw)
    atomic(repo / STATE, raw)
    print(f"Published {len(uploads):,} objects. Pinned {len(files):,} files in {LOCK}.")


def sync(repo, cache=None, paths=None):
    files = read_lock(repo)
    previous = {}
    pending = {}
    if paths is None:
        if regular(repo / STATE):
            previous = read_lock(repo, STATE)
        if regular(repo / PENDING):
            pending = read_lock(repo, PENDING)
        cache = cache or CACHE
    else:
        files = {name: files[name] for name in paths}
    names = files.keys() | previous.keys() | pending.keys()
    check_names(names)
    check_parents(repo, names)
    if cache:
        cache.mkdir(mode=0o700, parents=True, exist_ok=True)
        regular(cache, directory=True)
    wanted = {}
    removed = []
    installed = {}
    for name, before in scan(repo, names).items():
        if before is not None:
            installed[name] = before
        if before == files.get(name):
            if paths is None and before and not regular(cache / before["sha256"]):
                save_cached(cache, before, (repo / name).read_bytes())
            continue
        if before is not None and before not in (previous.get(name), pending.get(name)):
            raise ValueError(f"Refusing to overwrite unpublished edits: {name}")
        if name in files:
            wanted.setdefault(files[name]["sha256"], []).append((name, before))
        else:
            removed.append((name, before))

    # Defer even loading credentials until a verified cache miss.
    guard = Lock()
    store = None
    fetched = 0
    downloaded = reused = reused_bytes = 0

    def install(digest, data):
        if fingerprint(data) != files[wanted[digest][0][0]]:
            raise ValueError(f"Invalid source object: {digest}")
        for name, before in wanted[digest]:
            atomic(repo / name, data, checkout=True, before=before, container=paths is not None)

    def restore(digest):
        nonlocal store, fetched, downloaded, reused, reused_bytes
        group = wanted[digest]
        record = files[group[0][0]]
        obj = cache / digest if cache else None
        data = None
        try:
            if obj and regular(obj) and obj.stat().st_size == record["size"]:
                with obj.open("rb") as handle:
                    data = handle.read(record["size"] + 1)
        except (OSError, ValueError):
            if paths is None:
                raise
            obj = None
        if data is not None and fingerprint(data) == record:
            with guard:
                reused += 1
                reused_bytes += len(data)
        else:
            with guard:
                if store is None:
                    store = SourceStore()
                fetched += 1
                downloaded += record["size"]
            data = store.get(record)
            if obj:
                try:
                    save_cached(cache, record, data)
                except OSError:
                    # CI can install verified bytes directly even on a full volume.
                    if paths is None:
                        raise
        if paths is not None:
            install(digest, data)

    parallel(restore, list(wanted))
    if paths is not None:
        print(f"Source cache reused {reused:,} objects ({reused_bytes:,} bytes), "
              f"fetched {fetched:,} ({downloaded:,} bytes).")
        return fetched

    # Stage every download before touching a developer's files. If a local
    # write is interrupted, either generation can be recognized on retry.
    if read_lock(repo) != files:
        raise ValueError("The source lock changed during sync.")
    if pending and installed:
        atomic(repo / STATE, encode(installed))
    raw = encode(files)
    atomic(repo / PENDING, raw)
    parallel(lambda digest: install(digest, (cache / digest).read_bytes()), list(wanted))
    for name, before in removed:
        if current(repo / name) != before:
            raise ValueError(f"Source changed during sync: {name}")
        (repo / name).unlink()
    os.replace(repo / PENDING, repo / STATE)
    print(f"Restored {len(wanted):,} objects ({fetched:,} downloaded). Removed {len(removed):,} old files.")
    return fetched


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("sync").add_argument("--if-changed", action="store_true")
    commands.add_parser("verify")
    commands.add_parser("publish").add_argument("--remove-missing", action="store_true")
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[2]
    if args.command == "publish":
        publish(repo, args.remove_missing)
    elif args.command == "verify":
        verify(repo)
    elif (not args.if_changed or regular(repo / PENDING) or not regular(repo / STATE)
          or (repo / STATE).read_bytes() != (repo / LOCK).read_bytes()):
        sync(repo)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError) as error:
        sys.exit(f"assets: {error}")
