"""Frozen Runner history ablations. Development only. Never records training rows."""
import argparse
from collections import Counter
from contextlib import contextmanager
from functools import wraps
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive, require_script, runtime_command
from controls import runtime_identity
from workers import WorkerPool, rollout

LANES = ('scratch', 'imitation')
OPPONENTS = ('medium', 'guarded', 'past', 'hard')
TRANSFER = OPPONENTS[:-1]
# Values say which projected history fields survive, in order (age, runs).
ARMS = {'v5': (False, False), 'age': (True, False), 'runs': (False, True), 'v6': (True, True)}
CONTROL = 'hard-runner'
LIMIT = 6000
SEED = 17


def masked(row, age, runs):
    """Remove only fields supplied by RunHistory.observe. No actions or labels change."""
    import numpy as np
    n, m = map(int, row[:2])
    if (n < 1 or m < 1 or len(row) != 52 + n * 33 + m * 36
            or tuple(row[2:5]) != (-1, 0, 1) or np.any(row[-n:] != -1)):
        raise ValueError('Expected an unlabelled compact Runner observation')
    out = row.copy()
    board = out[52:52 + 32*n].reshape(n, 32)
    if not age:
        board[board[:, 1] == 16, 17] = 0
    if not runs:
        out[4+28:4+32] = 0
        board[board[:, 1] == 14, 16:18] = 0
    return out


def driver_for(arm):
    """Endpoints use the actual v5/v6 encoders. Intermediate arms only subtract."""
    if arm in ('v5', 'v6', CONTROL):
        return rollout
    age, runs = ARMS[arm]

    @wraps(rollout)
    @contextmanager
    def driver(command, config, jobs, pool):
        from wire import words
        if (config.get('profiles') != {'net': 'manual-compact-6-pass'} or config.get('training')
                or not config['binary'] or any(j['runner'] != 'net' for j in jobs)):
            raise ValueError('Ablation requires isolated compact 6 Runner evaluation')
        with rollout(command, config, jobs, pool) as sim:
            class Filter:
                remaining = sim.remaining
                send = sim.send

                @staticmethod
                def receive(worker):
                    data = sim.receive(worker)
                    for item in data['batch']:
                        if item['pilot'] == 'net':
                            if item['side'] != 'runner':
                                raise ValueError('Unexpected challenger seat')
                            row = masked(words(item['row']), age, runs)
                            item['row'] = memoryview(row).cast('B')
                    return data

            yield Filter()
    return driver


def schedule(games, control=False):
    return [dict(index=i, corp=opponent, runner='hard' if control else 'net')
            for i in range(games) for opponent in OPPONENTS]


def development(runtime, games):
    """Bind to both public registrations. The diagnostic split never reaches a pilot."""
    program = """
import {createHash} from 'node:crypto'
import {matchups} from './decks.ts'
const hash = d => createHash('sha256').update(JSON.stringify([d.identity,Object.entries(d.cards).sort()])).digest('hex').slice(0,16)
const rows=[], width=matchups('dev').length
for (let i=0;i<COUNT;i++) {
  const [c,r]=matchups('dev',Math.floor(i/width))[i%width]
  rows.push({corp:c.identity,runner:r.identity,schedule:[c.name,r.name],lists:[hash(c),hash(r)],
    threat:!!(c.cards.end_of_the_line || c.cards.urtica_cipher)})
}
console.log(JSON.stringify(rows))
"""
    cmd = runtime_command(runtime)
    if Path(runtime).stem.lower() == 'node':
        cmd.append('--input-type=module')
    return json.loads(subprocess.check_output([*cmd, '-e', program.replace('COUNT', str(games))],
                                              cwd=Path(__file__).parent))


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def source_hash():
    from train import reference_hash
    h = hashlib.sha256(reference_hash().encode())
    for path in (Path(__file__), Path(__file__).parents[1]/'rust'/'corp_text.ts'):
        h.update(path.read_bytes().replace(b'\r\n', b'\n'))
    return h.hexdigest()


def write(path, data):
    with path.open('x', encoding='utf8') as stream:
        json.dump(data, stream, allow_nan=False, indent=2)


def run(args):
    import torch
    from arena import play
    from model import load, schema, HISTORY_PROFILE, TEXT_PROFILE

    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    torch.set_float32_matmul_precision('high')
    device = torch.device(args.device)
    runtime = runtime_identity(args.runtime)
    base = schema(2, runtime['executable'])
    config = dict(pool='dev', seed=args.deals, workers=args.workers, parallel=args.parallel,
                  runtime=runtime['executable'], binary=True, manual=True, headless=True,
                  version=2, maxSteps=LIMIT, deterministic=True, temperature=.6,
                  selective=False, runAudit=True)
    sources = {k: getattr(args, k) for k in (*LANES, 'past')}
    frozen = {k: digest(p) for k,p in sources.items()}
    if len(set(frozen.values())) != 3:
        raise ValueError('Expected three distinct checkpoints')
    pilots = {}
    for lane, path in sources.items():
        net, ckpt = load(path, base, device)
        if lane != 'past' and ckpt['metadata'].get('teacher_free') is not (lane == 'scratch'):
            raise ValueError('Incorrect challenger ancestry')
        if ckpt['config'].get('route_features'):
            raise ValueError('Expected ordinary full v2 weights')
        pilots[lane] = net.eval()
        del ckpt
    plan = dict(games=args.games, config=config, runtime=runtime, frozen=frozen, source=source_hash(),
                seed=SEED, arms=ARMS, device=str(device), torch=str(torch.__version__),
                hardware=torch.cuda.get_device_name() if device.type == 'cuda' else None,
                lineups=development(runtime['executable'], args.games))
    root = args.directory
    root.mkdir(parents=True, exist_ok=False)
    write(root/'experiment.json', plan)
    hashes = {'experiment.json': digest(root/'experiment.json')}
    with WorkerPool() as pool:
        for name, lane, arm in panels():
            start = time.monotonic()
            jobs = schedule(args.games, control=arm == CONTROL)
            networks = {'past': pilots['past']}
            if lane:
                # Only the schema selector changes. No optimizer, fitting or checkpoint writes.
                profile = (TEXT_PROFILE if arm == 'v5' else HISTORY_PROFILE) + '-pass'
                net = pilots[lane]
                net.spec = dict(base, profile=profile)
                networks['net'] = net
            torch.manual_seed(SEED)
            result, rows = play(config, jobs, networks, True, pool=pool, simulator=driver_for(arm))
            if rows:
                raise ValueError('Unexpected training data')
            checked(result, jobs, plan['lineups'])
            path = root / (name + '.jsonl')
            with path.open('x', encoding='utf8') as out:
                for job, game in zip(jobs, result, strict=True):
                    print(json.dumps(dict(panel=name, **job, outcome=game), allow_nan=False), file=out)
            hashes[path.name] = digest(path)
            print(json.dumps(dict(panel=name, games=len(result), seconds=round(time.monotonic()-start, 2))), flush=True)
    if (plan['source'] != source_hash() or any(digest(path) != frozen[k] for k, path in sources.items())
            or runtime_identity(args.runtime) != runtime):
        raise RuntimeError('Inputs changed. Discard this study.')
    write(root/'verified.json', hashes)


def panels():
    yield CONTROL, None, CONTROL
    for lane in LANES:
        for arm in ARMS:
            yield lane + '-' + arm, lane, arm


def checked(games, jobs, lineups):
    for i, (g, job) in enumerate(zip(games, jobs, strict=True)):
        roster = lineups[job['index']]
        if g['i'] != i or any(g[k] != roster[k] for k in ('schedule', 'lists', 'corp', 'runner')):
            raise ValueError('Unmatched opening or registration')
        if not (0 < g['steps'] <= LIMIT and isinstance(g['runAudit']['runs'], list)):
            raise ValueError('Incomplete run audit')
        if 'winner' not in g:
            if not (g['steps'] == g.get('step_cap') == LIMIT and 'reason' not in g and g['turns'] > 0):
                raise ValueError('Incomplete game')
        elif g['winner'] not in ('runner', 'corp') or not g.get('reason') or 'step_cap' in g:
            raise ValueError('Unexpected terminal result')


def load_results(root):
    hashes = json.loads((root/'verified.json').read_text(encoding='utf8'))
    def verified(file):
        payload = (root/file).read_bytes()
        if hashlib.sha256(payload).hexdigest() != hashes[file]:
            raise ValueError('Changed file ' + file)
        return payload
    plan = json.loads(verified('experiment.json'))
    if (plan['arms'] != {k:list(v) for k,v in ARMS.items()} or plan['config']['pool'] != 'dev'
            or not plan['config']['manual'] or plan['games'] != len(plan['lineups'])):
        raise ValueError('Expected the frozen manual development protocol')
    result = {}
    for name, _, arm in panels():
        jobs = schedule(plan['games'], control=arm == CONTROL)
        result[name] = games = []
        for job, raw in zip(jobs, verified(name+'.jsonl').splitlines(), strict=True):
            record = json.loads(raw)
            games.append(record.pop('outcome'))
            if record != dict(panel=name, **job):
                raise ValueError('Unexpected panel, pilot or opening')
        checked(games, jobs, plan['lineups'])
    return plan, result

def estimate(deltas):
    mean = statistics.mean(deltas)
    interval = None
    if len(deltas) > 1:
        half = 1.96*statistics.stdev(deltas)/math.sqrt(len(deltas))
        interval = [mean-half, mean+half]
    return dict(effect=mean, paired95=interval)


def outcomes(g):
    return (int(g.get('winner') == 'runner'), int(g.get('reason') == 'flatline'),
            int(g.get('winner') == 'corp' and g.get('reason') == 'points'),
            int('step_cap' in g))


def telemetry(games):
    """Commitments use visible snapshots. Missing targets stay outside the snapshot counts."""
    totals = Counter()
    for g in games:
        audit = g['runAudit']
        totals['runner_turns'] += audit['runnerTurns']
        visited = set()
        for run in audit['runs']:
            target = run['turn'], run['server']
            totals['runs'] += 1
            totals['repeats'] += target in visited
            visited.add(target)
            totals['accesses'] += run['accesses']
            totals['steals'] += run['steals']
            totals['points_stolen'] += run['stolenPoints']
            totals['flatlined_on_run'] += run['flatline']
            before = run.get('before')
            if before:
                totals['snapshots'] += 1
                totals['advanced'] += before['advancement'] > 0
                totals['tagged'] += before['tags'] > 0
                totals['last_click'] += before['clicks'] == 1
                totals['grip_sum'] += before['grip']
                totals['credit_sum'] += before['credits']
            if run.get('after'):
                totals['after_snapshots'] += 1
                totals['out_of_clicks_tagged'] += not run['after']['clicks'] and run['after']['tags'] > 0
    return dict(totals)


def effects(values):
    """Treat each opening as one independent unit, even against several opponents."""
    v5, age, runs, v6, hard = (values[a] for a in (*ARMS, CONTROL))
    def compare(*weights):
        return estimate([math.fsum(v*w for v,w in zip(row, weights, strict=True))
                         for row in zip(v5, age, runs, v6, hard, strict=True)])
    return dict(v6_minus_v5=compare(-1, 0, 0, 1, 0),
                age_only=compare(-1, 1, 0, 0, 0), runs_only=compare(-1, 0, 1, 0, 0),
                age_given_runs=compare(0, 0, -1, 1, 0), runs_given_age=compare(0, -1, 0, 1, 0),
                age_main=compare(-.5, .5, -.5, .5, 0), runs_main=compare(-.5, -.5, .5, .5, 0),
                interaction=compare(1, -1, -1, 1, 0), v6_minus_control=compare(0, 0, 0, 1, -1))


def summarize(plan, panels):
    """Effects are rates. Treat an opening, with all its opponents, as one cluster.

    Threat means a registered copy of End of the Line or Urtica Cipher.
    The split and family rows are exploratory and do not drive play.
    """
    width = len(OPPONENTS)
    groups = {'transfer': TRANSFER, **{op: [op] for op in OPPONENTS}}
    openings = list(range(plan['games']))
    slices = {'all': openings}
    for i, info in enumerate(plan['lineups']):
        slices.setdefault('listed_threat' if info['threat'] else 'other', []).append(i)
        for name in info['schedule']:
            slices.setdefault(name.rsplit('-',1)[0], []).append(i)
    result = dict(games=plan['games'], seed=plan['config']['seed'], protocol=plan['source'],
                  capped=sum('step_cap' in g for games in panels.values() for g in games), lanes={})
    for lane in LANES:
        by_arm = {a: panels[lane+'-'+a] for a in ARMS}
        by_arm[CONTROL] = panels[CONTROL]
        result['lanes'][lane] = breakdown = {}
        for segment, deals in slices.items():
            breakdown[segment] = scores = {}
            comparison = {}
            for label, opponents in groups.items():
                family = segment.startswith('dev-')
                if family and label not in ('transfer', 'hard'):
                    continue
                indices = [[i*width + OPPONENTS.index(o) for o in opponents] for i in deals]
                arms, pooled, risks = {}, {}, {}
                for name, panel in by_arm.items():
                    games = [panel[k] for ks in indices for k in ks]
                    y = [outcomes(g) for g in games]
                    wins, flatlines, points, caps = map(sum, zip(*y, strict=True))
                    row = dict(wins=wins, flatlines=flatlines, lost_points=points, caps=caps)
                    if not family:
                        row['telemetry'] = telemetry(games)
                    arms[name] = row
                    pooled[name] = [statistics.mean(outcomes(panel[k])[0] for k in ks) for ks in indices]
                    risks[name] = [statistics.mean(outcomes(panel[k])[1] for k in ks) for ks in indices]
                scores[label] = dict(deals=len(indices), games=len(indices)*len(opponents), results=arms,
                                     contrasts=effects(pooled), flatline_contrasts=effects(risks))
                if label in ('transfer', 'hard'):
                    comparison[label] = pooled
            scores['transfer']['minus_hard'] = effects({
                a: [t-h for t,h in zip(v, comparison['hard'][a], strict=True)]
                for a,v in comparison['transfer'].items()})
    return result


def show(report):
    def text(row):
        interval = row['paired95']
        return f"{100*row['effect']:+.1f}" + (f" [{100*interval[0]:+.1f}, {100*interval[1]:+.1f}]"
                                               if interval else '')
    if report['capped']:
        print('Incomplete study. Counted', report['capped'], 'caps as nonwins. No strength claim.')
    print('Wins in order v5 / age / runs / v6 / control. Paired percentage points and 95% intervals.')
    for lane, slices in report['lanes'].items():
        print(lane)
        for segment, groups in slices.items():
            if segment.startswith('dev-'):
                continue
            for label, row in groups.items():
                if segment != 'all' and label not in ('transfer', 'hard'):
                    continue
                counts = '/'.join(str(r['wins']) for r in row['results'].values())
                print(f"  {segment:14s} {label:8s} n={row['games']:4d} {counts:20s}",
                      'v6-v5', text(row['contrasts']['v6_minus_v5']))
                if label == 'transfer':
                    print('    treatment difference vs Hard', text(row['minus_hard']['v6_minus_v5']))
                if segment == 'all' and label in ('transfer', 'hard'):
                    print('   ', *(k+' '+text(row['contrasts'][k]) for k in ('age_main', 'runs_main', 'interaction')))
                    print('    flatlines', '/'.join(str(r['flatlines']) for r in row['results'].values()),
                          'scoring losses', '/'.join(str(r['lost_points']) for r in row['results'].values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(required=True, dest='mode')
    trial = sub.add_parser('run')
    trial.add_argument('directory', type=Path)
    for role in (*LANES, 'past'):
        trial.add_argument('--' + role, type=Path, required=True)
    trial.add_argument('--games', type=positive, default=144)
    trial.add_argument('--deals', default='history-split-a')
    trial.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    trial.add_argument('--runtime', default='node')
    trial.add_argument('--workers', type=positive, default=12)
    trial.add_argument('--parallel', type=positive, default=144)
    reporter = sub.add_parser('summary')
    reporter.add_argument('directory', type=Path)
    reporter.add_argument('--json', action='store_true')
    args = parser.parse_args()
    if args.mode == 'run':
        require_script(Path(__file__).with_name('sim.ts'))
        run(args)
    else:
        report = summarize(*load_results(args.directory))
        if args.json:
            print(json.dumps(report, allow_nan=False))
        else:
            show(report)


if __name__ == '__main__':
    main()
