"""Read the production image identities before publishing static assets."""

import http.client
import time

from bundle_image import BundleError, DIGEST
from push_release import ApiError, DEPLOYMENT, IMAGE_REPOSITORY, INTENT, run_number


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
    # Previously admitted images can certify reuse of unchanged public objects.
    return list(dict.fromkeys([outgoing, pending, candidate]))
