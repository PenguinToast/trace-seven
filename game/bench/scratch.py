"""Run a foreground experiment with private scratch and separate, retained results."""

import argparse
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile


def run(args):
    results = tempfile.mkdtemp(prefix="trace7-results-", dir=args.results.resolve())
    scratch = Path(tempfile.mkdtemp(prefix="trace7-scratch-")).resolve()
    identity = scratch.stat()
    print(f"Results in {results}\nDisposable scratch in {scratch}", file=sys.stderr, flush=True)
    env = dict(os.environ, TRACE7_RESULTS=results, TRACE7_SCRATCH=str(scratch))
    if args.cargo:
        target = str(scratch / "target")
        env.update(CARGO_TARGET_DIR=target, CARGO_BUILD_BUILD_DIR=target, CARGO_INCREMENTAL="0")

    # Give the foreground job its own process group so even a shell that
    # exits without waiting for a worker cannot trigger premature cleanup.
    try:
        job = subprocess.Popen(args.command, env=env, start_new_session=True)
    except OSError:
        scratch.rmdir()
        raise

    def forward(signum, _frame):
        if job.poll() is None:
            try:
                os.killpg(job.pid, signum)
            except ProcessLookupError:
                pass

    signal.signal(signal.SIGINT, forward)
    signal.signal(signal.SIGTERM, forward)
    code = job.wait()
    status = code if code >= 0 else 128 - code
    try:
        os.killpg(job.pid, 0)
    except ProcessLookupError:
        pass
    else:
        print(f"Workers remain in process group {job.pid}. Kept {scratch}", file=sys.stderr)
        return status or 1
    if not os.path.samestat(identity, scratch.lstat()):
        print(f"Scratch directory changed. Left {scratch} alone", file=sys.stderr)
        return status or 1
    shutil.rmtree(scratch)
    return status


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cargo", action="store_true", help="Use a disposable Cargo target for this command")
    parser.add_argument("results", type=Path, help="Existing durable directory for a new TRACE7_RESULTS subdirectory")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="Command with access to TRACE7_SCRATCH and TRACE7_RESULTS")
    args = parser.parse_args()
    if os.name != "posix" or not shutil.rmtree.avoids_symlink_attacks:
        parser.error("Requires POSIX process groups and symlink-safe directory removal")
    if not args.command or not args.results.is_dir():
        parser.error("Supply an existing results directory and a foreground command")
    if os.environ.get("TRACE7_SCRATCH"):
        parser.error("Use the existing scratch and results directories inside an experiment")
    sys.exit(run(args))
