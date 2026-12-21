"""Check the proposed catalog against the append-only history on main."""

import base64
import json
import os
from pathlib import Path
import re
import subprocess


CATALOG = Path("game/server/releaseNotes.json")


def catalog(data):
    entries = json.loads(data)
    if not isinstance(entries, list) or not entries:
        raise ValueError("Expected a nonempty list of release notes.")
    seen = set()
    for i, entry in enumerate(entries, 1):
        if not isinstance(entry, dict) or set(entry) - {"supersedes"} != {"id", "title", "changes"}:
            raise ValueError(f"Entry {i} must contain id, title and changes, with an optional supersedes field.")
        key, changes = entry["id"], entry["changes"]
        if not isinstance(key, str) or not re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", key) or key in seen:
            raise ValueError(f"Invalid or duplicate release note ID at entry {i}: {key!r}.")
        if "supersedes" in entry:
            targets = entry["supersedes"]
            if isinstance(targets, str):
                targets = [targets]
            if (not isinstance(targets, list) or not targets
                    or any(not isinstance(target, str) or target not in seen for target in targets)
                    or len(set(targets)) != len(targets)):
                raise ValueError(f"Entry {key} must supersede one or more distinct earlier catalog IDs.")
        seen.add(key)
        if (not isinstance(changes, list) or not changes
                or any(not isinstance(s, str) or not s.strip() for s in [entry["title"], *changes])):
            raise ValueError(f"Expected a title and at least one nonempty bullet for {key}.")
    return entries


def source_env(token):
    env = os.environ.copy()
    if token:
        auth = base64.b64encode(("x-access-token:" + token).encode()).decode()
        n = int(env.get("GIT_CONFIG_COUNT", 0))
        env.update({"GIT_CONFIG_COUNT": str(n + 1), f"GIT_CONFIG_KEY_{n}": "http.https://github.com/.extraheader",
                    f"GIT_CONFIG_VALUE_{n}": "AUTHORIZATION: basic " + auth, "GIT_TERMINAL_PROMPT": "0"})

    return env


def history():
    token = os.environ.pop("GH_RELEASE_SOURCE_TOKEN", None)
    env = source_env(token)

    def git(*args, data=None):
        return subprocess.check_output(["git", *args], env=env, input=data)

    # CI checks out a single commit without stored credentials. Fetch its
    # ancestry without file content, then request only the catalog blobs.
    if git("rev-parse", "--is-shallow-repository").strip() == b"true":
        if not token:
            raise ValueError("Release history requires a full checkout.")
        git("fetch", "--unshallow", "--filter=blob:none", "--no-tags", "origin", os.environ["GITHUB_SHA"])
    changes = git("log", "--first-parent", "--reverse", "--raw", "--format=", "--no-abbrev",
                  "--no-renames", "--diff-filter=AM", "HEAD", "--", CATALOG.as_posix())
    blobs = [line.split()[3] for line in changes.splitlines()]
    if token and blobs:
        # A partial clone can have every commit but lack its files. As in
        # Git's lazy fetch, don't advertise those commits as common history
        # or the server can omit the very blobs we requested.
        git("-c", "fetch.negotiationAlgorithm=noop", "fetch", "--no-tags", "--no-write-fetch-head",
            "--stdin", "origin", data=b"\n".join(blobs) + b"\n")
    for blob in blobs:
        yield git("cat-file", "blob", blob)


def check(current, snapshots):
    proposed = catalog(current)
    accepted = []
    for data in snapshots:
        try:
            entries = catalog(data)
        except ValueError:
            continue
        # A bad push cannot become the baseline on retry or prevent a repair.
        if entries[:len(accepted)] == accepted:
            accepted = entries
    for i, entry in enumerate(accepted):
        if i >= len(proposed) or proposed[i] != entry:
            raise ValueError(f"Restore entry {i + 1} ({entry['id']}). Only append new release notes.")


if __name__ == "__main__":
    check(CATALOG.read_bytes(), history())
