"""Four-token frozen Scratch development panels against E570's eight-token reference.

Use the same CPU reference as E570. Copies are strictly for evaluation. They
do not retain optimizer states, and the two original parents are unchanged.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from choice_temperature import PARENTS, PAST_SHA, matched_panels, require, summary, timings
from merge_queries import merge

REFERENCE = '09d1b8555bda38eebac7d83194832281a12f56750027fde4cb6b8d64a630b466'


def candidate(base, arm):
    import torch
    import model
    require(arm in ('a', 'b'), 'Expected a fixed E475 endpoint')
    raw = (base/(arm+'.pt')).read_bytes()
    parent = sha256(raw).hexdigest()
    require(parent == PARENTS['span-'+arm]['checkpoint'], 'Unexpected initial policy')
    data = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(data['config'] == dict(width=192, depth=3, mechanics=True)
            and data['metadata']['teacher_free'] is True and data['schema']['profile'] == 'manual-compact-9-pass',
            'Unexpected ancestry or network')
    data.pop('optimizer')
    groups, bank = merge(data['model']['queries'].numpy(), 4)
    data['model']['queries'] = torch.from_numpy(bank)
    data['config']['latent_tokens'] = 4
    data['metadata']['query_merge'] = dict(source=parent, groups=groups, evaluation_only=True)
    buffer = BytesIO()
    torch.save(data, buffer)
    buffer.seek(0)
    net, _ = model.load(buffer, data['schema'], 'cpu')
    require(net.queries.shape == (4, 192), 'Incorrect compact shape')
    return buffer.getvalue()


def check_base(base):
    require(sha256((base/'past.pt').read_bytes()).hexdigest() == PAST_SHA, 'Wrong evaluation rival')
    for arm in 'ab':
        plan = json.loads((base/(arm+'-0.6')/'plan.json').read_bytes())
        require(plan['checkpoint'] == PARENTS['span-'+arm]['checkpoint'] and plan['past'] == PAST_SHA,
                'Unexpected E570 panel')


def report(base, folder, *, candidate_factory=candidate,
           note='Four minus eight latent queries. E570 CPU controls reused. Paired by opening.'):
    groups, previous, merged = {}, [], []
    for arm in 'ab':
        new_dir, ref_dir = folder/arm, base/(arm+'-0.6')
        change, test, ref, new, old = matched_panels(new_dir, ref_dir)
        blob = candidate_factory(base, arm)
        candidate_hash = sha256(blob).hexdigest()
        require(change == 'checkpoint' and test['checkpoint'] == candidate_hash
                and (folder/(arm+'.pt')).read_bytes() == blob
                and ref['checkpoint'] == PARENTS['span-'+arm]['checkpoint']
                and ref['reference'] == REFERENCE and ref['pool'] == 'dev' and ref['seed'] == 17
                and ref['deals'] == 'choice-e570-'+arm+'-dev' and ref['runtime'] == 'bun'
                and ref['binary'] and ref['workers'] == 6 and ref['parallel'] == 144 and ref['groups'] == 1
                and ref['headless'] and ref['max_steps'] == 6000 and ref['split_controls']
                and not ref['selective'] and not ref['routes']
                and ref['past'] == PAST_SHA and ref['temperature'] == .6 and ref['sample']
                and ref['manual'] and ref['deterministic'] and ref['search'] == 0 and ref['refinement'] is None
                and ref['profiles'] == {'net': 'manual-compact-9-pass'} and len(old) == len(new) == 144,
                'Different parents, deals, or policy settings')
        seconds = timings(new_dir, True, ref['controls'])
        timings(ref_dir, arm == 'b', ref['controls'])
        groups[arm] = dict(**summary(old, new), checkpoint=candidate_hash, seconds=seconds)
        previous.extend(old)
        merged.extend(new)
    return dict(parents=groups, combined=summary(previous, merged), note=note)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('folder', type=Path)
    p.add_argument('--stage', action='store_true')
    args = p.parse_args()
    check_base(args.base)
    if args.stage:
        args.folder.mkdir()
        for name in 'ab':
            blob = candidate(args.base, name)
            with (args.folder/(name+'.pt')).open('xb') as f:
                f.write(blob)
            print(name, sha256(blob).hexdigest())
    else:
        print(json.dumps(report(args.base, args.folder), allow_nan=False))
