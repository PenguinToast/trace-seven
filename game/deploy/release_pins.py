"""Keep working releases addressable independently of GitLab's scheduled tag cleanup."""

import http.client
import os

from gitlab_tags import PINS, Pins
from media_store import PRIVATE, Store
from push_release import (ApiError, DEPLOYMENT, INTENT, read_release, receipt, release_client,
                          release_image, run_number)
from ready_record import read_record


def protect(pins, required, candidate_digest):
    """Stage a candidate without evicting any selected, serving or recorded image."""
    current = {name: pins.read(name) for name in PINS}
    required = set(required)
    if not required.issubset(current.values()):
        raise ValueError("A previously selected release is missing its GitLab pin.")
    if candidate_digest in current.values():
        return
    for slot in ("pin-pending", "pin-pending-next"):
        if required.issubset(value for name, value in current.items() if name != slot):
            pins.set(slot, candidate_digest)
            return
    raise ValueError("Both pending pins are in use. Reconcile the previous deployment first.")


def settle(pins, live_digest, rollback_digest):
    """Use the release history proof even when a previous pin update stopped halfway."""
    current = {name: pins.read(name) for name in PINS}
    if live_digest == rollback_digest or not {live_digest, rollback_digest}.issubset(current.values()):
        raise ValueError("Expected distinct, pinned live and rollback releases.")

    def move(name, digest):
        if current[name] != digest:
            pins.set(name, digest)
            current[name] = digest

    # A rollback can select the digest formerly held only by pin-rollback.
    if all(value != live_digest for name, value in current.items() if name != "pin-rollback"):
        slot = "pin-pending" if current["pin-pending"] != rollback_digest else "pin-pending-next"
        move(slot, live_digest)
    move("pin-rollback", rollback_digest)
    move("pin-live", live_digest)
    # Do not retain an abandoned candidate forever. Both stable pins are now verified.
    move("pin-pending", live_digest)
    move("pin-pending-next", live_digest)


def confirm():
    """A retry of just this job can have a stale authority from an earlier run."""
    live = os.environ["RELEASE_DIGEST"]
    rollback = os.environ["MEDIA_ROLLBACK_DIGEST"]
    run = run_number(os.environ["GITHUB_RUN_NUMBER"])
    if not (0 < run_number(os.environ["MEDIA_ROLLBACK_RUN"]) < run
            and run_number(os.environ["MEDIA_LIVE_RUN"]) == run
            and os.environ["MEDIA_LIVE_DIGEST"] == live and live != rollback):
        raise ValueError("Unexpected GitLab pin authority.")
    repository = os.environ["TRACE7_GITLAB_IMAGE_REPOSITORY"]
    image = release_image(repository, live)
    release_image(repository, rollback)
    pins = Pins(os.environ.pop("TRACE7_GITLAB_PUSH_JSON"))
    store = Store(PRIVATE)
    request, token = release_client()
    intent = read_release(request, INTENT, token)["data"]
    if run_number(intent["run"]) > run:
        return "superseded"
    if intent != {"run": str(run), "digest": live}:
        raise ValueError("Release intent differs from pin authority.")
    saved, _ = read_record(store)
    if (saved["pending"] is not None
            or saved["ready"] != {"run": run, "digest": live, "commit": os.environ["GITHUB_SHA"]}
            or receipt(read_release(request, DEPLOYMENT, token), run, image) != "ready"
            or read_release(request, INTENT, token)["data"] != intent):
        raise ValueError("Ready receipt or workload differs from pin authority.")
    settle(pins, live, rollback)
    return "verified"


if __name__ == "__main__":
    try:
        print("GitLab release pins:", confirm())
    except (ApiError, RuntimeError, ValueError, KeyError, TypeError, OSError, http.client.HTTPException):
        raise SystemExit("Unable to verify protected GitLab releases. Recheck intent, recovery and pins.") from None
