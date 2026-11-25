# NetrunnerDB image reference library

The files are unchanged copies of NetrunnerDB's published card images for local reference. Original card text, logos, illustration and layout retain their respective rights and attribution. The manifest records the exact published URL and local object for each printing and face.

| Face | Published size | Expected | Decoded | Most common dimensions in pixels (count) |
| --- | --- | ---: | ---: | --- |
| Front | large | 2,460 | 2,460 | 300×419 (1,372), 300×420 (537), 300×418 (530), 300×432 (7), plus 6 other sizes |
| Extra | large | 16 | 16 | 300×420 (12), 300×419 (3), 300×418 (1) |
| Narrative | narrative | 18 | 18 | 750×536 (18) |
| Front | xlarge | 627 | 627 | 750×1050 (627) |
| Extra | xlarge | 12 | 12 | 750×1050 (12) |

All 3,133 published image references resolved. They point to 2,961 distinct local files totaling 217,697,610 bytes. Exact per-resolution counts appear in `manifest.json` under `coverage`. The missing-file inventory is empty.

## Looking up a file

Match the five-character `printing_id` to `printings[].id` in the pinned catalog. Choose `face: front` for the printed front, `face: extra` and the upstream `face_index` for a separate face, or `face: narrative` for a narrative illustration. Extra faces include alternate print variants. The catalog's `card_id` can span many different printings. Each `images[].path` is relative to this directory. The local filename is the SHA-256 of the unchanged bytes followed by its actual image format extension.

The standard front and extra images use NRDB's published `large` size. Additional `xlarge` WebP files are present for printings and extra faces where NRDB lists that variant. Each narrative image has its own explicit URL.

## Game images

The game uses the 300-pixel `large` files as thumbnails. Its separate `game/data/cardArt.json` index gives the SHA-256 for each `xlarge` image in the playable catalog, ordered by printing code with the front first, followed by the extra faces in their original order. Both sizes use the existing local objects. The image index is independent of the version used for match replays.

From the workspace root, run `python3 game/data/cardArt.py` to rebuild the index offline and verify the full-size files. Add `--refresh` to fetch the live printing list and images from NetrunnerDB, decode every face and restore missing objects. This option requires Requests and Pillow. The script rejects changed upstream images until the pinned manifest is reviewed.

On 2026-11-24, all 613 playable fronts and 7 extra faces matched the local SHA-256 values and decoded at 750 × 1050 pixels. Together they use 93,968,228 bytes.

## Verification

The collector matched the v2 and v3 printing codes to the pinned repository catalog, matched extra faces and narrative illustrations to the explicit v3 URLs, and decoded every available file. It verified format, SHA-256, byte count, width and height on disk. A check of an unassigned printing code returned HTTP 403. Distinct card identities share zero image hashes. The 172 sets of identical source files are recorded in `identical-files.json` and use a shared local object.

The v2 and v3 response hashes, exact listing URLs and pinned repo revision appear in the manifest. The image servers can publish updates at those URLs over time.
