"""E1291. Check a sealed expanded tape across two exact Git engine trees.

Use catalog_drift.py from the operator game directory. Never transfer a
choice by index across versions. Publish only the comparison, no labels.
"""
import io,json,subprocess,tarfile
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require

OLD='e0c74d51a9021833b5e775d25a683fddd27892e9'
NEW='62306a7b13f8016ee145f00bed84c204d15b2335'
def stage(directory,revision):
    folders=['ai','data','engine','heist','story','puzzles']
    require(revision in (OLD,NEW), 'Unknown commit')
    archive = subprocess.check_output(['git','archive',revision+':game',':(top,glob)*.ts','package.json',*folders],cwd=Path.cwd().parent)
    roster={}
    directory.mkdir()
    with tarfile.open(fileobj=io.BytesIO(archive),mode='r:') as tar:
        for block in tar:
            if not block.isfile() or not block.name.endswith(('.ts','.json')):continue
            name=block.name
            p=Path(name)
            require((len(p.parts)==1 or p.parts[0] in folders) and not p.is_absolute() and
                    '..' not in p.parts and name not in roster, 'Unexpected archive path')
            raw=tar.extractfile(block).read()
            out=directory/p
            out.parent.mkdir(parents=True,exist_ok=True)
            out.write_bytes(raw)
            roster[name]=sha256(raw).hexdigest()
    return len(roster),sha256(json.dumps(roster,sort_keys=True).encode()).hexdigest()

EXPECTED = {OLD:(668,'7e2dbc77259584d865d09c9ea2cc5430e9acac166cdbf6e1c7a371464634c891'),
            NEW:(673,'669d4ec4bb137e5909fde51f65492ded26b82f77918730a99a9dc69e1e9d7961')}
TAPE = '3762ff74368d9a2d4bfa5543fae40e4a08d6dfc525d008054ff5813805892c84'


def verify():
    path = regular(Path('.neural/visit-expanded-e1254/games.json').absolute())
    require(sha256(path.read_bytes()).hexdigest() == TAPE, 'Changed E1254 game data')
    bun = shutil.which('bun')
    require(subprocess.check_output([bun,'--version']).strip() == b'1.4.4', 'Unexpected runtime')
    script = Path(__file__).resolve().parent/'offline/catalog_drift.ts'
    with TemporaryDirectory() as tmp:
        roots = [Path(tmp)/v for v in (OLD,NEW)]
        for root in roots:
            require(stage(root,root.name) == EXPECTED[root.name], 'Different game archive')
        result = json.loads(subprocess.check_output([bun,'--no-install','--no-env-file',script,*roots,path],
                                                    timeout=1200))
        require(sha256(path.read_bytes()).hexdigest() == TAPE, 'Changed tape during comparison')
        return result


if __name__ == '__main__':
    print(json.dumps(verify(), sort_keys=True))
