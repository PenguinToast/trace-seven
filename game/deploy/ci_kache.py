"""Install the locked compiler cache and use it within the builder's SSD budget."""

import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


KACHE = "github:kunobi-ninja/kache"
LINUX = {"amd64": ("linux-x64", "x86_64"), "arm64": ("linux-arm64", "aarch64")}
MIB = 1024 ** 2
RESERVE = 16 * 1024 * MIB
BUDGET = 512 * MIB


def asset(arch, compiler, requested, locked):
    if arch not in LINUX:
        raise ValueError(f"No reviewed Kache target for {arch}")
    platform, cpu = LINUX[arch]
    (rust,) = locked["rust"]
    (kache,) = locked[KACHE]
    version = requested[KACHE]
    if compiler != requested["rust"] or compiler != rust["version"]:
        raise ValueError("Update the pinned Rust compiler image and both mise files together")
    if version != kache["version"] or not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Kache requires a locked release")
    release = kache[f"platforms.{platform}"]
    url = (f"https://github.com/kunobi-ninja/kache/releases/download/v{version}/"
           f"kache-{cpu}-unknown-linux-musl.tar.gz")
    if release["url"] != url or not re.fullmatch(r"sha256:[0-9a-f]{64}", release["checksum"]):
        raise ValueError(f"Invalid Kache release or checksum for {platform}")
    return url, release["checksum"].removeprefix("sha256:")


def unpack(archive, digest, destination):
    with archive.open("rb") as stream:
        actual = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            actual.update(block)
        if actual.hexdigest() != digest:
            raise ValueError("Kache download differs from mise.lock")
    subprocess.run(["tar", "-xzf", archive, "-C", destination, "kache", "kache-engine"], check=True)


def install(arch, root, destination):
    import tomllib  # Debian bookworm ships Python 3.11.

    requested = tomllib.loads((root / "mise.toml").read_text(encoding="utf-8"))["tools"]
    locked = tomllib.loads((root / "mise.lock").read_text(encoding="utf-8"))["tools"]
    compiler = subprocess.check_output(["rustc", "--version"], text=True)
    print(compiler.strip(), flush=True)
    url, digest = asset(arch, compiler.split()[1], requested, locked)
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / "kache.tar.gz"
        subprocess.run(["curl", "--proto", "=https", "--fail", "--silent", "--show-error",
                        "--location", "--retry", "2", "--max-time", "90", "-o", archive, url], check=True)
        unpack(archive, digest, destination)
    subprocess.run([destination / "kache", "--version"], check=True)


def compiler_wrapper(runtime):
    # Cargo passes rustc and its arguments to RUSTC_WRAPPER. Kache normally
    # strips -C incremental, and its preserve mode uses a separate directory.
    # Keep Cargo's single incremental graph even across low-space builds.
    wrapper = Path(runtime) / "ci-rustc"
    (wrapper.parent / "incremental-count").touch()
    wrapper.write_text("""#!/bin/sh
for arg do
    case "$arg" in
        incremental=*|-Cincremental=*|--codegen=incremental=*)
            printf . >> "${0%/*}/incremental-count"
            exec "$@" ;;
    esac
done
exec kache "$@"
""", encoding="ascii", newline="\n")
    wrapper.chmod(0o700)
    return str(wrapper)


def compile_with_cache(command, build):
    free = shutil.disk_usage(build).free
    threshold = RESERVE + BUDGET
    print(f"Build volume before compilation: {free // MIB} MiB free, "
          f"{threshold // MIB} MiB required for Kache", flush=True)
    try:
        # The recovery floor triggers asynchronous GC. Leave room for the
        # entire cache budget before starting the wrapper.
        if free < threshold:
            print("Skipping Kache to preserve the builder's free space", flush=True)
            subprocess.run(command, check=True, env=dict(os.environ, RUSTC_WRAPPER=""))
            return
        print(f"Using local Kache with a {BUDGET // MIB} MiB target", flush=True)
        with tempfile.TemporaryDirectory() as runtime:
            env = dict(os.environ, RUSTC_WRAPPER=compiler_wrapper(runtime),
                       KACHE_CLEAN_INCREMENTAL="0",
                       KACHE_CACHE_DIR=str(build / "kache"),
                       KACHE_RUNTIME_DIR=runtime, XDG_CACHE_HOME=runtime,
                       KACHE_MAX_SIZE=str(BUDGET), KACHE_AUTO_RECOVER_MIN_FREE_BYTES=str(RESERVE),
                       KACHE_ADAPTIVE_INCREMENTAL="0", KACHE_SEED_INCREMENTAL="0",
                       KACHE_SEED_NEW_TARGETS="0", KACHE_AUTO_RECOVER_TARGETS="0",
                       KACHE_BUILD_SCRIPT_CACHE="0")
            subprocess.run(["kache", "daemon", "start"], check=True, env=env)
            try:
                subprocess.run(command, check=True, env=env)
                # This per-stage count explains a build with no Kache requests.
                # It counts invocations, not cache hits or reused object files.
                count = (Path(runtime) / "incremental-count").stat().st_size
                print(f"Cargo incremental rustc invocations bypassing Kache: {count}", flush=True)
                # A short build may finish before automatic eviction checks.
                subprocess.run(["kache", "gc"], check=True, env=env)
                subprocess.run(["kache", "stats"], check=True, env=env)
            finally:
                subprocess.run(["kache", "daemon", "stop"], check=True, env=env)
    finally:
        print(f"Build volume after compilation: {shutil.disk_usage(build).free // MIB} MiB free", flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "install":
        install(sys.argv[2], Path("/"), Path("/usr/local/bin"))
    else:
        compile_with_cache(sys.argv[1:], Path("/build"))
