"""Verify the slim image's media in R2 before promoting it to production."""

from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
import hashlib
import http.client
from itertools import islice
import json
import lzma
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import time
from xml.etree.ElementTree import ParseError

from bundle_image import BundleError, DIGEST, manifest_proof, read_static_files
from checkout_media import check_revision, git
from media_handoff import (BROWSER_LIMITS, STATIC_MIME, bounded_file, checkout_path, fingerprint, generated_bodies,
                           manifest, read_handoff, verify, verify_source)
from media_limits import MAX_ASSETS, MAX_MANIFEST, MAX_PUBLIC_OBJECTS
from media_store import PRIVATE, PUBLIC, Store
from ready_record import read_record as read_recovery
from release_sources import release_digests
from push_release import release_client, run_number
from source_assets import read_lock, sync


# Last release that served lazy browser files only from the game pods.
ORIGIN_RELEASE = {
    "run": 296, "commit": "22d813468d1d8adcc4f241b72c1f9fe6a3908422",
    "digest": "sha256:8aa7bff15e44488e0b45fa8af477a5cfb2aa4571137cea4d8deab69340ae49e4",
}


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


def warn_capacity(label, used, limit):
    if used * 5 >= limit * 4:
        print(f"::warning::Static {label} uses {used:,} of {limit:,}. "
              "Review publisher and retention limits before expanding the catalog.", flush=True)


def bridge_selection(controls, run, candidate, digests):
    # The Deployment and intent can both name an unsuccessful replacement.
    # Only a confirmed Ready receipt retires the need to seed the old browser.
    record, _ = read_recovery(controls)
    ready = record["ready"]
    latest = record["pending"] or ready
    if latest and latest["run"] > run:
        return None
    if (not ready or ready["run"] < ORIGIN_RELEASE["run"]
            or ready["run"] == ORIGIN_RELEASE["run"] and ready != ORIGIN_RELEASE
            or candidate == ORIGIN_RELEASE["digest"]
            or latest["run"] == run and latest["digest"] != candidate):
        raise BundleError("Cannot verify the browser transition against the release recovery record.")
    registered = controls.get(manifest_key(candidate), MAX_MANIFEST, optional=True)
    if latest["run"] == run and registered is None:
        raise BundleError("Missing immutable static manifest for an already selected release.")
    # A rerun must reproduce its original manifest even after becoming Ready.
    # This is a selection hint only. Check the entire record byte for byte below.
    seed = (ORIGIN_RELEASE["digest"] in digests or ready["digest"] == ORIGIN_RELEASE["digest"]
            or registered is not None and b'"/previous/game.js"' in registered)
    # After selection the workload and intent can both be the candidate.
    # Registration alone predates uploads. Only the Ready receipt certifies
    # which immutable manifest a retry can still use for unchanged objects.
    retry_ready = ready["digest"] if latest["run"] == run else None
    return seed, registered, retry_ready


def encode_manifest(entries):
    return (json.dumps({"version": 1, "assets": sorted(entries, key=lambda i: i["path"])},
                       separators=(",", ":")) + "\n").encode()


def previous_files(raw, read):
    manifest(raw, bundles=True)
    proof, files = read(ORIGIN_RELEASE["digest"])
    if {b.name for b in files} != BROWSER_LIMITS.keys() or len(files) != len(BROWSER_LIMITS):
        raise BundleError("Incomplete browser files in the outgoing image.")
    # The original combined manifest added only these two entries to the
    # sorted compact JSON from stage-media.mjs. Restore its exact trailing LF.
    records = {item["path"]: item for item in json.loads(raw)["assets"]}
    for name in ("game.js", "game.css"):
        bundle = next(b for b in files if b.name == name)
        verify(bundle.body, records.pop("/" + name))
    if proof != manifest_proof(encode_manifest(records.values())):
        raise BundleError("The outgoing media manifest differs from the pinned image.")
    return files


def release_assets(handoff, candidate, read=read_static_files, *, previous=None):
    media_raw, _, index = read_handoff(handoff)
    proof, bundles = read(candidate)
    if proof != manifest_proof(media_raw):
        raise BundleError("The media handoff differs from the pinned image.")
    entries = json.loads(media_raw)["assets"]
    bodies = {}
    generations = [("/", bundles)]
    if previous is not None:
        generations.append(("/previous/", previous_files(previous, read)))
    for prefix, files in generations:
        for bundle in files:
            entries.append({"path": prefix + bundle.name, "sha256": bundle.digest, "size": len(bundle.body)})
            index[bundle.key] = {"git": False, "etag": fingerprint(bundle.body)}
            bodies[bundle.key] = bundle.body
    raw = encode_manifest(entries)
    warn_capacity("release routes", len(entries), MAX_ASSETS)
    warn_capacity("manifest bytes", len(raw), MAX_MANIFEST)
    return raw, manifest(raw, bundles=True), index, bodies


def check_retention(raw):
    # Use the same immutable, runner-mounted parser as cleanup and recovery.
    # Never invoke its reconciliation entry point or pass it credentials.
    script = ("import sys; sys.path.insert(0, '/etc/trace7-retention'); "
              "from native_retire import manifest; manifest(sys.stdin.buffer.read())")
    result = subprocess.run([sys.executable, "-IB", "-c", script], input=raw, env={}, timeout=60,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if result.returncode:
        raise BundleError("The installed retention worker cannot validate this static manifest. "
                          "Check the runner's native_retire package and limits before retrying.")


def transfer(operation, items, total, label):
    # A seed can contain tens of thousands of objects. Refill idle slots as
    # they finish and stop scheduling on error, even if an earlier PUT is slow.
    workers = 12
    remaining = iter(items)
    completed = 0
    report_at = time.monotonic() + 30
    with ThreadPoolExecutor(max_workers=workers) as pool:
        pending = {pool.submit(operation, item) for item in islice(remaining, workers)}
        while pending:
            done, pending = wait(pending, return_when=FIRST_COMPLETED)
            for future in done:
                future.result()
            completed += len(done)
            if time.monotonic() >= report_at:
                print(f"R2 {label}: {completed}/{total} objects checked.", flush=True)
                report_at = time.monotonic() + 30
            pending.update(pool.submit(operation, item) for item in islice(remaining, len(done)))


def verify_object(store, key, item, etag):
    path = "static/" + key
    if store.verified_head(path, item["size"], item["sha256"], etag):
        return
    # Objects published before explicit PUT checksums have only an ETag.
    raw = store.get(path, item["size"])
    verify(raw, item)
    if fingerprint(raw) != etag:
        raise BundleError("Unverified media cache validator in the build handoff.")


def inspect(store, assets, index, prior_manifests, *, catalog=None):
    if catalog is None:
        catalog = store.catalog()
    previously_published = set().union(*(manifest(raw, bundles=True) for raw in prior_manifests))
    missing, readbacks = [], []
    for key, item in assets.items():
        if key not in catalog:
            missing.append(key)
        elif catalog[key] != (item["size"], index[key]["etag"]) or key not in previously_published:
            readbacks.append(key)
    projected = len(catalog) + len(missing)
    warn_capacity("public objects after upload", projected, MAX_PUBLIC_OBJECTS)
    if projected > MAX_PUBLIC_OBJECTS:
        raise BundleError(f"This release would exceed the {MAX_PUBLIC_OBJECTS} public object limit. "
                          "Check media retention before retrying.")

    def check(key):
        verify_object(store, key, assets[key], index[key]["etag"])
    print(f"R2 media inventory: {len(assets)-len(missing)} present, {len(readbacks)} checksum checks, "
          f"{len(missing)} missing.", flush=True)
    transfer(check, readbacks, len(readbacks), "readback")
    return sorted(missing)


def update(store, controls, raw, assets, index, missing, handoff, repo, run, attempt, candidate, bundles):
    generated = {k for k in missing if k not in bundles and not index[k]["git"]}

    def sources():
        for key in missing:
            if key in generated:
                continue
            item = assets[key]
            body = bundles[key] if key in bundles else bounded_file(repo, checkout_path(item), item["size"])
            verify_source(body, item, index[key])
            yield key, body
        yield from generated_bodies(handoff, assets, index, generated)

    # Validate the entire delta before registration, then stream it to the
    # upload workers. Neither pass expands the archive to disk or holds a seed in memory.
    for _ in sources():
        pass

    # Register every candidate before its first media PUT, including one that
    # might subsequently be interrupted before release intent. No deletes here.
    register(controls, run, attempt, candidate, raw)
    def upload(source):
        key, body = source
        item = assets[key]
        path = "static/" + key
        store.create(path, body, STATIC_MIME[key.rsplit(".", 1)[1]])
        verify_object(store, key, item, index[key]["etag"])

    transfer(upload, sources(), len(missing), "upload and readback")
    catalog = store.catalog()
    if any(catalog.get(k) != (item["size"], index[k]["etag"]) for k, item in assets.items()):
        raise BundleError("R2 final inventory differs from the release. Kubernetes intent was not changed.")
    print(f"Verified {len(assets)} active media objects; uploaded and SHA-256 checked {len(missing)} "
          f"({sum(assets[k]['size'] for k in missing)} bytes).", flush=True)


def output(name, value):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
        print(f"{name}={value}", file=f)


def checkout_missing(repo, handoff, plan, sha):
    check_revision(repo, sha)
    _, assets, index = read_handoff(handoff)
    files = {checkout_path(assets[k]): assets[k] for k in plan["missing"] if k in index and index[k]["git"]}
    if not files:
        raise BundleError("Empty media checkout plan.")
    pins = read_lock(repo)
    selected = files.keys() & pins.keys()
    for name in selected:
        if any(files[name][k] != pins[name][k] for k in ("size", "sha256")):
            raise BundleError("Media source differs from the release asset lock.")
    # Icons and fonts still tracked in Git are already in the sparse checkout.
    # Never accept an untracked local file as a substitute for a missing pin.
    if len(selected) != len(files):
        tracked = git(repo, "ls-tree", "-r", "--name-only", "-z", sha, "--", "game/public")
        if files.keys() - selected - set(tracked.decode().split("\0")):
            raise BundleError("Unpinned media source in the release handoff.")
    if selected:
        sync(repo, paths=selected)
    print(f"Prepared {len(files)} media sources ({len(selected)} private) at {sha[:12]}.")


def main(phase):
    tmp = Path(os.environ["RUNNER_TEMP"])
    handoff, planfile = tmp / "media-handoff", tmp / "media-plan.json"
    repo = Path(os.environ["GITHUB_WORKSPACE"])
    if phase == "inventory":
        # Transport hint only. Keep release records and production storage
        # credentials off the build runner. Plan rechecks R2 independently.
        keys = Store(PUBLIC).catalog()
        (tmp / "public-keys.txt").write_text("\n".join(keys) + "\n", encoding="ascii")
        print(f"Listed {len(keys)} public media keys.")
        return
    if phase == "checkout":
        checkout_missing(repo, handoff, json.loads(planfile.read_text(encoding="utf-8")), os.environ["GITHUB_SHA"])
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
    selection = bridge_selection(controls, run, candidate, digests) if digests else None
    if selection is None:
        print("Media publication superseded by newer release intent.")
        output("active", "false")
        return
    seed, registered, retry_ready = selection
    pin = ORIGIN_RELEASE["digest"] if seed else None
    if phase == "publish":
        plan = json.loads(planfile.read_text(encoding="utf-8"))
        # A newer Ready receipt can land between phases. Keep a planned seed,
        # but never let the plan omit a now-required generation or name an image.
        if plan["previous"] not in (None, ORIGIN_RELEASE["digest"]) or (seed and not plan["previous"]):
            raise BundleError("The browser transition changed. Replan media publication.")
        pin = plan["previous"]
    previous = controls.get(manifest_key(pin), MAX_MANIFEST, optional=True) if pin else None
    if pin and previous is None:
        raise BundleError("Missing immutable static manifest for the outgoing browser.")

    def verified_release():
        raw, assets, index, bundles = release_assets(handoff, candidate, read_static_files, previous=previous)
        if registered is not None and raw != registered:
            raise BundleError("The candidate differs from its immutable static manifest.")
        identity = [run, attempt, candidate, hashlib.sha256(raw).hexdigest()]
        return raw, assets, index, bundles, identity

    if phase == "plan":
        # List public objects while reading the image and private manifests.
        # The publisher still takes a fresh inventory after every upload batch.
        with ThreadPoolExecutor(max_workers=1) as reader:
            listing = reader.submit(store.catalog)
            raw, assets, index, _, identity = verified_release()
            check_retention(raw)
            # Never certify a pending candidate with its own registration.
            reusable = [d for d in digests if d != candidate]
            if retry_ready and retry_ready not in reusable:
                reusable.append(retry_ready)
            prior = [registered if d == candidate else
                     previous if d == pin else controls.get(manifest_key(d), MAX_MANIFEST, optional=True)
                     for d in reusable]
            catalog = listing.result()
        missing = inspect(store, assets, index, [p for p in prior if p is not None], catalog=catalog)
        planfile.write_text(json.dumps({"identity": identity, "missing": missing, "previous": pin}), encoding="utf-8")
        output("checkout", "true" if any(index[k]["git"] for k in missing) else "false")
        output("active", "true")
    else:
        raw, assets, index, bundles, identity = verified_release()
        if plan["identity"] != identity or not set(plan["missing"]).issubset(assets):
            raise BundleError("The media plan does not belong to this release.")
        update(store, controls, raw, assets, index, plan["missing"], handoff, repo, run, attempt, candidate, bundles)
        (tmp / "trace7-static-manifest.json").write_bytes(raw)
        output("active", "true")


if __name__ == "__main__":
    start = time.monotonic()
    try:
        if sys.argv[1:] not in (["inventory"], ["plan"], ["checkout"], ["publish"]):
            raise BundleError("Use media publication phase inventory, plan, checkout or publish.")
        main(sys.argv[1])
        print(f"Media {sys.argv[1]} completed in {time.monotonic()-start:.2f}s.")
    except (BundleError, RuntimeError, TimeoutError) as error:
        raise SystemExit(str(error)) from None
    except (tarfile.TarError, lzma.LZMAError, EOFError):
        raise SystemExit("Could not read the compressed media handoff.") from None
    except (KeyError, TypeError, ValueError, OSError, subprocess.SubprocessError, http.client.HTTPException, ParseError):
        raise SystemExit("Could not verify release media. Check the build artifact, pinned image and R2 configuration.") from None
