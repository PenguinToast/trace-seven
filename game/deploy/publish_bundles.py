"""Refresh immutable assets in R2 before recording the tested release intent."""

import hashlib
import http.client
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time

from bundle_image import BundleError, DIGEST, read_bundles
from push_release import ApiError, DEPLOYMENT, IMAGE_REPOSITORY, INTENT, release_client, run_number

BUCKET = "https://62c94a88648e4a83ea016e951c10df5a.r2.cloudflarestorage.com/trace7-browser-bundles"
MIME = {"game.js": "text/javascript; charset=utf-8", "game.css": "text/css; charset=utf-8"}


def release_digests(request, token, run, candidate):
    """Protect the named workload and pending intent even during a corrective rollout."""
    def read(path):
        for attempt in range(4):
            try:
                return request("GET", path, token)
            except ApiError as error:
                if error.status not in (408, 429, 500, 502, 503, 504) or attempt == 3:
                    raise
            except (OSError, http.client.HTTPException):
                if attempt == 3:
                    raise
            time.sleep(2 ** attempt)

    intent = read(INTENT)["data"]
    intended = run_number(intent["run"])
    if intended > run:
        return []
    pending = intent["digest"]
    if not DIGEST.fullmatch(pending) or (intended == run and pending != candidate):
        raise BundleError("Invalid pending digest or this run already selected another digest.")
    workload = read(DEPLOYMENT)
    applied = run_number(workload["metadata"].get("annotations", {}).get("trace7.net/release-run", "0"))
    if applied > intended:
        raise BundleError("The applied release is newer than the recorded intent. Retry after they agree.")
    pod = workload["spec"]["template"]["spec"]
    def only(group, name):
        items = [i["image"] for i in pod[group] if i["name"] == name]
        if len(items) != 1:
            raise BundleError(f"Missing or duplicate {name} in the production Deployment.")
        return items[0]
    game = only("containers", "game")
    prefix = IMAGE_REPOSITORY + "@"
    outgoing = game.removeprefix(prefix)
    if (not game.startswith(prefix) or not DIGEST.fullmatch(outgoing)
            or only("initContainers", "init-schema") != game):
        raise BundleError("Expected the same approved digest on game and init-schema.")
    if ((applied == intended and outgoing != pending) or (applied == run and outgoing != candidate)):
        raise BundleError("Deployment and release intent disagree on the same release number.")
    # A failed previous rollout must not prevent a repair. Its own publication
    # already refreshed the then-live pair before recording its release intent.
    return list(dict.fromkeys([outgoing, pending, candidate]))


def r2_client(access, secret):
    # A private stdin config keeps both halves of the bucket credential out of
    # argv. Use the runner's maintained TLS and SigV4 implementation.
    if not all(re.fullmatch(r"[A-Za-z0-9/+=_-]{16,128}", value) for value in (access, secret)):
        raise BundleError("Missing or malformed browser-bundle credential.")
    config = f'user = "{access}:{secret}"\n'.encode("ascii")
    empty = hashlib.sha256(b"").hexdigest()

    def curl(bundle, args, path):
        result = subprocess.run([
            "curl", "--disable", "--config", "-", "--proto", "=https", "--aws-sigv4", "aws:amz:auto:s3",
            "--silent", "--fail", "--retry", "3", "--retry-connrefused", "--connect-timeout", "8",
            "--max-time", "35", "--retry-max-time", "75", "--output", str(path),
            "--write-out", "%{http_code}", "--max-filesize", str(len(bundle.body)),
            *args, BUCKET + "/" + bundle.key,
        ], input=config, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=115)
        if result.returncode or result.stdout != b"200":
            code = result.stdout.decode() if re.fullmatch(rb"[0-9]{3}", result.stdout) else "unknown"
            raise RuntimeError(f"R2 {args[1]} failed for {bundle.name} (curl {result.returncode}, HTTP {code}).")

    def store(bundle):
        # A fresh PUT renews last-modified even for unchanged content. This is
        # intentional: bucket lifecycle expiry counts from the upload time.
        with tempfile.TemporaryDirectory() as tmp:
            source, checked = Path(tmp) / "source", Path(tmp) / "readback"
            source.write_bytes(bundle.body)
            curl(bundle, ["--request", "PUT", "--upload-file", str(source),
                          "--header", "Content-Type: " + MIME[bundle.name],
                          "--header", "Cache-Control: public, max-age=31536000, immutable",
                          "--header", "x-amz-content-sha256: " + bundle.digest], os.devnull)
            curl(bundle, ["--request", "GET", "--header", "x-amz-content-sha256: " + empty], checked)
            if (checked.stat().st_size != len(bundle.body)
                    or hashlib.sha256(checked.read_bytes()).hexdigest() != bundle.digest):
                raise BundleError(f"R2 returned different bytes for {bundle.name}.")
    return store


def publish(digests, read, store):
    # Validate both images before the first write. A CSS-only update needs
    # three verified objects, and an identical browser build needs only two.
    start = time.monotonic()
    unique = {bundle.key: bundle for digest in digests for bundle in read(digest)}
    print(f"Read browser files from {len(digests)} verified release image(s) in {time.monotonic() - start:.2f}s.", flush=True)
    start = time.monotonic()
    for bundle in unique.values():
        store(bundle)
        print(f"Verified R2 {bundle.key} ({len(bundle.body)} bytes).", flush=True)
    print(f"R2 uploads and readbacks took {time.monotonic() - start:.2f}s.", flush=True)
    return len(unique)


def main():
    run = run_number(os.environ["GITHUB_RUN_NUMBER"])
    candidate = os.environ["RELEASE_DIGEST"]
    if not run or not DIGEST.fullmatch(candidate):
        raise BundleError("Expected a positive run number and tested sha256 image digest.")
    store = r2_client(os.environ.pop("TRACE7_BUNDLES_ACCESS_KEY_ID"),
                      os.environ.pop("TRACE7_BUNDLES_SECRET_ACCESS_KEY"))
    request, token = release_client()
    digests = release_digests(request, token, run, candidate)
    if not digests:
        print("Browser asset publication superseded by a newer release.")
        return
    start = time.monotonic()
    total = publish(digests, read_bundles, store)
    print(f"Verified {total} browser assets before deployment in {time.monotonic() - start:.2f}s.")


if __name__ == "__main__":
    try:
        main()
    except (BundleError, RuntimeError, TimeoutError) as error:
        raise SystemExit(str(error)) from None
    except subprocess.SubprocessError:
        raise SystemExit("Docker could not pull the pinned release or copy its browser files. Check GHCR and DinD.") from None
    except (KeyError, TypeError, ValueError, OSError, http.client.HTTPException):
        # Provider response text and exception details must stay off the log.
        raise SystemExit("Unable to read the production deployment, browser files or R2 configuration.") from None
