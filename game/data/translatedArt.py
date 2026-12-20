"""Shared source paths, checks and PDF geometry for native card printers.

The source index records 1-based PDF pages in reading order across each 3 × 3 grid.
A dash skips an insert, duplicate or blank. /1, /2, etc. select alternate faces.
"""
import hashlib
import shutil
import urllib.request
from pathlib import Path

from PIL import Image

here = Path(__file__).resolve().parent
public = here.parent / 'public'


def download(source, path):
    if not path.is_file():
        with urllib.request.urlopen(source['url'], timeout=180) as response, \
                path.with_suffix('.part').open('wb') as output:
            shutil.copyfileobj(response, output)
        path.with_suffix('.part').replace(path)
    with path.open('rb') as file:
        if hashlib.file_digest(file, 'sha256').hexdigest() != source['sha256']:
            raise ValueError(f'Changed source, review the printing before updating {path}')


def grid(set_id, original):
    # Print dimensions in PDF points. Midnight Sun leaves gutters between cards.
    x, y, width, height, step_x, step_y = 29.78, 49.90, 178.56, 247.37, 178.56, 247.37
    if set_id == 'midnight_sun':
        x, y, width, height, step_x, step_y = 24.17, 42.16, 180.24, 251.04, 182.22, 252.42
    elif original and set_id == 'system_gateway':
        y, height, step_y = 46.91, 249.36, 249.36
    elif original:
        y, height, step_y = 47.26, 249.12, 249.12
    return x, y, width, height, step_x, step_y


def art_sample(image, ice):
    # Compare the shared illustration, excluding translated text and frames.
    small = image.convert('RGB').resize((36, 50), Image.Resampling.BILINEAR)
    return small.crop((6, 28, 31, 46) if ice else (5, 8, 31, 23)).tobytes()


def pdf_file(cache, layout, locale, native=False):
    edition = '-original' if layout.get('original') else ''
    suffix = '-hd' if native else ''
    return cache / f'{layout["set"]}{edition}-{locale}{suffix}.pdf'


def standalone(cache, locale, key):
    # Sneakdoor Beta numbers the first alternate face -0.
    code, _, face = key.partition('/')
    suffix = f'-{int(face) - 1}' if face else ''
    return cache / locale / f'{code}{suffix}.webp'


if __name__ == '__main__':
    raise SystemExit('This importer was retired. See CARD_AUDIT.md for the HD and compact print commands.')
