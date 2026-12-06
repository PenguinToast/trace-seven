"""Verify the slim image's media in R2 before promoting it to production."""

from concurrent.futures import ThreadPoolExecutor
import base64
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from xml.etree.ElementTree import ParseError

from bundle_image import BundleError, DIGEST, read_static_files
from media_handoff import MAX_MANIFEST, STATIC_MIME, bounded_file, fingerprint, git_path, manifest, read_handoff, verify
from media_store import PRIVATE, PUBLIC, Store
from release_sources import release_digests
from push_release import release_client, run_number


def manifest_key(digest):
    if not DIGEST.fullmatch(digest):
        raise BundleError("Expected a media image index digest.")
    return "static-manifests/" + digest[7:] + ".json"


def ensure_json(store, key, raw):
    store.create(key, raw, "application/json")
    if store.get(key, len(raw)) != raw:
        raise BundleError("An existing media manifest or candidate record differs from this release.")


def register(store, run, attempt, digest, raw):
    ensure_json(store, manifest_key(digest), raw)
    marker = {"version": 1, "run": run, "attempt": attempt, "digest": digest,
              "manifest_sha256": hashlib.sha256(raw).hexdigest()}
    ensure_json(store, f"static-candidates/{run}-{attempt}-{digest[7:]}.json",
                (json.dumps(marker, separators=(",", ":")) + "\n").encode())


def release_assets(handoff, candidate, read=read_static_files):
    media_raw, _, index = read_handoff(handoff)
    embedded, bundles = read(candidate, MAX_MANIFEST)
    if media_raw != embedded:
        raise BundleError("The media handoff differs from the pinned image.")
    entries = json.loads(embedded)["assets"]
    bodies = {}
    for bundle in bundles:
        entries.append({"path": "/" + bundle.name, "sha256": bundle.digest, "size": len(bundle.body)})
        index[bundle.key] = {"git": False, "etag": fingerprint(bundle.body)}
        bodies[bundle.key] = bundle.body
    raw = (json.dumps({"version": 1, "assets": sorted(entries, key=lambda i: i["path"])},
                      separators=(",", ":")) + "\n").encode()
    return raw, manifest(raw, bundles=True), index, bodies


def inspect(store, assets, index, prior_manifests):
    catalog = store.catalog()
    previously_published = set().union(*(manifest(raw, bundles=True) for raw in prior_manifests))
    missing, readbacks = [], []
    for key, item in assets.items():
        if key not in catalog:
            missing.append(key)
        elif catalog[key] != (item["size"], index[key]["etag"]) or key not in previously_published:
            readbacks.append(key)

    def check(key):
        raw = store.get("static/" + key, assets[key]["size"])
        verify(raw, assets[key])
        if fingerprint(raw) != index[key]["etag"]:
            raise BundleError("Unverified media cache validator in the build handoff.")
    with ThreadPoolExecutor(max_workers=12) as pool:
        for _ in pool.map(check, readbacks):
            pass
    print(f"R2 media inventory: {len(assets)-len(missing)} present, {len(readbacks)} full readbacks, {len(missing)} missing.")
    return sorted(missing)


def update(store, controls, raw, assets, index, missing, handoff, repo, run, attempt, candidate, bundles):
    def contents(key):
        item = assets[key]
        if key in bundles:
            local = bundles[key]
        elif index[key]["git"]:
            local = bounded_file(repo, git_path(item), item["size"])
        else:
            local = bounded_file(handoff, "generated/" + key, item["size"])
        verify(local, item)
        if fingerprint(local) != index[key]["etag"]:
            raise BundleError("Media build cache validator differs from the source file.")
        return local

    # Check sources before registering this release. Stream the seed from disk
    # so the first publication does not need to hold the whole catalog in RAM.
    for key in missing:
        contents(key)

    # Register every candidate before its first media PUT, including one that
    # might subsequently be interrupted before release intent. No deletes here.
    register(controls, run, attempt, candidate, raw)
    def upload(key):
        item = assets[key]
        path = "static/" + key
        store.create(path, contents(key), STATIC_MIME[key.rsplit(".", 1)[1]])
        verify(store.get(path, item["size"]), item)

    with ThreadPoolExecutor(max_workers=12) as pool:
        for _ in pool.map(upload, missing):
            pass
    catalog = store.catalog()
    if any(catalog.get(k) != (item["size"], index[k]["etag"]) for k, item in assets.items()):
        raise BundleError("R2 final inventory differs from the release. Kubernetes intent was not changed.")
    print(f"Verified {len(assets)} active media objects; uploaded and SHA-256 checked {len(missing)} "
          f"({sum(assets[k]['size'] for k in missing)} bytes).", flush=True)


def output(name, value):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
        print(f"{name}={value}", file=f)


def checkout_missing(repo, handoff, plan, sha, token):
    # Sparse-checkout uses stdin. A first seed can exceed Linux's size limit for
    # a single Actions input/env string. No checkout creds persist on disk.
    _, assets, index = read_handoff(handoff)
    patterns = sorted({"/" + git_path(assets[k]) for k in plan["missing"] if k in index and index[k]["git"]})
    if not patterns:
        raise BundleError("Empty media checkout plan.")
    if (not re.fullmatch("[a-f0-9]{40}", sha)
            or subprocess.check_output(["git", "-C", repo, "rev-parse", "HEAD"]).decode().strip() != sha
            or subprocess.check_output(["git", "-C", repo, "remote", "get-url", "origin"]).decode().strip().lower()
            not in ("https://github.com/penguintoast/trace-seven", "https://github.com/penguintoast/trace-seven.git")):
        raise BundleError("Media source checkout is not the expected game revision.")
    credential = base64.b64encode(("x-access-token:" + token).encode()).decode()
    n = int(os.environ.get("GIT_CONFIG_COUNT", 0))
    env = {**os.environ, "GIT_CONFIG_COUNT": str(n + 1), f"GIT_CONFIG_KEY_{n}": "http.https://github.com/.extraheader",
           f"GIT_CONFIG_VALUE_{n}": "AUTHORIZATION: basic " + credential, "GIT_TERMINAL_PROMPT": "0"}
    subprocess.run(["git", "-C", repo, "sparse-checkout", "set", "--no-cone", "--stdin"],
                   input=("/game/deploy/\n" + "\n".join(patterns) + "\n").encode(), env=env,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True, timeout=300)
    print(f"Fetched {len(patterns)} media source paths at {sha[:12]}.")


def main(phase):
    tmp = Path(os.environ["RUNNER_TEMP"])
    handoff, planfile = tmp / "media-handoff", tmp / "media-plan.json"
    repo = Path(os.environ["GITHUB_WORKSPACE"])
    if phase == "checkout":
        checkout_missing(repo, handoff, json.loads(planfile.read_text(encoding="utf-8")),
                         os.environ["GITHUB_SHA"], os.environ.pop("GH_MEDIA_SOURCE_TOKEN"))
        return
    run = run_number(os.environ["GITHUB_RUN_NUMBER"])
    attempt = run_number(os.environ["GITHUB_RUN_ATTEMPT"])
    candidate = os.environ["RELEASE_DIGEST"]
    if not run or not attempt or not DIGEST.fullmatch(candidate):
        raise BundleError("Invalid media publication identity.")
    # Remove scoped credentials from the process environment before any curl,
    # Docker or Git subprocess. Each R2 caller signs for only its own bucket.
    store, controls = Store(PUBLIC), Store(PRIVATE)
    request, token = release_client()
    digests = release_digests(request, token, run, candidate)
    if not digests:
        print("Media publication superseded by newer release intent.")
        output("active", "false")
        return
    raw, assets, index, bundles = release_assets(handoff, candidate)
    identity = [run, attempt, candidate, hashlib.sha256(raw).hexdigest()]
    if phase == "plan":
        # Only previous intents have already passed admission. In particular a
        # marker created by an interrupted preparation never certifies its bytes.
        prior = [controls.get(manifest_key(d), MAX_MANIFEST, optional=True) for d in digests if d != candidate]
        missing = inspect(store, assets, index, [p for p in prior if p is not None])
        planfile.write_text(json.dumps({"identity": identity, "missing": missing}), encoding="utf-8")
        output("checkout", "true" if any(index[k]["git"] for k in missing) else "false")
        output("active", "true")
    else:
        plan = json.loads(planfile.read_text(encoding="utf-8"))
        if plan["identity"] != identity or not set(plan["missing"]).issubset(assets):
            raise BundleError("The media plan does not belong to this release.")
        update(store, controls, raw, assets, index, plan["missing"], handoff, repo, run, attempt, candidate, bundles)
        (tmp / "trace7-static-manifest.json").write_bytes(raw)
        output("active", "true")


if __name__ == "__main__":
    start = time.monotonic()
    try:
        if sys.argv[1:] not in (["plan"], ["checkout"], ["publish"]):
            raise BundleError("Use media publication phase plan, checkout or publish.")
        main(sys.argv[1])
        print(f"Media {sys.argv[1]} completed in {time.monotonic()-start:.2f}s.")
    except (BundleError, RuntimeError, TimeoutError) as error:
        raise SystemExit(str(error)) from None
    except (KeyError, TypeError, ValueError, OSError, subprocess.SubprocessError, http.client.HTTPException, ParseError):
        raise SystemExit("Could not verify release media. Check the build artifact, pinned image and R2 configuration.") from None
