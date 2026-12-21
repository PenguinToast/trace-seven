"""E1205. Verify a mixed Runner archive against the operator's sealed plan.

Use CPU Torch with ARCHIVE PLAN_INPUTS NAME COUNT complete|partial.
--destination exports checked evidence and only the current weights.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
import mixed_control_package as package
from response_plan import ACTIVE, ROUNDS, canonical, digest, parents, require
import response_restore as single
import snapshot_delta as tar
from span_window import _bind


PAIRS = {j['name']: (j['origin'], j['replicate']) for j in package.jobs()}
# Same sparse archive, size, path, tar framing and completeness checks.
history = _bind(single.history, PAIRS=PAIRS)


def inputs(archive, root):
    """Read only the six pinned JSON inputs. Never load code or weights from the plan."""
    from response_trial import STUDY
    prefix = '.neural/study/mixed/'
    names = ['inventory.json', 'origins.json', 'schedule.json', 'mixed.json', *(k+'.json' for k in ACTIVE)]
    wanted = {prefix+k: k for k in names}
    seen = set()
    with tarfile.open(regular(archive), 'r|gz') as plan:
        for item in plan:
            if item.name not in wanted:
                continue
            require(item.name not in seen and item.type in (tarfile.REGTYPE, tarfile.AREGTYPE)
                    and not item.issparse() and not item.linkname and 0 < item.size <= 64 << 20,
                    'Invalid mixed plan member')
            seen.add(item.name)
            with (root/wanted[item.name]).open('xb') as out:
                tar._copy(plan.extractfile(item), item.size, out.write)
    require(seen == set(wanted), 'Incomplete mixed plan')
    raw = (root/'inventory.json').read_bytes()
    require(digest(raw) == package.INPUTS, 'Changed mixed inventory')
    pins = json.loads(raw)
    require(all(digest((root/k).read_bytes()) == pins[k] for k in names[1:])
            and pins['schedule.json'] == STUDY, 'Changed mixed plan data')
    require(all(pins[key+'.pt'] == p['checkpoint'] for key, p in parents(root).items()),
            'Changed mixed ancestry')
    require(canonical(package._schedule(root, False)) == (root/'mixed.json').read_bytes(),
            'Changed mixed assignments')
    return json.loads((root/'schedule.json').read_bytes())


def restore(archive, plan_inputs, name, count, kind, destination=None):
    from mixed_response import verify_prefix
    require(name in PAIRS and kind in ('complete', 'partial') and type(count) is int
            and 1 <= count <= ROUNDS and (kind == 'partial' or count == ROUNDS),
            'Wrong mixed assignment, count or completion state')
    if destination is not None:
        destination = destination.absolute()
        require(destination.parent.resolve(strict=True) == destination.parent and not os.path.lexists(destination),
                'Expected a fresh mixed destination')
    with TemporaryDirectory(dir=destination.parent if destination is not None else None) as tmp:
        root = Path(tmp).resolve(strict=True)
        folder = root/'history'
        folder.mkdir()
        history(archive, name, count, folder)
        schedule = inputs(plan_inputs, root)
        checked = verify_prefix(root, schedule, *PAIRS[name], folder, count)
        pin = digest((folder/f'{count-1:04d}.response.json').read_bytes())
        if destination is not None:
            require(not os.path.lexists(destination), 'Mixed destination appeared during verification')
            folder.rename(destination)
        return dict(checked, name=name, count=count, terminal=kind == 'complete', marker_sha256=pin)


if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('archive', type=Path)
    cli.add_argument('plan_inputs', type=Path)
    cli.add_argument('name', choices=PAIRS)
    cli.add_argument('count', type=int)
    cli.add_argument('kind', choices=('complete', 'partial'))
    cli.add_argument('--destination', type=Path)
    print(json.dumps(restore(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
