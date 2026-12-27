import base64
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile
import unittest
from unittest.mock import patch

from browser_files import MODULES, NOTES, PACK_LIMITS, PACKS
from bundle_image import BundleError, GAME, GHCR, MANIFEST_PROOF, read_packs, read_static_files, verify_files
from release_sources import release_digests
from push_release import ApiError, IMAGE_REPOSITORY, INTENT

A = "sha256:" + "a" * 64
B = "sha256:" + "b" * 64
DOCR = "registry.digitalocean.com/trace-seven-production/netrunner"


def files(js=b"console.log(1)\r\n", css=b"body{}\n"):
    script = hashlib.sha256(js).hexdigest()
    style = hashlib.sha256(css).hexdigest()
    def sri(digest):
        return "sha256-" + base64.b64encode(bytes.fromhex(digest)).decode()
    html = f'<link rel="stylesheet" href="/static/{style}.css" integrity="{sri(style)}"><script type="module" src="/static/{script}.js" integrity="{sri(script)}"></script>'
    return {"index.html": html.encode(), "game.js": js, "game.css": css}


def browser_files(change_pins=lambda pins: pins, previous_main=None, *, legacy=False):
    packs = {key: json.dumps([key]).encode() for key in PACKS}
    pins = json.dumps({key: hashlib.sha256(body).hexdigest() for key, body in packs.items()}, separators=(",", ":"))
    image = files(f"const packs={change_pins(pins)};".encode() if legacy else b"game()")
    image.update({f"packs/{key}.json": body for key, body in packs.items()})
    main = previous_main or hashlib.sha256(image["game.js"]).hexdigest()
    for name in MODULES:
        module = f'import{{{name}}}from"/static/{main}.js";'.encode()
        image[f"packs/{name}.js"] = module
        image["index.html"] += f'<meta name="module-{name}" content="{hashlib.sha256(module).hexdigest()}">'.encode()
    if not legacy:
        image["catalog.js"] = b"catalog()"
        opening = {key: hashlib.sha256(image[name]).hexdigest() for key, name in
                   (("catalog", "catalog.js"), ("script", "game.js"), ("style", "game.css"))}
        sri = base64.b64encode(bytes.fromhex(opening["catalog"])).decode()
        html = f'<script type="module" src="/static/{opening["catalog"]}.js" integrity="sha256-{sri}"></script>'
        html += image["index.html"].decode()
        html += change_pins("".join(f'<meta name="pack-{key}" content="{pin}">' for key, pin in json.loads(pins).items()))
        image["index.html"] = image["pages/game.html"] = html.encode()
        notes = {}
        for locale, name in NOTES.items():
            image[name] = json.dumps([locale]).encode()
            notes[locale] = hashlib.sha256(image[name]).hexdigest()
        image["manifest.json"] = json.dumps({"notes": notes, "opening": opening}).encode()
    return image


def pack_archive(output, image, extra=None):
    with tarfile.open(fileobj=output, mode="w") as archive:
        root = tarfile.TarInfo("packs")
        root.type = tarfile.DIRTYPE
        archive.addfile(root)
        for name in PACK_LIMITS:
            if name in image:
                member = tarfile.TarInfo(name)
                member.size = len(image[name])
                archive.addfile(member, io.BytesIO(image[name]))
        if extra:
            archive.addfile(extra, io.BytesIO(b"x"))


def control(intent=(7, A), deployed=(7, A), init=A, *, repository=IMAGE_REPOSITORY, init_repository=None):
    if init_repository is None:
        init_repository = repository

    def request(method, path, token):
        assert method == "GET"
        if path == INTENT:
            return {"data": {"run": str(intent[0]), "digest": intent[1]}}
        return {
            "metadata": {"generation": 2, "annotations": {"trace7.net/release-run": str(deployed[0])}},
            "spec": {"replicas": 1, "template": {"spec": {
                "initContainers": [{"name": "init-schema", "image": init_repository + "@" + init}],
                "containers": [{"name": "game", "image": repository + "@" + deployed[1]}],
            }}},
            "status": {"observedGeneration": 2, "replicas": 1, "updatedReplicas": 1,
                       "readyReplicas": 1, "availableReplicas": 1},
        }
    return request


class BundleTests(unittest.TestCase):
    def test_inspection_reads_only_a_tested_image_and_batches_its_lazy_files(self):
        image = browser_files()
        proof = b"1" * 64 + b"\n"
        container = "2" * 64
        def docker(args, *, stdout, **kwargs):
            if args[1] == "create":
                self.assertIn("--network=none", args)
                self.assertEqual(args[-1], GHCR + "@" + A)
                return subprocess.CompletedProcess(args, 0, container.encode())
            if args[1] == "cp":
                source, target = args[2:]
                self.assertTrue(source.startswith(f"{container}:{GAME}/"))
                file = source.removeprefix(f"{container}:{GAME}/")
                if file == "public/packs":
                    self.assertEqual(target, "-")
                    pack_archive(stdout, image)
                else:
                    Path(target).write_bytes(proof if file == MANIFEST_PROOF else image[file.removeprefix("public/")])
            else:
                self.assertEqual(args, ["docker", "rm", "-v", container])
            return subprocess.CompletedProcess(args, 0)
        with patch("bundle_image.subprocess.run", side_effect=docker) as run:
            actual, bundles = read_static_files(A)
            self.assertEqual(run.call_count, 10)
            self.assertEqual(actual, proof)
            self.assertEqual(len(bundles), 81)
            self.assertEqual({b.name: b.body for b in bundles},
                             {k: v for k, v in image.items() if k not in ("index.html", "pages/game.html", "manifest.json")})
            self.assertTrue(all(b.digest == hashlib.sha256(b.body).hexdigest() for b in bundles))
            image.pop("packs/pages.js")
            with self.assertRaises(BundleError):
                read_static_files(A)
            self.assertEqual(run.call_args.args[0], ["docker", "rm", "-v", container])

    def test_lazy_hashes_belong_to_one_game_and_their_own_language_and_module(self):
        good = browser_files()
        html = good["index.html"]
        for edited in (
            {"packs/locale-ca.json": good["packs/locale-es.json"]},
            {"packs/ai.js": good["packs/pages.js"]},
            {"packs/extra.js": b"unexpected"},
            {"packs/pages.js": b"x" * (PACK_LIMITS["packs/pages.js"] + 1)},
            {"index.html": html + html[html.rindex(b"<meta"):]},
            {"index.html": html.replace(b"module-pages", b"module-other")},
            {"index.html": html + b'<meta name="notes-de" content="' + b"0" * 64 + b'">'},
            {"pages/game.html": html.replace(b"module-pages", b"module-other")},
            {"pages/game.html": html.replace(b"pack-art-de", b"unrelated")},
            {"pages/game.html": html.replace(b' type="module"', b" async", 1)},
            {"index.html": html.replace(b'integrity="sha256-', b'integrity="sha512-', 1)},
            {"catalog.js": b"wrong"},
            {"packs/notes-de.json": good["packs/notes-ca.json"]},
            {"manifest.json": good["manifest.json"].replace(b'"de":', b'"de":"wrong", "de":')},
            {"manifest.json": good["manifest.json"].replace(b'"de":', b'"en":')},
            {"manifest.json": good["manifest.json"].replace(b'"catalog":', b'"unexpected":')},
            browser_files(lambda pins: pins.replace("locale-ca", "locale-es")),
            browser_files(lambda pins: pins + pins),
            browser_files(previous_main="0" * 64),
        ):
            with self.assertRaises(BundleError):
                verify_files({**good, **edited}, lazy=True)

    def test_legacy_bridge_pins_are_valid_only_for_the_original_image_layout(self):
        old = browser_files(legacy=True)
        self.assertEqual(len(verify_files(old, lazy=True, legacy=True)), 68)
        with self.assertRaises(BundleError):
            verify_files(old, lazy=True)
        for change in (lambda pins: pins.replace("locale-ca", "locale-es"), lambda pins: pins + ";" + pins):
            with self.assertRaises(BundleError):
                verify_files(browser_files(change, legacy=True), lazy=True, legacy=True)

    def test_both_shells_must_load_the_catalog_before_the_game(self):
        good = browser_files()
        html = good["index.html"]
        stop = html.index(b"</script>") + len(b"</script>")
        for edited in (html[stop:] + html[:stop], html.replace(b"<script ", b"<script async ", 1),
                       html[stop:], html + html[:stop], html.replace(b' type="module"', b"", 1)):
            with self.assertRaises(BundleError):
                verify_files({**good, "index.html": edited, "pages/game.html": edited}, lazy=True)

    def test_pack_copy_rejects_duplicates_links_and_paths_outside_the_allowlist(self):
        image = browser_files()
        for name, kind in (("packs/other.js", tarfile.REGTYPE), ("packs/../game.js", tarfile.REGTYPE),
                           ("packs/pages.js", tarfile.REGTYPE), ("packs/ai.js", tarfile.SYMTYPE),
                           ("packs/ai.js", tarfile.LNKTYPE)):
            member = tarfile.TarInfo(name)
            member.type = kind
            if kind == tarfile.REGTYPE:
                member.size = 1
            else:
                member.linkname = "../game.js"
                image.pop(name, None)
            stream = io.BytesIO()
            pack_archive(stream, image, member)
            stream.seek(0)
            with self.subTest(name=name, kind=kind), self.assertRaises(BundleError):
                read_packs(stream)

    def test_html_must_reference_the_exact_image_bytes_on_the_same_host(self):
        good = files()
        self.assertEqual([b.body for b in verify_files(good)], [good["game.js"], good["game.css"]])
        for edited in (dict(good, **{"game.js": good["game.js"].replace(b"\r\n", b"\n")}),
                       dict(good, **{"index.html": good["index.html"].replace(b'"/static/', b'"https://other/static/')}),
                       dict(good, **{"index.html": good["index.html"].replace(b'integrity="sha256-', b'integrity="wrong-')}),
                       dict(good, **{"index.html": good["index.html"] * 2})):
            with self.assertRaises(ValueError):
                verify_files(edited)

    def test_older_retry_skips_publication_and_each_active_run_uses_both_digests(self):
        self.assertEqual(release_digests(control(), "read", 6, B), [])
        self.assertEqual(release_digests(control(), "read", 8, B), [A, B])
        self.assertEqual(release_digests(control(), "read", 7, A), [A])
        with self.assertRaisesRegex(ValueError, "another digest"):
            release_digests(control(), "read", 7, B)
        with self.assertRaisesRegex(ValueError, "same approved digest"):
            release_digests(control(init=B), "read", 8, B)

    def test_outgoing_registry_protects_only_an_older_deployment_during_handoff(self):
        previous = control(repository=DOCR)
        self.assertEqual(release_digests(previous, "read", 8, B), [A, B])
        pending = control(intent=(8, B), repository=DOCR)
        self.assertEqual(release_digests(pending, "read", 8, B), [A, B])
        replacement = "sha256:" + "c" * 64
        self.assertEqual(release_digests(pending, "read", 9, replacement), [A, B, replacement])
        with self.assertRaisesRegex(BundleError, "same approved digest"):
            release_digests(previous, "read", 7, A)
        with self.assertRaisesRegex(BundleError, "same approved digest"):
            release_digests(control(deployed=(0, A), repository=DOCR), "read", 8, B)
        with self.assertRaisesRegex(BundleError, "same release number"):
            release_digests(control(intent=(7, B), repository=DOCR), "read", 8, B)

    def test_outgoing_images_require_identical_pins_in_one_approved_repository(self):
        for game, init in ((DOCR, IMAGE_REPOSITORY), (IMAGE_REPOSITORY, DOCR)):
            with self.subTest(game=game), self.assertRaisesRegex(BundleError, "same approved digest"):
                release_digests(control(repository=game, init_repository=init), "read", 8, B)
        for repo in (DOCR, IMAGE_REPOSITORY):
            host, path = repo.split("/", 1)
            for other in (repo + "/extra", repo + ":latest", repo + "@" + A,
                          host + ".example.invalid/" + path, host + "/other/" + path):
                with self.subTest(repository=other), self.assertRaisesRegex(BundleError, "same approved digest"):
                    release_digests(control(repository=other), "read", 8, B)
            with self.subTest(repository=repo), self.assertRaisesRegex(BundleError, "same approved digest"):
                release_digests(control(deployed=(6, A.upper()), init=A.upper(), repository=repo), "read", 8, B)

    def test_bad_rollout_does_not_block_the_fix_and_pending_intent_is_refreshed(self):
        new = "sha256:" + "c" * 64
        def request(method, path, token):
            data = control(intent=(9, B))(method, path, token)
            data.pop("status", None)  # the previous game never became Ready
            return data
        self.assertEqual(release_digests(request, "read", 10, new), [A, B, new])
        with self.assertRaisesRegex(ValueError, "same release number"):
            release_digests(control(intent=(7, B)), "read", 8, new)
        with self.assertRaisesRegex(ValueError, "newer than the recorded intent"):
            release_digests(control(intent=(7, B), deployed=(9, A)), "read", 8, new)

    def test_transient_read_retries_but_auth_fails_immediately(self):
        for status in [503, 403]:
            calls = []
            def request(method, path, token):
                calls.append(path)
                if len(calls) == 1:
                    raise ApiError(status)
                return control()(method, path, token)
            with patch("push_release.time.sleep"):
                if status == 503:
                    self.assertEqual(release_digests(request, "read", 8, B), [A, B])
                    self.assertEqual(calls.count(INTENT), 2)
                else:
                    with self.assertRaises(ApiError):
                        release_digests(request, "read", 8, B)
                    self.assertEqual(calls, [INTENT])
