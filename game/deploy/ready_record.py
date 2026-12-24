"""Record production release intent and its verified Ready result in private object storage."""

import json
import re


MAX_WRITES = 8


class ReadyWriteUncertain(RuntimeError):
    """The conditional write may have reached storage. Read the record again."""


def _unique_keys(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Duplicate key in release recovery record.")
    return result


def _check_release(release):
    if (type(release) is not dict or release.keys() != {"run", "commit", "digest"}
            or type(release["run"]) is not int or not 0 < release["run"] < 10**18
            or not isinstance(release["commit"], str) or not re.fullmatch(r"[0-9a-f]{40}", release["commit"])
            or not isinstance(release["digest"], str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", release["digest"])):
        raise ValueError("Invalid release identity in recovery record.")


def read_record(store):
    raw, etag = store.read_ready()
    if raw is None and etag is None:
        return {"version": 1, "ready": None, "pending": None}, None
    if (not isinstance(raw, bytes) or len(raw) > 4096 or not isinstance(etag, str)
            or not re.fullmatch(r'"[!#-~]{1,256}"', etag)):
        raise ValueError("Invalid release recovery object or ETag.")
    record = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique_keys)
    if (type(record) is not dict or record.keys() != {"version", "ready", "pending"}
            or type(record["version"]) is not int or record["version"] != 1):
        raise ValueError("Invalid release recovery record.")
    ready, pending = record["ready"], record["pending"]
    for release in (ready, pending):
        if release is not None:
            _check_release(release)
    if ready is None and pending is None:
        raise ValueError("Stored release recovery record contains no release.")
    if ready and pending and ready["run"] >= pending["run"]:
        raise ValueError("Inconsistent releases in recovery record.")
    return record, etag


def _record(store, candidate, *, finishing, protect=None):
    _check_release(candidate)
    for attempt in range(MAX_WRITES + 1):
        record, etag = read_record(store)
        ready, pending = record["ready"], record["pending"]
        known = [release for release in (ready, pending) if release is not None]
        if any(release["run"] == candidate["run"] and release != candidate for release in known):
            raise ValueError("This run has a conflicting commit or image digest.")
        if any(release["run"] > candidate["run"] for release in known):
            return False
        # A failed conditional write can reveal a different predecessor.
        # Recheck it before attempting another write, but avoid a second
        # registry trip for the ordinary readback of our own candidate.
        if protect is not None and (attempt == 0 or candidate not in known):
            protect([release["digest"] for release in known])
        if finishing:
            if ready == candidate and pending is None:
                return True
            if pending != candidate:
                raise ValueError("Cannot finalize a release without its matching pending record.")
            record.update(ready=candidate, pending=None)
        else:
            if candidate in known:
                return True
            record["pending"] = candidate
        if attempt == MAX_WRITES:
            raise RuntimeError("Could not verify the release recovery record after conditional writes.")
        body = (json.dumps(record, separators=(",", ":"), sort_keys=True) + "\n").encode("utf-8")
        try:
            accepted = store.put_ready(body, etag)
            if type(accepted) is not bool:
                raise ValueError("Invalid conditional write result for release recovery record.")
        except ReadyWriteUncertain:
            pass
        # GET again for an accepted PUT, a concurrent write (412), or a lost response.
        # Only the stored, validated identity can authorize the next deployment step.


def prepare(store, candidate, *, protect=None):
    """Persist the candidate before promotion. False means a newer run has priority."""
    return _record(store, candidate, finishing=False, protect=protect)


def finish(store, candidate):
    """Record a caller-verified Ready release. False means a newer run has priority."""
    return _record(store, candidate, finishing=True)
