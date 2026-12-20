"""E831. Stage compact stock input without modifying either sealed package.

Run from game/ on the operator with the CPU Torch environment. Verify
the original archive, stage just the actor changes in a temporary copy,
then load the entry point with runpy to exercise the actual driver binding.
No network access, worker launch, model load, GPU or game simulation.
"""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from dual_report import require
from segment_plan import members, read_plan


PREFIX = '.neural/bounded-ab-source/bench/neural/'
LIB = '.neural/libframe_offsets.so'
DECODER = '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
ACTOR = {'compact_packet.py': 'f63711fc757b46a261f7acc5a73f75f57ffb038a53e723c6f753ce5511f17594',
         'stock_upload.py': '5887ca49636248380bd7dd3412f46ebf75dd5044b19c01439ebb4a7cdb8a681b'}
STOCK = {'inference.py': '3a6c702910c0a1748eb83dd803489d73ac23d9dbef9b1307540485d3d69770f9',
         'native_forward.py': 'b29d24cbeb47cfbd8d674c1272f5f193acca162fb7bb272354cb6685dec8a469',
         'arena.py': 'aea345027a041a9cb2f6ba09296583b6311a41c7530e125829c0722bca2edd81'}
ARCHIVES = {'shared-e763': ('13cc7d03dd31a2b2775b4273e03863f5cf59d1d004f4a2a98cda574862adcdee',
                             'c2bd026d426231d890b00043959aac596baac96100fb01f62a22b34612c31786'),
            'interaction-e815': ('585208504d426261fd15957dc10e20f0dbbc92ede350b9fd762d7ed1e08bfdc6',
                                  '458255d8de92a38efdd2b32e89e688f6084d8aa3c07e9287e0fb73ad5263db12')}


def digest(data):
    return sha256(data).hexdigest()


def split(source):
    """Keep all terminal handling and the original fallback decoder intact."""
    require(digest(source) in {item[1] for item in ARCHIVES.values()}, 'Unknown native worker')
    text = source.decode()
    begin = '        seen, pending, deferred = set(), [], []'
    end = '        # Optional bulk staging needs the exact wire layout only until send.'
    before, rest = text.split(begin)
    body, rest = rest.split(end)
    after, rest = rest.split('    def drain_hashes(self):')
    updated = (before+'        batch = self._requests(header, buf, offset, n)\n'+end+after
               +'    def _requests(self, header, buf, offset, n):\n'
               +'        size, batch = len(buf), []\n'+begin+body+'        return batch\n\n'
               +'    def drain_hashes(self):'+rest)
    compile(updated, 'native.py', 'exec')
    return updated.encode()


def stage(folder, expected):
    """Apply only to an isolated, authenticated copy before campaign sealing."""
    src = folder/PREFIX
    require(all(expected[PREFIX+k] == digest((src/k).read_bytes()) == v for k, v in STOCK.items())
            and digest((src/'native.py').read_bytes()) == expected[PREFIX+'native.py'], 'Changed worker')
    updated = split((src/'native.py').read_bytes())
    files = {LIB: Path('.neural/offset-linux-e829/linux-a/libframe_offsets.so').read_bytes()}
    require(digest(files[LIB]) == DECODER, 'Wrong Linux library')
    for k, sha in ACTOR.items():
        raw = (HERE/k).read_bytes().replace(b'\r\n', b'\n')
        require(digest(raw) == sha, 'Changed stock uploader')
        compile(raw, k, 'exec')
        files[PREFIX+k] = raw
    require(files.keys().isdisjoint(expected), 'Already staged')
    for name, data in files.items():
        with (folder/name).open('xb') as f:
            f.write(data)
    (src/'native.py').write_bytes(updated)
    return expected | {k: digest(v) for k, v in files.items()} | {PREFIX+'native.py': digest(updated)}


CHECK = """
from inspect import unwrap
from pathlib import Path
import runpy, sys
p=Path(sys.argv[1])
sys.path.insert(0, str(p))
env=runpy.run_path(str(p/'native.py'), run_name='stock_driver_check')
from stock_upload import upload, LINUX
import native_forward
from hashlib import sha256
assert sha256(Path(sys.argv[3]).read_bytes()).hexdigest()==LINUX
runtime=unwrap(env['Manual'].__call__).__globals__
driver, actor = runtime['Driver'], native_forward.Forward
assert driver is env['Driver'] and hasattr(driver,'_requests')
with upload(runtime, Path(sys.argv[2])):
    assert issubclass(runtime['Driver'],driver) and driver is not runtime['Driver']
    assert native_forward.Forward is not actor
assert runtime['Driver'] is driver and native_forward.Forward is actor
"""


def check():
    for name, (inputs, native) in ARCHIVES.items():
        root = Path('.neural/cloud-'+name)
        plan, _, manifest = read_plan(root)
        require(plan['inputs'] == inputs and manifest[PREFIX+'native.py'] == native, 'Changed package')
        with tempfile.TemporaryDirectory(dir='.neural') as scratch:
            folder = Path(scratch).resolve()
            members(root, plan, manifest, overlay=folder)
            expected = stage(folder, manifest)
            require(all(digest((folder/k).read_bytes()) == sha for k, sha in expected.items()),
                    'Staged files differ from expected hashes')
            subprocess.run([sys.executable, '-IB', '-c', CHECK, folder/PREFIX,
                            Path('.neural/frame_offsets.dll').resolve(), folder/LIB], check=True)
            print(json.dumps(dict(package=name, files=len(expected), driver=expected[PREFIX+'native.py'])),
                  flush=True)


if __name__ == '__main__':
    check()
