"""Compare audited self-distillation against direct transfer and full manual play."""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from distill import validation_deals
from model import load, schema
from panel import digest
from profile_trial import ARMS, contrast, evaluate_candidate, transfer
from train import reference_hash


LANES = ('scratch', 'imitation')
PAIRS = (('transfer', 'full'), ('student', 'transfer'), ('student', 'full'))


def validate_student(folder, base, lane, parent):
    meta = json.loads((folder / 'study.json').read_bytes())
    profile = meta['profile']
    arm = next((arm for arm, p in ARMS.items() if p == profile and arm.endswith('-pass')), None)
    if (arm is None or meta.get('lane') != lane or meta.get('teacher_free') is not (lane == 'scratch')
            or meta.get('source') != parent or not meta.get('audited_initial')):
        raise ValueError('Expected audited transfer from this full policy and lineage')
    args = meta['arguments']
    if (not args['forced_passes'] or not args['audited_initial'] or
            meta['validation_deals'] != validation_deals(args['games'], args['validation'], args['spread_validation'])):
        raise ValueError('Unexpected transfer settings')
    _, record = load(folder / 'student.pt', dict(base, profile=profile), 'cpu')
    if record['metadata'] != meta or record['step'] != args['epochs']:
        raise ValueError('Student does not match the completed training record')
    # Hash the shared deal schedule, never require identical sampled actions.
    # Matching output representations alone could pair different pilot policies.
    keys = ('0000.json', '../experiment.json', '../workload.json')
    inputs = {k: meta.get('inputs', {}).get(k) for k in keys}
    audit = meta['audited_initial']
    if (any(not isinstance(v, str) or len(v) != 64 for v in (*inputs.values(), meta.get('simulator')))
            or not audit.get('source_profile') or not audit.get('parent_games') or not meta.get('torch')):
        raise ValueError('Missing self-distillation source fingerprints')
    fit = {k: args[k] for k in ('games', 'validation', 'spread_validation', 'epochs', 'lr')}
    fit.update(inputs=inputs, simulator=meta['simulator'], torch=meta['torch'],
               source_profile=audit['source_profile'], parent_games=audit['parent_games'])
    return arm, fit


def run(args):
    torch.set_num_threads(2)
    base = schema(2, args.runtime)
    paths = {key: getattr(args, key) for key in (*LANES, 'past')}
    paths.update({k + '-student': args.students / k / 'student.pt' for k in LANES})
    frozen = {k: digest(p) for k, p in paths.items()}
    if len(set(frozen.values())) != len(paths):
        raise ValueError('Expected distinct players')
    ref = reference_hash()
    settings = [validate_student(args.students / lane, base, lane, frozen[lane]) for lane in LANES]
    if settings[0] != settings[1]:
        raise ValueError('Different training settings or profiles across lanes')
    arm, fit = settings[0]
    profiles = {'full': 'full', 'transfer': arm, 'student': arm}
    pairs = PAIRS
    if args.without_history:
        peers = [validate_student(args.without_history / lane, base, lane, frozen[lane]) for lane in LANES]
        if arm != 'v6-pass' or peers != [('v5-pass', fit)] * len(LANES):
            raise ValueError('Expected matching v5-pass and v6-pass fits on the same schedule')
        profiles.update({'transfer-v5': 'v5-pass', 'student-v5': 'v5-pass'})
        for lane in LANES:
            earlier = args.without_history / lane
            current = args.students / lane
            if (json.loads((earlier / 'study.json').read_bytes())['inputs'] !=
                    json.loads((current / 'study.json').read_bytes())['inputs']):
                raise ValueError('Different trajectories between student profiles')
            name = lane + '-student-v5'
            paths[name] = earlier / 'student.pt'
            frozen[name] = digest(paths[name])
        pairs += (('transfer-v5', 'full'), ('student-v5', 'transfer-v5'), ('student-v5', 'full'),
                  ('transfer', 'transfer-v5'), ('student', 'student-v5'))
    root = args.directory
    root.mkdir(parents=True, exist_ok=False)
    for label, profile in profiles.items():
        if not label.startswith('transfer'):
            continue
        for lane in LANES:
            name = lane + '-' + label
            candidate = root / (name + '.pt')
            transfer(paths[lane], candidate, base, ARMS[profile], lane == 'scratch')
            paths[name] = candidate
            frozen[name] = digest(candidate)
    if len(set(frozen.values())) != len(paths):
        raise ValueError('Expected distinct panel checkpoints')
    plan = dict(arguments=vars(args), frozen=frozen, reference=ref, compact=arm, profiles=profiles, fit=fit, pairs=pairs)
    (root / 'experiment.json').write_text(json.dumps(plan, indent=2, default=str), encoding='utf8')

    def verify():
        if ref != reference_hash() or any(digest(p) != frozen[k] for k, p in paths.items()):
            raise ValueError('Policy or reference changed during evaluation')

    results = []
    panels = {}
    for label in profiles:
        for lane in LANES:
            verify()
            name = lane + '-' + label
            current = evaluate_candidate(args, name, paths[lane if label == 'full' else name],
                                         profiles[label])
            if panels and current[0] != next(iter(panels.values()))[0]:
                raise ValueError('Different evaluation settings across panels')
            panels[lane, label] = current
            for new, old in pairs:
                if label not in (new, old) or (lane, new) not in panels or (lane, old) not in panels:
                    continue
                rows = list(contrast(panels[lane, old], panels[lane, new]))
                results.append(dict(lane=lane, before=old, after=new, rows=rows))
                print(json.dumps(dict(comparison=lane + '-' + new, against=old,
                                      paired=[r for r in rows if r['opponent'] in ('transfer', 'hard')])), flush=True)
    verify()
    (root / 'comparisons.json').write_text(json.dumps(results, indent=2, allow_nan=False), encoding='utf8')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('students', type=Path)
    p.add_argument('directory', type=Path)
    for role in (*LANES, 'past'):
        p.add_argument('--' + role, type=Path, required=True)
    p.add_argument('--without-history', type=Path,
                   help='Include matched v5-pass transfers and students alongside v6-pass')
    p.add_argument('--runtime', default='node')
    p.add_argument('--deals', required=True)
    p.add_argument('--games', type=positive, default=144)
    p.add_argument('--workers', type=positive, default=3)
    p.add_argument('--parallel', type=positive, default=72)
    run(p.parse_args())
