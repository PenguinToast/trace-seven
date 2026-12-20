"""E849. Apply the carry hook only to the authenticated E844 worker copy."""
from hashlib import sha256
from pathlib import Path


HERE = Path(__file__).resolve().parent
PREFIX = '.neural/bounded-ab-source/bench/neural/'
SOURCE = 'aea345027a041a9cb2f6ba09296583b6311a41c7530e125829c0722bca2edd81'


def inject(raw):
    if sha256(raw).hexdigest() != SOURCE:
        raise ValueError('Expected E844 arena')
    text = raw.decode()
    for old, new in (
        ('def _decide(batch,', 'descriptor_rows = None\n\n\ndef _decide(batch,'),
        ("        rows = [words(batch[i]['row']) for i in indices]",
         """        if descriptor_rows is not None:
            if not (packed_rollout and keep and drain_hashes is not None and len(indices) == len(batch)):
                raise ValueError('Expected complete packed indexed primary')
            rows = None
        else:
            rows = [words(batch[i]['row']) for i in indices]"""),
        ('            rows = [row.copy() for row in rows]',
         '            rows = descriptor_rows(batch) if rows is None else [row.copy() for row in rows]'),
    ):
        if text.count(old) != 1:
            raise ValueError('Wrong E844 recording hook')
        text = text.replace(old, new)
    compile(text, 'arena.py', 'exec')
    return text.encode()


def stage(folder, manifest):
    """Return the updated manifest. The caller verifies both pinned outputs."""
    arena, carry = PREFIX+'arena.py', PREFIX+'descriptor_carry.py'
    if manifest[arena] != SOURCE or carry in manifest:
        raise ValueError('Unexpected descriptor inputs')
    updated = inject((folder/arena).read_bytes())
    module = (HERE/'descriptor_carry.py').read_bytes().replace(b'\r\n', b'\n')
    compile(module, 'descriptor_carry.py', 'exec')
    with (folder/carry).open('xb') as out:
        out.write(module)
    (folder/arena).write_bytes(updated)
    return manifest | {arena: sha256(updated).hexdigest(), carry: sha256(module).hexdigest()}
