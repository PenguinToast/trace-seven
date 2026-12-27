"""Stage a verified Linux runtime extension outside the checkout and media cache."""

import hashlib
import os
from pathlib import Path
import re

from source_store import BUCKET, SourceStore


class RuntimeStore(SourceStore):
    def path(self, digest):
        return f"/{BUCKET}/runtime/v1/{digest}.so"


def stage(store, parent, digest, size):
    if not re.fullmatch("[0-9a-f]{64}", digest) or not 0 < size <= 64 * 1024 * 1024:
        raise ValueError("Invalid runtime pin.")
    data = store.get({"sha256": digest, "size": size})
    # Little-endian ELF64, shared object, x86-64.
    if data[:7] != b"\x7fELF\x02\x01\x01" or data[16:20] != b"\x03\x00\x3e\x00":
        raise ValueError("Invalid runtime platform.")
    directory = parent / "trace7-opponent"
    directory.mkdir(mode=0o700)
    target = directory / "opponent.so"
    try:
        with target.open("xb") as output:
            output.write(data)
        if target.stat().st_size != size or hashlib.sha256(target.read_bytes()).hexdigest() != digest:
            raise ValueError("Runtime verification failed.")
    except Exception:
        target.unlink(missing_ok=True)
        directory.rmdir()
        raise


if __name__ == "__main__":
    stage(RuntimeStore(), Path(os.environ["RUNNER_TEMP"]), os.environ["TRACE7_OPPONENT_SHA256"],
          int(os.environ["TRACE7_OPPONENT_BYTES"]))
