"""Release admission must couple candidate and live HTML integrity to the bytes a browser receives."""
import base64
import hashlib
import json
import unittest
from email.message import Message
from threading import Barrier
from unittest.mock import patch

import check_public_media as checker
from browser_files import HTML_PINS, NOTES
from bundle_image import BundleError, verify_files
from media_handoff import manifest


class CDN:
    def __init__(self):
        self.assets, self.objects = [], {}
        for name in ("game.js", "game.css", "art/objects/00/printed.jpg", "back-runner.webp", "cel-city.png",
                     "favicon.svg", "heist-art/face.svg", "favicon.ico", "type.ttf", "OFL.txt", "voice/line.mp3"):
            self.add(name)
        self.paths = list(self.objects)
        self.html = '<script src="{}" integrity="{}"></script><link rel="stylesheet" href="{}" integrity="{}">'.format(
            self.paths[0], self.integrity(0), self.paths[1], self.integrity(1)).encode()
        self.shell_reads = 0
        self.miss_policy = "no-store"

    def add(self, name):
        body = name.encode()
        ext = name.rsplit(".", 1)[1]
        sha = hashlib.sha256(body).hexdigest()
        self.assets.append(dict(path="/"+name, size=len(body), sha256=sha))
        path = "/static/"+sha+"."+ext
        key = name.removeprefix("previous/")
        if key in checker.PACK_LIMITS:
            mime = "text/javascript" if ext == "js" else "application/json"
        else:
            mime = next(iter(checker.MIME.get(key) or checker.TYPES[ext]))
        self.objects[path] = (mime, body)
        return path

    def integrity(self, i):
        return "sha256-" + base64.b64encode(bytes.fromhex(self.assets[i]["sha256"])).decode()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        pass

    def fetch(self, path, *, status=200, method="GET", limit=65536, headers=None):
        res = Message()
        if path == "/":
            self.shell_reads += 1
            return res, self.html
        if path == "/match/example":
            return res, self.game
        if path == "/manifest.json":
            return res, self.manifest
        if path == "/trace-seven.webmanifest":
            return res, json.dumps({"icons": [{"src": self.paths[7]}]}).encode()
        if path not in self.objects:
            assert status == 404
            res["Cache-Control"] = self.miss_policy
            return res, b""
        mime, body = self.objects[path]
        res["Content-Type"] = mime
        res["Content-Length"] = str(len(body))
        res["Cache-Control"] = "public, max-age=31536000, immutable"
        res["CF-Cache-Status"] = "HIT"
        res["ETag"] = '"opaque-cache-validator"'
        if mime == "image/svg+xml":
            res["Content-Security-Policy"] = "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; img-src data:"
        if headers and "If-None-Match" in headers:
            assert status == 304 and res["ETag"] == headers["If-None-Match"]
            return res, b""
        if headers and "Range" in headers:
            assert status == 206
            start = 0 if headers["Range"] == "bytes=0-1" else len(body)-2
            res["Content-Range"] = f"bytes {start}-{start+1}/{len(body)}"
            return res, body[start:start+2]
        assert status == 200
        return res, body if method == "GET" else b""


class AdmissionTest(unittest.TestCase):
    def setUp(self):
        self.cdn = CDN()
        stub = patch.object(checker, "Site", return_value=self.cdn)
        stub.start()
        self.addCleanup(stub.stop)

    def check(self, **kwargs):
        return checker.check_site(checker.SITES[0], self.cdn.assets, **kwargs)

    def test_before_rollout_uses_exact_candidate_while_previous_shell_serves(self):
        self.cdn.html = b"previous version"
        self.assertGreaterEqual(self.check(pre_cutover=True), 8)
        self.assertEqual(0, self.cdn.shell_reads)
        with self.assertRaisesRegex(ValueError, "external game.js"):
            self.check()
        path = self.cdn.paths[0]
        self.cdn.objects[path] = ("application/javascript", b"game.jS")
        with self.assertRaisesRegex(ValueError, "differs from its SHA-256"):
            self.check(pre_cutover=True)

    def test_both_origins_run_together_and_either_can_block_promotion(self):
        sites = dict(zip(checker.SITES, (self.cdn, CDN())))
        for cdn in sites.values():
            for name in checker.LAZY_LIMITS:
                flat = cdn.add(name)
                url = checker.optional_url(name, cdn.assets[-1])
                cdn.objects[url] = cdn.objects[flat]
                if name.endswith(".js"):
                    cdn.objects[url + "?retry=1"] = cdn.objects[flat]
        raw = json.dumps({"version": 1, "assets": self.cdn.assets}).encode()
        together = Barrier(2, timeout=5)

        def connect(origin):
            together.wait()
            return sites[origin]

        for mode, broken in (("--pre-cutover", checker.SITES[1]), ("--browser-routes", checker.SITES[0])):
            cdn = sites[broken]
            path = cdn.paths[0] if mode == "--pre-cutover" else next(p for p in cdn.objects if p.endswith("?retry=1"))
            with self.subTest(mode=mode), patch.object(checker, "Site", side_effect=connect), \
                    patch.object(checker.sys, "argv", ["check", mode, "manifest.json"]), \
                    patch.object(checker.Path, "read_bytes", return_value=raw), \
                    patch.dict(cdn.objects, {path: ("text/javascript", b"corrupt")}):
                with self.assertRaisesRegex(ValueError, "differs from its SHA-256"):
                    checker.main()

    def test_cold_open_uses_all_pinned_modules_and_packs_across_generations(self):
        paths = {name: self.cdn.add(name) for name in checker.LAZY_LIMITS}
        self.check(pre_cutover=True)
        old = self.cdn.assets
        self.cdn.assets = old[:len(self.cdn.paths)]
        for name in checker.LAZY_LIMITS:
            record = old[len(self.cdn.assets)]
            body = ("new-" + name).encode()
            updated = dict(record, sha256=hashlib.sha256(body).hexdigest(), size=len(body))
            self.cdn.assets.append(updated)
            self.cdn.objects[checker.canonical(updated)] = (self.cdn.objects[paths[name]][0], body)
        self.check(pre_cutover=True)
        # The previous HTML still has to be able to open the last locale,
        # even when none of its lazy bytes are in the new release.
        self.cdn.assets = old
        self.check()
        key = paths["packs/rulings-zh-Hant.json"]
        self.cdn.objects[key] = ("text/html", self.cdn.objects[key][1])
        with self.assertRaisesRegex(ValueError, "unexpected Content-Type"):
            self.check(pre_cutover=True)
        self.cdn.objects[key] = ("application/json", b"{}")
        with self.assertRaisesRegex(ValueError, "differs from its SHA-256"):
            self.check(pre_cutover=True)
        self.cdn.assets.pop()
        with self.assertRaisesRegex(ValueError, "Incomplete browser"):
            self.check(pre_cutover=True)
        for name in ("packs/anything.js", "other/pages.js", "packs/locale-xx.json"):
            with self.assertRaises(ValueError):
                checker.canonical(dict(old[-1], path="/" + name))

    def test_live_shell_must_use_integrity_for_exact_native_content(self):
        self.assertGreaterEqual(self.check(), 8)
        self.cdn.html = self.cdn.html.replace(self.cdn.integrity(0).encode(), self.cdn.integrity(1).encode())
        with self.assertRaisesRegex(ValueError, "integrity"):
            self.check()

    def test_flat_catalog_and_note_urls_and_both_entry_points_belong_to_the_candidate(self):
        cdn = self.cdn
        catalog = cdn.add("catalog.js")
        script = f'<script type="module" src="{catalog}" integrity="{cdn.integrity(-1)}"></script>'
        files = {name: cdn.add(name) for name in checker.PACK_LIMITS}
        pins = {a["path"][1:]: a["sha256"] for a in cdn.assets}
        metas = "".join(f'<meta name="{tag}" content="{pins[name]}">' for tag, name in HTML_PINS.items())
        cdn.html = (metas + script).encode() + cdn.html.replace(b"<script ", b'<script type="module" ')
        cdn.game = cdn.html
        opening = {"script": pins["game.js"], "catalog": pins["catalog.js"], "style": pins["game.css"]}
        notes = {lang: pins[name] for lang, name in NOTES.items()}
        cdn.manifest = json.dumps({"opening": opening, "notes": notes}).encode()
        self.check(pre_cutover=True)
        self.assertEqual(cdn.shell_reads, 0)
        self.check()
        for url in (catalog, *(files[name] for name in NOTES.values())):
            with self.subTest(url=url), patch.dict(cdn.objects, {url: ("text/html", b"missing")}):
                with self.assertRaisesRegex(ValueError, "differs from its SHA-256"):
                    self.check(pre_cutover=True)
        with patch.object(cdn, "game", cdn.html.replace(pins["packs/locale-ca.json"].encode(), b"0" * 64)):
            with self.assertRaisesRegex(ValueError, "different browser files"):
                self.check()
        with patch.object(cdn, "manifest", cdn.manifest.replace(notes["de"].encode(), b"0" * 64)):
            with self.assertRaisesRegex(ValueError, "pack pins differ"):
                self.check()

    def test_promotion_requires_live_imports_for_both_the_outgoing_and_new_tabs(self):
        urls = {}
        for prefix, files in (("", checker.LAZY_LIMITS), ("previous/", checker.LEGACY_LIMITS)):
            for name in files:
                flat = self.cdn.add(prefix + name)
                if name in checker.LAZY_LIMITS:
                    stem, ext = name[6:].rsplit(".", 1)
                    directory = "modules" if ext == "js" else "packs"
                    path = f"/{directory}/{stem}/{flat.split('/')[-1]}"
                    self.cdn.objects[path] = self.cdn.objects[flat]
                    if ext == "js":
                        self.cdn.objects[path + "?retry=1"] = self.cdn.objects[flat]
                    urls[prefix + name] = path
        self.check(pre_cutover=True)
        self.assertEqual(len(urls), checker.check_browser_routes(checker.SITES[0], self.cdn.assets))
        for url in (urls["packs/ai.js"] + "?retry=1", urls["previous/packs/pages.js"],
                    urls["previous/packs/rulings-zh-Hant.json"]):
            with self.subTest(url=url), patch.dict(self.cdn.objects, {url: ("text/html", b"missing")}):
                with self.assertRaisesRegex(ValueError, "differs from its SHA-256"):
                    checker.wait_for_routes(checker.SITES, self.cdn.assets, seconds=0)
        # Both domains must converge. A pending edge change should not
        # download every pack repeatedly or require a new deployment.
        pending = {checker.SITES[0]}

        def verify(origin, assets):
            if origin in pending:
                pending.remove(origin)
                raise ValueError("not yet")
            return 132

        with patch.object(checker, "check_browser_routes", side_effect=verify) as routes, \
                patch.object(checker.time, "sleep") as wait:
            checker.wait_for_routes(checker.SITES, self.cdn.assets)
            self.assertCountEqual([args.args[0] for args in routes.call_args_list],
                                  [*checker.SITES, checker.SITES[0]])
            wait.assert_called_once()
        self.cdn.assets.pop()
        with self.assertRaisesRegex(ValueError, "Incomplete outgoing"):
            self.check(pre_cutover=True)

    def test_only_the_game_script_has_a_larger_publication_budget(self):
        def candidate(records):
            return json.dumps({"version": 1, "assets": records}).encode()
        js, css, card = self.cdn.assets[:3]
        js = dict(js, size=11 * 1024**2)
        manifest(candidate([js, css]), bundles=True)
        checker.canonical(js)
        with self.assertRaises(BundleError):
            manifest(candidate([js]))
        for item in (dict(js, size=12 * 1024**2 + 1), dict(js, path="/other/game.js"),
                     dict(css, size=8 * 1024**2 + 1), dict(card, size=8 * 1024**2 + 1)):
            records = [a for a in [js, css] if a["path"] != item["path"]] + [item]
            with self.subTest(path=item["path"]):
                with self.assertRaises(BundleError):
                    manifest(candidate(records), bundles=True)
                with self.assertRaises(ValueError):
                    checker.canonical(item)

    def test_both_historical_print_sizes_require_embedded_images(self):
        paths = [self.cdn.add("historical/" + prefix + "zh-Hans/01001.svg") for prefix in ("", "hd/")]
        self.check(pre_cutover=True)
        fetch = self.cdn.fetch
        for blocked in paths:
            def restrict(path, **kwargs):
                headers, body = fetch(path, **kwargs)
                if path == blocked:
                    name = "Content-Security-Policy"
                    headers.replace_header(name, headers[name].replace("img-src data:", "img-src 'none'"))
                return headers, body
            with self.subTest(path=blocked), patch.object(self.cdn, "fetch", restrict):
                with self.assertRaisesRegex(ValueError, "SVG image policy"):
                    self.check(pre_cutover=True)

    def test_each_scene_layer_in_the_candidate_is_checked_independently(self):
        layers = ("home-art/heist.webp", "home-art/heist-tile.webp", "heist-art/site-sluice.webp",
                  "heist-art/floodplain.webp", "heist-art/floodplain-empty.webp")
        paths = [self.cdn.add(name) for name in layers]
        for name, path in zip(layers, paths):
            mime, body = self.cdn.objects[path]
            with self.subTest(name=name), patch.dict(self.cdn.objects, {path: (mime, body.upper())}):
                with self.assertRaisesRegex(ValueError, "differs from its SHA-256"):
                    self.check(pre_cutover=True)

    def test_only_the_live_shell_accepts_one_versioned_cloudflare_beacon(self):
        origin = b"https://static.cloudflareinsights.com"
        path = b"/beacon.min.js/vce701823e78c4301a35b7e07294d87301792088814092"
        good_sri = b"sha512-" + base64.b64encode(hashlib.sha512(b"analytics fixture").digest())
        beacon = b'<script src="' + origin + path + b'" integrity="' + good_sri + b'"></script>'
        baseline = self.cdn.html
        self.cdn.html = baseline + beacon
        self.check()
        with self.assertRaisesRegex(BundleError, "Invalid image HTML"):
            verify_files({"index.html": self.cdn.html, "game.js": b"game.js", "game.css": b"game.css"})
        for extra in (beacon * 2, beacon.replace(origin, origin+b".example.org"), beacon.replace(path, b"/other.js"),
                      beacon.replace(path, path+b"?src=other"), beacon.replace(good_sri, b"sha512-malformed")):
            with self.subTest(extra=extra):
                self.cdn.html = baseline + extra
                with self.assertRaisesRegex(ValueError, "exactly one external game.js"):
                    self.check()

    def test_cached_error_fails_even_if_known_objects_work(self):
        self.cdn.miss_policy = "max-age=86400"
        with self.assertRaisesRegex(ValueError, "missing asset"):
            self.check(pre_cutover=True)

    def test_svg_does_not_execute_even_if_rule_allows_embedded_paintings(self):
        hdr = {"Content-Security-Policy": "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; img-src data:; script-src 'self'"}
        with self.assertRaisesRegex(ValueError, "executable"):
            checker.check_svg(hdr, "/static/test.svg", True)


if __name__ == "__main__":
    unittest.main()
