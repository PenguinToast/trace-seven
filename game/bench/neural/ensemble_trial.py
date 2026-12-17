"""Compare each frozen parent with two equal-weight pools, on fresh development deals."""
import argparse
import json
from pathlib import Path
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel
from collect import positive
from controls import ensemble_identity
from curve import compare_panels
from scorecard import FINAL
from train import reference_hash


def read_inputs(args):
    hashes = {}
    schema = None
    for name in ('scratch', 'imitation', 'past'):
        file = getattr(args, name)
        hashes[name] = panel.digest(file)
        state = torch.load(file, map_location='cpu', weights_only=True, mmap=True)
        spec = state['schema']
        if (spec.get('version') != 2 or spec.get('profile') or
                (schema is not None and spec != schema)):
            raise ValueError('Expected matching full v2 checkpoints')
        if name != 'past' and state['metadata'].get('teacher_free') is not (name == 'scratch'):
            raise ValueError('Check the ancestry of ' + name)
        schema = spec
    return dict(hashes, reference=reference_hash(), runtime=panel.digest(args.runtime))


def summarize(folder, games, pooled, warm):
    """Exclude any cold control simulations from candidate timing."""
    logs = {}
    for opponent in FINAL:
        rows = [json.loads(line) for line in (folder / (opponent + '.log')).read_text().splitlines()]
        cache, = [r for r in rows if 'control_cache_hits' in r]
        controls = games if opponent == 'hard' else 2 * games
        arenas = [r['arena'] for r in rows if 'arena' in r]
        if (cache['control_cache_hits'] != (controls if warm else 0)
                or cache['control_games'] != controls or cache['challenger_games'] != 2 * games
                or len(arenas) != (1 if warm else 2) or arenas[-1]['games'] != 2 * games):
            raise ValueError('Unexpected number of control or challenger games')
        record = dict(arena=arenas[-1], cache=cache)
        if pooled:
            record['disagreement'], = [r['disagreement'] for r in rows if 'disagreement' in r]
        logs[opponent] = record
    return logs


def run(args):
    pins = read_inputs(args)
    parents = ('scratch', 'imitation')
    methods = ('logits', 'probabilities')
    expected = {p: pins[p] for p in parents}
    for method in methods:
        expected[method] = ensemble_identity(method, pins['scratch'], pins['imitation'], pins['past'])['checkpoint']
    output = args.directory
    common = ['--past', str(args.past), '--runtime', str(args.runtime), '--deals', args.deals,
              '--games', str(args.games), '--parallel', str(args.parallel), '--workers', str(args.workers),
              '--sample', '--temperature', '.6', '--deterministic', '--binary', '--headless', '--profile']
    if getattr(args, 'run_audit', False):
        common.append('--run-audit')
    plan = dict(pins=pins, expected=expected, common=common, primary='logits', opponents=FINAL)
    output.mkdir(parents=True, exist_ok=False)
    (output / 'trial.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    profiles, comparisons = {}, {}
    for name, digest in expected.items():
        path = output / name
        cmd = [str(path), '--checkpoint', str(args.imitation if name == 'imitation' else args.scratch), *common]
        if name in methods:
            cmd += ['--ensemble', name, str(args.imitation)]
        print(json.dumps(dict(arm=name, cmd=cmd)), flush=True)
        start = time.perf_counter()
        panel.run(panel.arguments(cmd))
        elapsed = time.perf_counter() - start
        settings = json.loads((path / 'report.json').read_bytes())['settings']
        if (read_inputs(args) != pins or settings['checkpoint'] != digest or settings['past'] != pins['past']
                or settings['reference'] != pins['reference'] or settings['deals'] != args.deals):
            raise ValueError('Trial changed during evaluation')
        profiles[name] = dict(wall_s=elapsed, opponents=summarize(path, args.games, name in methods, name != 'scratch'))
        for parent in parents:
            if name == parent:
                break
            comparison = compare_panels(path, output / parent)
            if comparison['treatment'] != 'checkpoint':
                raise ValueError('Expected matched panels')
            comparisons[name + '-vs-' + parent] = comparison
            print(json.dumps(dict(arm=name, baseline=parent, paired=comparison['rows'])), flush=True)
    result = dict(plan=plan, profiles=profiles, comparisons=comparisons)
    (output / 'results.json').write_text(json.dumps(result, indent=2, allow_nan=False), encoding='utf8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    for label in ('scratch', 'imitation', 'past', 'runtime'):
        parser.add_argument('--' + label, type=Path, required=True)
    parser.add_argument('--deals', required=True)
    parser.add_argument('--games', type=positive, default=144)
    parser.add_argument('--run-audit', action='store_true', help='retain Runner diagnostics for all four arms')
    parser.add_argument('--parallel', type=positive, default=144)
    parser.add_argument('--workers', type=positive, default=2)
    run(parser.parse_args())
