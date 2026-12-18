"""Offline checks of terminal teacher-free Width archives.

The caller supplies a verified queue recipe, attempt-scoped terminal SHA and
evaluation source hash. The worker checks model internals. Here checkpoints
are opaque bytes, including the independently initialized step-zero policy.
The training clock spans the first trainer launch through the final panel
launch. A resumed job missing earlier launch records cannot supply this clock.
"""
from copy import deepcopy
import json
import math
from pathlib import Path, PurePosixPath
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from context_replicates import change, snapshot
from controls import control_checksum
from critic_throughput import _block
from dual_report import require
from fork_curve import panel, read, rollouts
from latent_replicates import GROUPS, results
from scale import assignments, schedule, stats
from scorecard import FINAL, SIDES, evaluate, paired


END, BLOCK = 32768, 2048
PARAMETERS = {192: 2610307, 256: 4496211}
SOURCE = PurePosixPath('width-source/bench/neural')
RIVAL = '.neural/long-d/imitation-049152.pt'


def _timeline(log, name):
    records = [json.loads(line) for line in log.splitlines() if line.startswith('{')]
    runs = [r for r in records if 'command' in r]
    expected = ['panel.py'] + ['train.py'] * (END // BLOCK) + ['panel.py']
    require([PurePosixPath(r['command'][3]).name for r in runs] == expected
            and all(math.isfinite(r['time']) and r['time'] > 0 for r in runs)
            and all(a['time'] < b['time'] for a, b in zip(runs, runs[1:])),
            'Missing, restarted or out-of-order Width launches')
    directory = PurePosixPath(runs[0]['log']).parent
    require(directory.is_absolute() and directory.parts[-2:] == ('.neural', name)
            and '..' not in directory.parts, 'Unexpected Width directory')
    summaries = [r for r in records if 'scheduled' in r]
    require(len(summaries) == END // BLOCK, 'Incomplete Width block summaries')
    return directory, runs, summaries


def _protocol(root, directory, recipe, initial):
    expected = deepcopy(recipe)
    f = expected['fixed']
    width = f['config']['width']
    require(width in PARAMETERS and f['config'] == dict(width=width, depth=3, mechanics=True)
            and f['training'] in ('width-a', 'width-b')
            and directory.name == f"{f['training']}-scratch-w{width}" and f['lane'] == 'scratch'
            and f['evaluation'] == 144 and f['eval_every'] == END
            and expected['steps'] == list(schedule(END, BLOCK, lane='scratch', eval_every=END)),
            'Unexpected Width treatment or schedule')
    # The path and serialization digest are worker-specific. Bind both to
    # independently observed bytes and locations, never trust a self-report.
    f['runtime']['executable'] = str(directory.parent.parent / 'bun')
    f['width_start']['sha256'] = initial
    require(f['width_start'] == dict(recipe='neutral-v1', seed=f['training_seed'], sha256=initial)
            and json.dumps(read(root / 'experiment.json'), sort_keys=True)
            == json.dumps(expected, sort_keys=True), 'Unexpected Width manifest or initialization')
    return expected


def _launch(directory, fixed, step, launch, log):
    start, end, past = (step[k] for k in ('start', 'end', 'past'))
    require(re.fullmatch(rf'scratch-{end:06d}\.\d+\.log', log)
            and launch['log'] == str(directory / log), 'Wrong block log')
    script = directory.parent / SOURCE / 'train.py'
    flags = (f"-B -u {script} ppo --output {(directory / log).with_suffix('.pt')} "
             f"--games {fixed['games']} --iterations {BLOCK // fixed['games']} --pool varied "
             f"--curriculum {step['curriculum']} --deals {fixed['training']} --start {start} "
             f"--seed {fixed['training_seed']} --matched --profile --beliefs --selective "
             f"--width {fixed['config']['width']} --depth 3 --workers {fixed['workers']} "
             f"--parallel {fixed['parallel']} --batch {fixed['batch']} --lr {step['lr']} "
             "--entropy 0.003 --gae 0.8 --value-lambda 0.95 --kl-penalty 0.2 --runtime bun --groups 1 "
             "--binary --headless --deterministic --bf16 --cuda-graphs --resident --registration-prefix "
             "--bucket --persistent --ordinary-beliefs --progress 0.0 --progress-start 0 --fade 8192 "
             f"--teacher-free --checkpoint {directory}/scratch-{start:06d}.pt").split()
    if not start:
        flags.append('--reset-optimizer')
    if past:
        flags.extend(['--opponent', 'league', '--past', f'{directory}/scratch-{past:06d}.pt'])
    require(launch['command'][1:] == flags, 'Unexpected Width trainer command')


def _training(root, directory, experiment, hashes, runs, summaries, phases=None):
    fixed = experiment['fixed']
    parameters = PARAMETERS[fixed['config']['width']]
    blocks, schedules = [], []
    prior = 0
    for step, launch, following, summary in zip(experiment['steps'], runs[1:-1], runs[2:], summaries, strict=True):
        start, end, past = (step[k] for k in ('start', 'end', 'past'))
        record = read(root / f'scratch-{end:06d}.json')
        _launch(directory, fixed, step, launch, record['log'])
        lines = (root / record['log']).read_text('utf8').splitlines()
        logs = [json.loads(line) for line in lines if line.startswith('{')]
        header, metadata = logs[:2]
        require(header['parameters'] == parameters and header['prints'] == 613
                and header['prior_choices'] == prior and header['device'] not in ('', 'cpu')
                and metadata == dict(teacher_free=True, games=start, used_past_style=False,
                                     used_past_ice_style=False, belief_mode='shared',
                                     progress_schedule=dict(initial=0., fade=8192, start=0),
                                     used_progress=False, used_handicap=False),
                'Wrong learner size, history or teacher-free header')
        expected = dict(stats(lines, gae=.8), **step, log=record['log'], sha256=hashes[end],
                        parent_sha256=hashes[start])
        if past:
            expected['past_sha256'] = hashes[past]
        require(record == expected == summary and record['assignments'] == assignments(fixed, step)
                and record['scheduled'] == BLOCK and 0 <= record['incomplete'] <= .005 * BLOCK
                and math.isfinite(record['max_kl']), 'Unmatched block metrics, assignments or checkpoint ancestry')
        block = _block(logs, record, launch['time'], following['time'], fixed['games'])
        if phases is not None:
            from training_phases import width_windows
            phases.extend(width_windows(logs, block))
        prior += 2 * block['choices']
        blocks.append(block)
        schedules.extend(record['assignments'])
    wall = runs[-1]['time'] - runs[1]['time']
    completed = sum(b['completed'] for b in blocks)
    return dict(games=END, completed=completed, incomplete=END-completed, wall_s=wall,
                games_per_hour=END*3600/wall, completed_per_hour=completed*3600/wall,
                trainer_s=sum(b['seconds'] for b in blocks), choices=sum(b['choices'] for b in blocks),
                blocks=blocks, checkpoints=hashes, assignments=schedules,
                rollout_hashes=rollouts(root, experiment, 'scratch', verify_context=True))


def _panel(root, directory, fixed, reference, launch, n, checkpoint):
    info = read(root / f'scratch-{n:06d}-dev.json')
    stem = info['report']
    require(re.fullmatch(rf'scratch-{n:06d}-panel-\d+', stem), 'Invalid panel directory')
    target = directory / stem
    weights = directory / f'scratch-{n:06d}.pt'
    cache = f".neural/{fixed['training']}-controls"
    grid = (f"--games 144 --deals {fixed['training']}-development "
            f"--workers {fixed['workers']} --parallel {fixed['parallel']}")
    script = directory.parent / SOURCE / 'panel.py'
    flags = (f"-B -u {script} {target} --checkpoint {weights} --past {directory.parent.parent / RIVAL} "
             f"{grid} --sample --selective --profile --runtime bun --groups 1 --binary --headless "
             f"--deterministic --temperature 0.6 --control-cache {cache}").split()
    require(launch['log'] == str(target.with_suffix('.log')) and launch['command'][1:] == flags,
            'Unexpected Width panel command')
    folder, rows, field, games = panel(root, fixed, 'scratch', n, checkpoint)
    common = (f"--pool dev --checkpoint {weights} {grid} --baseline hard --runtime bun --groups 1 "
              f"--control-cache {cache} --temperature 0.6 --sample --selective --binary --profile "
              "--headless --deterministic").split()
    require(read(folder / 'plan.json') == dict(opponents=list(FINAL), common=common,
                                               past=fixed['rival'], checkpoint=checkpoint)
            and field[0]['reference'] == reference and field[0]['runtime'] == 'bun'
            and field[0]['max_steps'] == 3000 and not field[0].get('profiles'),
            'Wrong development field or panel plan')
    report = evaluate(rows, games=144, details=True)
    overview = dict(lane='scratch', end=n, report=stem, seats={
        s: dict(hard=report['seats'][s]['by_opponent']['hard'], transfer=report['seats'][s]['transfer'])
        for s in SIDES})
    if report.get('capped_nonwins'):
        overview['capped_nonwins'] = report['capped_nonwins']
    require(info == overview and read(folder / 'report.json') == report, 'Panel summaries disagree with outcomes')
    # Hash the complete opening outcomes (including steps), independent of
    # checkpoint SHA, worker path, control cache hits and JSONL row order.
    return field, games, control_checksum(reference, rows)


def trial(attempt: Path, name: str, sha: str, recipe: dict, reference: str, *, phases=None):
    require(re.fullmatch(r'width-[ab]-scratch-w(192|256)', name), 'Unknown Width job')
    root, checkpoints, log = snapshot(attempt, name, sha, max_checkpoints=17, max_mib=1200,
                                      metrics_mib=64, checkpoint_mib=64)
    directory, runs, summaries = _timeline(log, name)
    files = {n: str(root.name / f'scratch-{n:06d}.pt') for n in range(0, END + 1, BLOCK)}
    require(set(checkpoints) == set(files.values()), 'Missing or unexpected Width checkpoint')
    hashes = {n: checkpoints[file] for n, file in files.items()}
    experiment = _protocol(root, directory, recipe, hashes[0])
    fixed = experiment['fixed']
    width = fixed['config']['width']
    require(len(set(hashes.values())) == len(files) and not set(hashes.values()) & {fixed['imitation'], fixed['rival']},
            'Repeated or foreign learner checkpoint')
    training = _training(root, directory, experiment, hashes, runs, summaries, phases)
    field, initial, opening = _panel(root, directory, fixed, reference, runs[0], 0, hashes[0])
    other, final, _ = _panel(root, directory, fixed, reference, runs[-1], END, hashes[END])
    require(other == field, 'Development lineup or control results changed')
    curve = []
    for n, games in ((0, initial), (END, final)):
        seconds = training['wall_s'] if n else 0.
        rows = results(initial, games, seconds or 1.)
        if not n:
            for row in rows:
                row['pp_per_training_hour'] = None
        curve.append(dict(end=n, training_s=seconds, capped=sum(len(d.capped) for d in games), rows=rows))
    report = dict(name=name, seed=fixed['training'], training_seed=fixed['training_seed'], width=width,
                  parameters=PARAMETERS[width], training=training, curve=curve)
    common = {k: v for k, v in fixed.items() if k not in ('config', 'runtime', 'width_start')}
    common['runtime'] = {k: v for k, v in fixed['runtime'].items() if k != 'executable'}
    return report, dict(common=common, field=field, opening=opening, initial=initial, final=final)


def efficiency(a, b, seat, rivals, baseline_s, fork_s):
    """Average gain per training hour from a matched start on one complete dev grid.

    Use one contrast per opening, keeping all rivals together. Condition on
    the observed clocks and training seeds. Dropping a whole row or column
    tests sensitivity to a single family, without assigning it a p-value.
    """
    from scorecard import Z

    require(all(math.isfinite(v) and v > 0 for v in (baseline_s, fork_s)), 'Invalid training clocks')
    keys = [(('net', r) if seat == 'corp' else (r, 'net')) for r in rivals]
    controls = [(('hard', r) if seat == 'corp' else (r, 'hard')) for r in rivals]
    rates, gains, grid = [], [], []
    panels = (a['initial'], b['initial'], a['final'], b['final'])
    for deals in zip(*panels, strict=True):
        original = deals[0]
        require(all((d.labels, d.identities, d.lists) == (original.labels, original.identities, original.lists)
                    and all(d.winners[k] == original.winners[k] for k in controls) for d in deals[1:])
                and all(original.winners[k] == deals[1].winners[k] for k in keys), 'Unmatched openings')
        start, _, left, right = (sum(d.winners[k] == seat for k in keys) for d in deals)
        rates.append((right - start) * (3600 / fork_s) - (left - start) * (3600 / baseline_s))
        gains.append(right - left)
        grid.append(original.families)

    n = len(grid)
    families = [sorted({pair[i] for pair in grid}) for i in range(2)]
    require(n == len(set(grid)) == 144 and all(len(group) == 12 for group in families),
            'Expected the entire 12 by 12 development grid')
    scale = 100 / len(keys)
    mean = math.fsum(rates) / n
    half = Z * math.sqrt(math.fsum((v - mean)**2 for v in rates) / (n * (n - 1)))
    deleted = {}
    for i, group in enumerate(families):
        deleted[SIDES[i]] = {
            family: scale * sum(v for pair, v in zip(grid, gains) if pair[i] != family) / (n - 12)
            for family in group
        }
    return dict(difference_pp_per_training_hour=mean * scale,
                paired95_pp_per_training_hour=[(mean-half) * scale, (mean+half) * scale],
                omit_family_pp=deleted)


def compare(before_tuple, after_tuple):
    before, a = before_tuple
    after, b = after_tuple
    require((before['width'], after['width']) == (192, 256) and a['common'] == b['common']
            and before['training']['assignments'] == after['training']['assignments'],
            'Expected one matched 192 versus 256 Width pair')
    require(not set(before['training']['checkpoints'].values()) & set(after['training']['checkpoints'].values()),
            'Shared learner weights across widths')
    require(before['training']['rollout_hashes'][0] == after['training']['rollout_hashes'][0],
            'First training rollout differs')
    require(a['field'] == b['field'] and a['opening'] == b['opening'],
            'Development controls, assignments or opening outcomes differ')
    rows = []
    for seat in SIDES:
        for group, rivals in GROUPS.items():
            start, left, right = [paired(pop, seat, rivals) for pop in (a['initial'], a['final'], b['final'])]
            rows.append(dict(seat=seat, group=group, games=left['games'], initial=start['wins'],
                             baseline=left['wins'], fork=right['wins'], hard_control=left['hard_wins'],
                             **change(b['final'], a['final'], seat, rivals),
                             **efficiency(a, b, seat, rivals, before['training']['wall_s'],
                                          after['training']['wall_s'])))
    return dict(seed=before['seed'], training_seed=before['training_seed'], baseline=192, fork=256,
                same_initial_rollout=True, same_initial_outcomes=True, rows=rows)
