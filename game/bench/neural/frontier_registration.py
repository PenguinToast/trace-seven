"""Pin the compact E849 table and all 40 expanded, ordered registration rounds."""
from pathlib import Path
import subprocess

from dual_report import digest, require

TABLE = 'b11b6ebe3916495aecbbca1fcb95905052bca3b61a5fadae53d26e022835782f'
REGISTRATIONS = '5ba2bfee070af6e00baadbe69e07b3a48c503c68f6b58a390fe49dcdacbb599d'


def table():
    cache = Path('.neural/frontier-e849.json')
    if cache.is_file():
        require(cache.resolve() == cache.absolute(), 'Unexpected E849 table path')
        raw = cache.read_bytes()
    else:
        generator = Path(__file__).with_name('offline')/'runner_rotation.ts'
        raw = subprocess.check_output(['bun', generator, '--frontier', '--arm', 'a'])
    require(digest(raw) == TABLE, 'Changed E849 registrations')
    return raw
