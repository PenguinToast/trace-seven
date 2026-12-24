"""Read the production image identities before publishing static assets."""

import http.client
import time

from bundle_image import BundleError, DIGEST
from push_release import ApiError, DEPLOYMENT, IMAGE_REPOSITORY, INTENT, run_number

OUTGOING_REPOSITORY = "registry.digitalocean.com/trace-seven-production/netrunner"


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
    return list(dict.fromkeys([*protected_images(intent, read(DEPLOYMENT), run, candidate), candidate]))


def protected_images(intent, workload, run, candidate):
    """Check the outgoing and selected images before changing either storage system."""
    intended = run_number(intent["run"])
    pending = intent["digest"]
    if not DIGEST.fullmatch(pending) or (intended == run and pending != candidate):
        raise BundleError("Invalid pending digest or this run already selected another digest.")
    applied = run_number(workload["metadata"].get("annotations", {}).get("trace7.net/release-run", "0"))
    if applied > intended:
        raise BundleError("The applied release is newer than the recorded intent. Retry after they agree.")
    pod = workload["spec"]["template"]["spec"]
    def only(group, name):
        items = [i.get("image") for i in pod[group] if i["name"] == name]
        if len(items) != 1 or not isinstance(items[0], str):
            raise BundleError(f"Expected one {name} image in the production Deployment.")
        return items[0]
    game = only("containers", "game")
    # An earlier deployment can still be serving while the new registry's
    # intent is pending. Only its digest can certify reuse of prior media.
    repository, _, outgoing = game.partition("@")
    historical = repository == OUTGOING_REPOSITORY and 0 < applied < run
    if ((repository != IMAGE_REPOSITORY and not historical) or not DIGEST.fullmatch(outgoing)
            or only("initContainers", "init-schema") != game):
        raise BundleError("Expected the same approved digest on game and init-schema.")
    if ((applied == intended and outgoing != pending) or (applied == run and outgoing != candidate)):
        raise BundleError("Deployment and release intent disagree on the same release number.")
    return outgoing, pending
