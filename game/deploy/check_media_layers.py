"""Audit every layer in a docker image save archive against its media manifest.

Pass the production runtime's saved tar archive, followed by the media-manifest.json
copied from the same digest-pinned image. No daemon, credentials or network required.
"""

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import sys
import tarfile


def check(archive, manifest):
    raw = manifest.read_bytes()
    assets = json.loads(raw)
    if assets["version"] != 1 or not assets["assets"]:
        raise ValueError("Missing release media inventory")
    expected = {}
    for asset in assets["assets"]:
        expected.setdefault(asset["size"], set()).add(asset["sha256"])
    manifest_digest = hashlib.sha256(raw).hexdigest()
    seen_manifest = False
    with tarfile.open(archive) as outer:
        images = json.load(outer.extractfile("manifest.json"))
        if len(images) != 1 or not images[0]["Layers"]:
            raise ValueError("Expected exactly one platform image in the docker save archive")
        layers = images[0]["Layers"]
        for name in layers:
            with outer.extractfile(name) as blob, tarfile.open(fileobj=blob, mode="r|*") as layer:
                for item in layer:
                    if not (item.isfile() or item.issym() or item.islnk()):
                        continue
                    path = PurePosixPath(item.name)
                    if path.is_absolute() or ".." in path.parts:
                        raise ValueError("Unexpected absolute or parent-relative path in image")
                    if path.parts[:2] == ("srv", "netrunner") and "node_modules" not in path.parts:
                        if (path.parts[:4] == ("srv", "netrunner", "library", "art")
                                or path.as_posix() == "srv/netrunner/library/rules/offline.html"
                                or path.suffix.lower() in {".webp", ".png", ".jpg", ".jpeg", ".svg",
                                                           ".mp3", ".ttf", ".ico"}
                                or (path.name.endswith("-OFL.txt"))):
                            raise ValueError(f"Runtime still includes game media in a layer: {path}")
                    if not item.isfile():
                        continue
                    is_manifest = path.as_posix() == "srv/netrunner/game/media-manifest.json"
                    if item.size in expected or is_manifest:
                        with layer.extractfile(item) as body:
                            sha = hashlib.sha256()
                            for chunk in iter(lambda: body.read(65536), b""):
                                sha.update(chunk)
                        digest = sha.hexdigest()
                        if digest in expected.get(item.size, ()):
                            raise ValueError(f"Manifest media bytes found in a runtime layer at {path}")
                        if is_manifest and digest == manifest_digest:
                            seen_manifest = True
    if not seen_manifest:
        raise ValueError("The supplied media manifest was not found in the runtime image")
    return len(layers), sum(len(x) for x in expected.values())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("docker_archive", type=Path)
    parser.add_argument("manifest", type=Path)
    args = parser.parse_args()
    try:
        layers, keys = check(args.docker_archive, args.manifest)
        print(f"Inspected all {layers} runtime layers. None contains any of the {keys} media bodies.")
    except (KeyError, OSError, ValueError, tarfile.TarError) as error:
        sys.exit(f"Runtime image media audit failed: {error}")
