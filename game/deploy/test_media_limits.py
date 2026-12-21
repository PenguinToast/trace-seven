import hashlib
import io
import json
import unittest
from unittest.mock import Mock, patch

from bundle_image import BundleError
from media_handoff import fingerprint, manifest
from media_limits import MAX_ASSETS, MAX_MANIFEST
from media_store import Store
from publish_media import inspect


class MediaLimitTest(unittest.TestCase):
    def test_combined_limit_counts_bundles_and_aliases(self):
        def entry(path):
            return {"path": path, "sha256": "a" * 64, "size": 1}

        rows = [entry("/game.css"), entry("/game.js")]
        rows.extend(entry(f"/historical/hd/en/{i:06}.svg") for i in range(MAX_ASSETS - 2))

        def parse():
            raw = json.dumps({"version": 1, "assets": rows}, separators=(",", ":")).encode()
            return manifest(raw, bundles=True)

        self.assertEqual(len(parse()), 3)
        rows.append(entry("/historical/hd/fr/000000.svg"))
        with self.assertRaises(BundleError):
            parse()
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
