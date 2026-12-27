import hashlib
import io
import json
import unittest
from unittest.mock import Mock, patch

from browser_files import LAZY_LIMITS, PACK_LIMITS
from bundle_image import BundleError
from media_handoff import fingerprint, manifest
from media_limits import MAX_ASSETS, MAX_MANIFEST
from media_store import Store
from publish_media import inspect


def entry(name, size=1):
    return {"path": "/" + name, "sha256": hashlib.sha256(name.encode()).hexdigest(), "size": size}


def parse(rows, bundles=True):
    raw = json.dumps({"version": 1, "assets": rows}, separators=(",", ":")).encode()
    return manifest(raw, bundles=bundles)


class MediaLimitTest(unittest.TestCase):
    def test_only_combined_manifests_admit_complete_bounded_browser_files(self):
        main = [entry("game.js"), entry("game.css")]
        lazy = [entry(name, 8 * 1024**2) for name in LAZY_LIMITS]
        self.assertEqual(len(parse(main)), 2)
        self.assertEqual(len(parse(main + lazy)), 68)
        for row in lazy:
            with self.subTest(path=row["path"]), self.assertRaises(BundleError):
                parse([row], bundles=False)
        for missing in ("game.css", "packs/pages.js", "packs/locale-ca.json"):
            with self.subTest(missing=missing), self.assertRaises(BundleError):
                parse([row for row in main + lazy if row["path"] != "/" + missing])
        for name in ("packs/pages.js", "packs/locale-ca.json"):
            with self.subTest(oversized=name), self.assertRaises(BundleError):
                parse([dict(row, size=row["size"] + 1) if row["path"] == "/" + name else row
                       for row in main + lazy])
        for name in ("packs/unknown.json", "packs/locale-en.json", "locale-ca.json", "packs/pages.js",
                     "packs/pages.js.svg", "packs/pages.json", "packs/locale-ca.js", "packs/../pages.js"):
            with self.subTest(unexpected=name), self.assertRaises(BundleError):
                parse(main + lazy + [entry(name)])

    def test_bridge_requires_both_generations_even_when_their_objects_overlap(self):
        names = ["game.js", "game.css", *LAZY_LIMITS]
        current = [entry(name) for name in names]
        previous = [entry("previous/" + name, (12 if name == "game.js" else 8) * 1024**2)
                    for name in names]
        bridge = current + previous
        self.assertEqual(len(parse(bridge)), 136)
        # Unchanged packs must still have both names but only one stored key.
        aliases = [dict(row, path="/previous" + row["path"]) for row in current]
        self.assertEqual(parse(current + aliases), parse(current))
        for invalid in (current[:2] + previous, current + previous[:2], current[1:] + previous,
                        current + previous[1:], current[:-1] + previous, current + aliases[:-1]):
            with self.assertRaises(BundleError):
                parse(invalid)
        for row in previous:
            with self.subTest(path=row["path"]), self.assertRaises(BundleError):
                parse([row], bundles=False)
        for path in ("/previous/game.js", "/previous/game.css", "/previous/packs/pages.js",
                     "/previous/packs/locale-ca.json"):
            with self.subTest(oversized=path), self.assertRaises(BundleError):
                parse([dict(row, size=row["size"] + 1) if row["path"] == path else row for row in bridge])
        for name in ("previous/packs/unknown.json", "previous/previous/game.js", "previous/banner.svg"):
            with self.subTest(unexpected=name), self.assertRaises(BundleError):
                parse(bridge + [entry(name)])

    def test_catalog_and_notes_require_one_complete_generation(self):
        current = [entry(key) for key in ("catalog.js", "game.js", "game.css", *PACK_LIMITS)]
        self.assertEqual(len(parse(current)), 81)
        for name in ("catalog.js", "packs/notes-zh-Hant.json", "packs/locale-es.json", "packs/importReplay.js"):
            with self.subTest(missing=name), self.assertRaises(BundleError):
                parse([row for row in current if row["path"] != "/" + name])
        for name in ("packs/notes-en.json", "packs/notes-xx.json", "previous/catalog.js"):
            with self.subTest(unexpected=name), self.assertRaises(BundleError):
                parse(current + [entry(name)])

    def test_combined_limit_counts_bundles_and_aliases(self):
        def alias(path):
            return {"path": path, "sha256": "a" * 64, "size": 1}

        rows = [alias("/game.css"), alias("/game.js")]
        rows.extend(alias(f"/historical/hd/en/{i:06}.svg") for i in range(MAX_ASSETS - 2))

        self.assertEqual(len(parse(rows)), 3)
        rows.append(alias("/historical/hd/fr/000000.svg"))
        with self.assertRaises(BundleError):
            parse(rows)
        with self.assertRaisesRegex(BundleError, "manifest size"):
            manifest(b" " * (MAX_MANIFEST + 1))

    @patch("sys.stdout", new_callable=io.StringIO)
    def test_overlap_counts_only_new_objects_against_capacity(self, output):
        pin, etag = hashlib.sha256(b"x").hexdigest(), fingerprint(b"x")
        keys = [pin + "." + ext for ext in ("png", "svg")]
        assets = {k: {"size": 1, "sha256": pin} for k in keys}
        index = {k: {"etag": etag} for k in keys}
        store = Mock()
        store.catalog.return_value = {keys[0]: (1, etag), pin + ".jpg": (1, etag)}
        store.get.return_value = b"x"
        with patch("publish_media.MAX_PUBLIC_OBJECTS", 2):
            with self.assertRaisesRegex(BundleError, "public object limit"):
                inspect(store, assets, index, [])
        store.get.assert_not_called()
        with patch("publish_media.MAX_PUBLIC_OBJECTS", 3):
            self.assertEqual(inspect(store, assets, index, []), [keys[1]])
        self.assertIn("::warning::Static public objects after upload uses 3 of 3", output.getvalue())

    def test_short_pages_have_separate_request_and_object_limits(self):
        def page(i, more):
            return 200, (f"<ListBucketResult><Prefix>static/</Prefix><IsTruncated>{more}</IsTruncated>"
                         f"<Contents><Key>static/{i:064x}.svg</Key><Size>1</Size></Contents>"
                         f"<NextContinuationToken>{i}</NextContinuationToken></ListBucketResult>").encode()

        store = Store.__new__(Store)
        with patch.multiple("media_store", PAGE_SIZE=2, MAX_PAGES=3, MAX_PUBLIC_OBJECTS=3):
            pages = [page(1, "true"), page(2, "true"), page(3, "false")]
            store.request = Mock(side_effect=pages)
            self.assertEqual(len(store.catalog()), 3)
            store.request = Mock(side_effect=pages)
            with patch("media_store.MAX_PUBLIC_OBJECTS", 2), self.assertRaisesRegex(BundleError, "object limit"):
                store.catalog()
            store.request = Mock(side_effect=pages)
            with patch("media_store.MAX_PAGES", 2), self.assertRaisesRegex(BundleError, "pagination limit"):
                store.catalog()
            self.assertEqual(store.request.call_count, 2)
