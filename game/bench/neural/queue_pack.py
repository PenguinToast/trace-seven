"""Worker side only. Snapshot completed scale blocks or marked native rounds."""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys
import tarfile


SUFFIXES = ('.pt', '.json', '.jsonl', '.log', '.csv', '.out', '.err')


def committed(root, native):
    """Exclude a live update even if its weights are already visible."""
    if native:
        return sorted(p for p in root.glob('*/*.ready.json')
                      if re.fullmatch(r'\d{4}\.ready\.json', p.name))
    return sorted(p for p in root.glob('*.json')
                  if re.fullmatch(r'(scratch|imitation)-\d{6}\.json', p.name)
                  and p.with_suffix('.pt').is_file())


def members(root, native, marks, complete):
    # Discover markers first. Never use metadata paths as filesystem inputs.
    active = {p.parent for p in marks} if native else set()
    if native and not complete:
        active.update(p.parent for p in root.glob('*/args.json'))
    for p in sorted(root.rglob('*')):
        if p.suffix not in SUFFIXES or not p.is_file():
            continue
        if p.is_symlink() or p.resolve() != Path.cwd() / p:
            raise ValueError('Nonregular run output')
        if not complete:
            if native:
                if p.parent in active:
                    if p.name != 'args.json' and p.parent / (p.name.split('.')[0]+'.ready.json') not in marks:
                        continue
                elif p.parent != root and not (root / p.relative_to(root).parts[0] / 'panel.ready.json').exists():
                    continue
            elif p.suffix == '.pt' and p.with_suffix('.json') not in marks:
                continue
            elif p.suffix == '.json' and re.fullmatch(r'(scratch|imitation)-\d{6}\.json', p.name) and p not in marks:
                continue
        yield p


def snapshot(job, complete, previous):
    name = job['name']
    folders = [Path(x) for x in job['outputs']]
    native = job['args'][0].endswith('/native_trial.py')
    marks = committed(folders[0], native) if folders else []
    if not complete and len(marks) <= previous:
        return dict(count=len(marks))
    if not native:
        for path in marks:
            record = json.loads(path.read_bytes())
            if sha256(path.with_suffix('.pt').read_bytes()).hexdigest() != record['sha256']:
                raise ValueError('Scale block digest mismatch')
    target = Path('snapshot.tar.gz')
    with tarfile.open(target, 'w:gz', compresslevel=1, dereference=True) as tar:
        log = Path('reports') / (name + '.log')
        tar.add(log, recursive=False)
        for folder in folders:
            if folder.name.endswith('-controls') and not complete:
                continue
            if not folder.is_dir() and complete and not folder.name.endswith('-controls'):
                raise ValueError('Missing declared output directory')
            for path in members(folder, native, marks, complete):
                tar.add(path, recursive=False)
    with target.open('rb') as f:
        h = sha256()
        for chunk in iter(lambda: f.read(1024**2), b''):
            h.update(chunk)
    return dict(count=len(marks), sha256=h.hexdigest())


if __name__ == '__main__':
    plan = json.loads(Path('jobs.json').read_bytes())
    print(json.dumps(snapshot(plan['jobs'][int(sys.argv[1])], sys.argv[2] == 'complete', int(sys.argv[3]))))
