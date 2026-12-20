"""Check the pinned print sources without overwriting any published faces."""
import argparse
from pathlib import Path

import localPrint
import nativeChinese
from nativeSheets import read, verify
from translatedArt import download, pdf_file, standalone


def sources(cache):
    for layout in read('translatedArtSources.json'):
        for locale, source in layout['sources'].items():
            if 'faces' in source:
                for key, digest in source['faces'].items():
                    path = standalone(cache, locale, key)
                    yield path, {'url': source['url'] + path.name, 'sha256': digest}
                continue
            yield pdf_file(cache, layout, locale), source
            if 'native' in source:
                yield pdf_file(cache, layout, locale, True), source['native']
    for url, digest in localPrint.fonts.values():
        yield cache / url.rsplit('/', 1)[-1], {'url': url, 'sha256': digest}
    for source in nativeChinese.fonts.values():
        yield cache / source['url'].rsplit('/', 1)[-1], source


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cache', type=Path, required=True)
    parser.add_argument('--download', action='store_true', help='Fetch missing inputs into the cache')
    args = parser.parse_args()
    for path, source in sources(args.cache):
        if args.download:
            path.parent.mkdir(parents=True, exist_ok=True)
            download(source, path)
        else:
            verify(path, source['sha256'])
    print('Verified the print sheets, standalone faces and fonts.')
