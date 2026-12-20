"""Add the E856 worker to a private copy of the authenticated E851 sources.

Only the primary owns a callback. Repairs and other play modes keep their
ordinary recording path. The main stream library and the admission order
remain unchanged. A new package must sign the resulting manifest.
"""
from hashlib import sha256
from pathlib import Path

from descriptor_overlay import PREFIX
from completed_linux import PIN


HERE = Path(__file__).resolve().parent
ARENA = 'f464ee674d59440117f818514754db3c6b1be5ca8778f306a9ee2004f29d40d4'
EPOCH = '44130da4e59f1458ede26c441741a6a519090b907e0c377a09880c14bd8596d5'
SIDE = '.neural/libcompleted_stream.so'
BUILD = Path('.neural/completed-linux-e856/linux-a/libcompleted_stream.so')


def replace(source, old, new):
    if source.count(old) != 1:
        raise ValueError('Changed completed-game hook')
    return source.replace(old, new)


def inject(arena, epoch):
    if sha256(arena).hexdigest() != ARENA or sha256(epoch).hexdigest() != EPOCH:
        raise ValueError('Expected E851 worker sources')
    text = replace(arena.decode(), 'descriptor_rows = None', 'descriptor_rows = None\ndescriptor_done = None')
    done = """                            complete[seat] = trajectory
                if reply['batch']:"""
    text = replace(text, done, """                            complete[seat] = trajectory
                    if descriptor_done is not None and result.get('winner'):
                        descriptor_done(i, complete)
                if reply['batch']:""")
    # Only completed_carry publishes this field. For a repaired update
    # compute it anew from the referee's accepted histories.
    training = replace(epoch.decode(), '    cache.ordered_peaks = peaks(sequences)',
                       '    if not hasattr(cache, "ordered_peaks"):\n        cache.ordered_peaks = peaks(sequences)')
    return {PREFIX+'arena.py': text.encode(), PREFIX+'stream_epoch.py': training.encode()}


def payload(arena, epoch):
    files = inject(arena, epoch)
    files[PREFIX+'completed_carry.py'] = (HERE/'completed_carry.py').read_bytes().replace(b'\r\n', b'\n')
    for name, data in files.items():
        compile(data, name, 'exec')
    files[SIDE] = BUILD.read_bytes()
    if sha256(files[SIDE]).hexdigest() != PIN:
        raise ValueError('Changed completed-game library')
    return files


def stage(folder, manifest):
    """Operate only in an extracted input package, before it is signed."""
    arena, epoch = PREFIX+'arena.py', PREFIX+'stream_epoch.py'
    if (manifest[arena], manifest[epoch]) != (ARENA, EPOCH) or SIDE in manifest or PREFIX+'completed_carry.py' in manifest:
        raise ValueError('Expected unmodified E851 stage')
    files = payload((folder/arena).read_bytes(), (folder/epoch).read_bytes())
    for name, data in files.items():
        with (folder/name).open('wb' if name in (arena, epoch) else 'xb') as out:
            out.write(data)
    return manifest | {name: sha256(data).hexdigest() for name, data in files.items()}
