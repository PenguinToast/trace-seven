"""Index the pinned English full-size card faces. --refresh re-fetches and checks the originals."""
import argparse
import hashlib
import io
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import local

here = Path(__file__).resolve().parent
art = here.parents[1] / 'library' / 'art'


def refresh(source, images):
    import requests
    from PIL import Image
    from requests.adapters import HTTPAdapter
    from urllib3.util.retry import Retry

    response = requests.get(source['v3_printings'], timeout=60)
    response.raise_for_status()
    current = {p['id']: p['attributes'] for p in response.json()['data']}
    thread = local()

    def fetch(item):
        printing = current[item['printing_id']]
        face = printing if item['face'] == 'front' else next(
            f for f in printing['faces'] if f['index'] == item['face_index'])
        url = face['images']['nrdb_classic']['xlarge']
        if printing['card_id'] != item['card_id'] or url != item['url']:
            raise ValueError(f'Printing changed for {item["printing_id"]}')
        if not hasattr(thread, 'session'):
            thread.session = requests.Session()
            retries = Retry(total=4, backoff_factor=1, status_forcelist=[429, 500, 502, 503, 504])
            thread.session.mount('https://', HTTPAdapter(max_retries=retries))
        response = thread.session.get(url, timeout=45)
        response.raise_for_status()
        data = response.content
        if hashlib.sha256(data).hexdigest() != item['sha256']:
            raise ValueError(f'Upstream image changed. Review the art manifest before accepting {url}')
        with Image.open(io.BytesIO(data)) as image:
            image.load()
            if image.format != 'WEBP' or image.size != (750, 1050):
                raise ValueError(f'Unexpected format or dimensions for {url}')
        dest = art / item['path']
        if not dest.exists():
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)

    with ThreadPoolExecutor(max_workers=4) as pool:
        for n, _ in enumerate(pool.map(fetch, images), 1):
            if n % 100 == 0 or n == len(images):
                print(f'Fetched and decoded {n}/{len(images)}', flush=True)


def index(cards, online=False):
    manifest = json.loads((art / 'manifest.json').read_text())
    sizes = {(i['printing_id'], i.get('face_index'), i['size']): i
             for i in manifest['images'] if i.get('size') in ('large', 'xlarge')}
    images = []
    by_code = {}
    for card in cards:
        hashes = by_code[card['code']] = []
        for n, face in [(None, card), *enumerate(card['faces'])]:
            key = (card['code'], n)
            thumb = sizes[(*key, 'large')]
            full = sizes[(*key, 'xlarge')]
            digest = full['sha256']
            if (face['art'] != '/art/' + thumb['path'] or full['card_id'] != card['id']
                    or full['path'] != f'objects/{digest[:2]}/{digest}.webp'
                    or (full['width'], full['height']) != (750, 1050)):
                raise ValueError(f'Invalid full-size face for {key}')
            hashes.append(digest)
            images.append(full)
    if online:
        refresh(manifest['sources'], images)
    for image in images:
        path = art / image['path']
        if hashlib.sha256(path.read_bytes()).hexdigest() != image['sha256']:
            raise ValueError(f'Incorrect card image hash at {path}')
    (here / 'cardArt.json').write_text(json.dumps(by_code, indent=2) + '\n')
    print(f'Indexed {len(images)} full-size faces for {len(cards)} printings')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--refresh', action='store_true', help='requires requests and Pillow')
    index(json.loads((here / 'cards.json').read_text()), parser.parse_args().refresh)
