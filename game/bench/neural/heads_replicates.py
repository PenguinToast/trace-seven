"""Read a completed Heads B/C or Rate B/C development pair locally.

From game/: python -B bench/neural/heads_replicates.py .neural/cloud-heads-e117/attempt-...
    --controller PATH/TO/dual.log [--json]
For Rate use .neural/cloud-rate-e173c/attempt-... and its after18.log.

The operator's receipts and frozen input package are the trust boundary.
Model and optimizer bytes are hashed, never deserialized. The worker checks
the internal model configuration, optimizer groups and finite parameters.
Paired intervals condition on a single training seed. The two seeds have no
pooled interval. Timing covers accepted training segments, including startup
and repair, excluding evaluation, lost work, downtime and remote backups.
"""
import argparse
from dataclasses import dataclass
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_handoff
import group_clock
from controller_log import launches
from curve import difference, family_effects
from dual_pair_report import checked_round, same_time
from dual_report import digest, require
from scorecard import FINAL, SIDES, TRANSFER, evaluate, load, paired
from selfplay_cost import check_epochs, cost
import snapshot_delta as archive


@dataclass(frozen=True)
class Study:
    root: str
    key: str
    seeds: dict
    rounds: int
    exe: str
    arms: dict
    manifest: str  # Canonical [jobs, lanes, files].
    launch: str    # Dual signature including the recovery shims.
    reference: str  # Frozen train.reference_hash() in Linux path order.

    @property
    def treatment(self):
        _, treatment = self.arms
        return treatment


HEADS = Study(
    'cloud-heads-e117', 'heads', {'heads-b': 71, 'heads-c': 89}, 8, '.neural/progress-e116b',
    {'control': {}, 'attention': {'action_attention_lr': .0003}},
    '52ed1e80789ab12db3fada86f4d13bac97f08b67604f1d17250c2619047f58cd',
    'f60530461043db9a518bc638ee90451241df00033e618a0d94dae2641ce8ff8b',
    '7c2839c476ac6c008d658b656fb2b4c80e27f23116daf37afc5a700db4d65b5d')
RATE = Study(
    'cloud-rate-e173c', 'rate', {'rate-b': 211, 'rate-c': 223}, 16, '.neural/progress-e174',
    {'control': {'lr': 3e-6}, 'higher': {'lr': 1e-5}},
    '13d254477a75899dffea522d99faa7c707afe70c667491288c13ec6db3b9235d',
    '857395124926b7c76d2f0638149562fc14249b60471be36aa2f438d8e22fc5a2',
    'd342a7b0cce4ae616d62062117a40f4e652e84e9d9ef39bafe51124c6a18d0a5')
RATE_LONG = Study(
    'cloud-rate-e236', 'rate', {'rate-d': 337, 'rate-e': 347}, 32, RATE.exe, RATE.arms,
    '624f3fbc254bdec802a0d931d344d80a1f19be2f0615aaf27888ca25777feb9f',
    '28229acc02de428ede467fbbb78dbbae4b8a98d70924a79f5054f7ea2f70e172', RATE.reference)
LONG_WORKLOADS = {
    'rate-d': 'd2d290a57c574c00ab876837146fbdb654494d16c4f853ec14f16ade93f2d072',
    'rate-e': '3389fcdeef5617b1fb571689709b9c1aa14bd301311ed282eab0e42d18c5ceee',
}
STUDIES = {s.root: s for s in (HEADS, RATE, RATE_LONG)}
RANGE_JOBS = ('range-a', 'range-b')
SUSTAINED_JOBS = ('span-a', 'span-b', *RANGE_JOBS)
PROFILE = 'manual-compact-6-pass'
GAMES = 144


def plan(root, *, study=None):
    study = study or STUDIES[root.name]
    require(root.name == study.root, 'Unexpected queue')
    inputs = [json.loads((root / (k + '.json')).read_bytes()) for k in ('jobs', 'lanes', 'files')]
    jobs, _, files = inputs
    canonical = json.dumps(inputs, sort_keys=True, separators=(',', ':')).encode()
    require(digest(canonical) == study.manifest, 'Changed plan, assignments or inputs')
    with (root / 'inputs.tar.gz').open('rb') as source:
        require(hashlib.file_digest(source, 'sha256').hexdigest() == jobs['inputs'], 'Changed frozen archive')
    return jobs['jobs'], files


def receipts(controller, attempt, *, study=None):
    # Unlike an ABBA benchmark, both native arms have committed rounds.
    # A restored terminal object is announced with zero *new* markers.
    study = study or STUDIES[attempt.parent.name]
    require(attempt.parent.name == study.root, 'Unexpected attempt directory')
    active = pinned = False
    result = {}
    for line in launches(controller):
        if line.startswith('dual plan '):
            active = False
            pinned = line.split() == ['dual', 'plan', study.root, study.launch]
        elif line.startswith('attempt '):
            active = re.split(r'[/\\]', line[8:].strip())[-1] == attempt.name
            if active:
                require(pinned, 'Unexpected dual plan signature')
        elif active:
            # Device lines from the parallel launch may share one line.
            for slot, job in re.findall(r'device (\d+) (\S+)', line):
                if job in study.seeds:
                    require(int(slot) == list(study.seeds).index(job), 'Wrong device slot')
            fields = line.split()
            if len(fields) >= 2 and fields[0] in study.seeds and fields[1] == 'completed':
                name = fields[0]
                require(len(fields) == 6 and name not in result and int(fields[2]) > 0
                        and int(fields[3]) in (0, len(study.arms) * study.rounds) and re.fullmatch('[0-9a-f]{64}', fields[4]),
                        'Duplicate or incomplete terminal receipt for ' + name)
                result[name] = fields[4]
    require(result.keys() == study.seeds.keys(), 'Missing terminal receipts for the requested attempt')
    return result


def read_archive(path, job, expected, *, cache_hashes=None, extended=False, stamps=None, curve=False):
    """Bounded regular GNU/PAX members. Retain only small local evidence."""
    prefix = job['outputs'][0] + '/'
    roots = tuple(path+'/' for path in job['outputs'])
    require(len(roots) in (1, 2) and (cache_hashes is None or len(roots) == 2),
            'Expected a training directory and optional separate controls')
    hashes, files, seen = {}, {}, set()
    # The longer Rate pair has 64 optimizer checkpoints and a 13 MB schedule.
    # The two 40-round schedules need more space even when an E449
    # terminal archive retains just the scored checkpoints.
    # Only the E542, E712 and E851 window jobs can carry the longer schedules. Do not
    # raise the per-member limits for checkpoints or ordinary runs.
    span = curve and extended and job['name'] in (*SUSTAINED_JOBS, 'circuit-a', 'circuit-b', 'relay-a', 'relay-b', 'stride-a', 'stride-b', 'credit-a', 'credit-b', 'cache-a', 'cache-b', 'sweep-a', 'sweep-b', 'sustain-a', 'sustain-b', 'grow-a', 'grow-b', 'reach-a', 'reach-b', 'ascent-a', 'ascent-b', 'summit-a', 'summit-b', 'traverse-a', 'traverse-b', 'advance-a', 'advance-b', 'voyage-a', 'voyage-b')
    if span:
        require(job['args'][1:4] == ['.neural/'+job['name'], '--window-curve', '240']
                and prefix == job['args'][1]+'/', 'Invalid span archive')
    require(not curve or span or (extended and job['name'] in ('curve-a', 'curve-b', 'ppo-428-a', 'ppo-428-b',
                                                       'window-a', 'window-b', 'late-a', 'late-b', 'tail-a', 'tail-b',
                                                       'mix-a', 'mix-b', 'warm-a', 'warm-b',
                                                       'peer-a', 'peer-b', 'peer-c', 'peer-d',
                                                       'trace-a', 'trace-b', 'order-a', 'order-b',
                                                       'switch-a', 'switch-b', 'group-a', 'group-b',
                                                       'phase-a', 'phase-b',
                                                       'baseline-a', 'baseline-b',
                                                       'tiling-a', 'tiling-b',
                                                       'shared-a', 'shared-b',
                                                       'mechanics-a', 'mechanics-b',
                                                       'balance-a', 'balance-b',
                                                       'cost-a', 'cost-b',
                                                       'interaction-a', 'interaction-b',
                                                       'stream-a', 'stream-b',
                                                       *group_clock.PILOT_JOBS,
                                                       'frontier-a', 'frontier-b',
                                                       'soft-a', 'soft-b', 'pairing-a', 'pairing-b')),
            'Unexpected curve archive')
    archive_limit = (8192 if span else 3072 if curve else 2560 if extended else 1280) << 20
    remaining = (3072 if span else 320 if curve else 256 if extended else 128) << 20
    source = {}
    with archive._input(path, source=source) as stream:
        require(source['source_sha256'] == expected, 'Wrong terminal archive digest')
        while True:
            block = archive._read(stream, 512)
            if block == bytes(512):
                tail = stream.read(10241)
                require(512 <= len(tail) <= 10240 and not any(tail) and stream.tell() % 10240 == 0,
                        'Invalid tar trailer')
                break
            entry, _ = archive._header(stream, block)
            path = entry.name
            workload = path in (prefix+'lane0-workload.json', prefix+'lane1-workload.json')
            require(path not in seen and len(seen) < (8192 if span else 2048)
                    and entry.size <= (160 if span and workload else 64) << 20
                    and stream.tell() + entry.size <= archive_limit and (
                        path == f"reports/{job['name']}.log" or (
                            path.startswith(roots)
                            and re.fullmatch(r'\.neural/(?:[\w-][.\w-]*/)*[\w-][.\w-]*\.(pt|jsonl?|log)', path))),
                    'Unexpected, duplicate or oversized output')
            seen.add(path)
            key = path.removeprefix(prefix)
            if stamps is not None and path.startswith(prefix):
                stamps[key] = entry.mtime
            if path.startswith(prefix) and not key.endswith('.pt'):
                remaining -= entry.size
                limit = 16 if extended and key == 'workload.json' else 8
                if curve and workload:
                    limit = 160 if span else 24
                elif span and key in ('lane0.log', 'lane1.log'):
                    limit = 64
                elif span and (key.endswith('.ready.json') or key == 'window.json'):
                    limit = 1
                require(entry.size <= limit << 20 and remaining >= 0, 'Oversized metrics')
                files[key] = archive._read(stream, entry.size)
                hashes[key] = digest(files[key])
            else:
                h = hashlib.sha256()
                archive._copy(stream, entry.size, h.update)
                if path.startswith(prefix):
                    require(entry.size > 0, 'Missing checkpoint bytes')
                    hashes[key] = h.hexdigest()
                elif cache_hashes is not None and path.startswith(roots[1]):
                    cache_hashes[path.removeprefix(roots[1])] = h.hexdigest()
            require(not any(archive._read(stream, -entry.size % 512)), 'Bad member padding')
    require(f"reports/{job['name']}.log" in seen, 'Missing worker log')
    return files, hashes


def workload(raw, name, study=HEADS, *, links=None, strict=False):
    require(links in (('current', 'structured') if study.key == 'runs' else (None, 'access', 'current')),
            'Unknown link profile')
    # Check the envelope in the same parse as the 100 MB span schedules.
    schedule = json.loads(raw)
    require(not strict or set(schedule) == {'rounds'}, 'Unexpected training workload fields')
    rounds = schedule['rounds']
    require(len(rounds) == study.rounds, 'Unexpected number of updates')
    for i, r in enumerate(rounds):
        require(set(r) == {'seed', 'games', 'pairs', 'parallel'} and r['seed'] == f'{name}/{i}/0'
                and r['parallel'] == 128 and r['games'] == len(r['pairs']) == 432
                and all(len(pair) == 2 for pair in r['pairs'])
                and len({k for pair in r['pairs'] for deck in pair for k in (deck['identity'], *deck['cards'])}) == 613,
                'Unexpected registration or training seed')
        r.update(parallel=384, forced_passes=True, live_ice=True, subroutines=True, captions=True)
        if links:
            r['access_links'] = True
            if links in ('current', 'structured'):
                r['current_links'] = True
            if links == 'structured':
                r['structured_runs'] = True
        r.update(run_history=True, mode='policy', warmup=0)
    return rounds


def training(files, hashes, queue, arm, performance, rounds, seed, study=HEADS, *, profile=PROFILE):
    root = queue['args'][0]
    treatment = study.arms[arm]
    rate = treatment.get('lr', 3e-6)
    links = study.key in ('links', 'runs')
    structured = study.key == 'runs' and arm == 'structured'
    overlap = study.key == 'rate' or links
    initial = arm + '.pt' if links else 'scratch.pt'
    cmd = [root + '/workload.json', root + '/' + arm, '--checkpoint', root + '/' + initial,
           '--runtime', 'bun', '--exe', study.exe, '--captions', '--forced-passes',
           '--stream-audit', '--repair-mismatches', '--audit-workers', '12', '--parallel', '384',
           '--iterations', str(study.rounds), '--lr', str(rate), '--kl-penalty', '0.2', '--entropy', '0.003',
           '--length', '16', '--batch', '1024', '--seed', str(seed), '--epochs', '2', '--resident',
           '--device', 'cuda', '--persistent-audit',
           *(['--overlap-credit', '--catalogue-padding'] if overlap else []),
           '--defer-hashes', '--packed-rollout', *([] if links else ['--run-history']),
           '--bf16', '--cuda-graphs', '--compact-graphs']
    if links:
        cmd.append('--structured-runs' if structured else '--' + arm + '-links')
    if 'action_attention_lr' in treatment:
        cmd.extend(['--action-attention-lr', str(treatment['action_attention_lr'])])
    identity = dict(args=cmd, worker=queue['worker'], torch=queue['torch'], experiment=hashes['experiment.json'],
                    workload=hashes['workload.json'], initial=hashes[initial])
    config = json.loads(files[arm + '/args.json'])
    require(config.pop('output') == cmd[1] and config['workload'] == cmd[0] and config['checkpoint'] == cmd[3]
            and config['checkpoint_sha256'] == identity['initial'] and config['workload_sha256'] == identity['workload']
            and config.pop('lr') == rate and config['epochs'] == 2 and config['seed'] == seed
            and config['iterations'] == len(rounds) == study.rounds and config['parallel'] == 384
            and config['profile'] == profile
            and all(config[k] is True for k in ('stream_audit', 'persistent_audit', 'repair_mismatches', 'resident'))
            and all(config.get(k, False) is overlap for k in ('overlap_credit', 'catalogue_padding'))
            and config.pop('action_attention_lr', None) == treatment.get('action_attention_lr'), 'Changed ' + arm)
    if overlap:
        expected = dict(exe=study.exe, runtime='bun', device='cuda', audit_workers=12, entropy=.003,
                        kl_penalty=.2, length=16, batch=1024, belief_mode='none')
        # --access-links/--current-links imply history in each generated
        # round, but args.json records whether --run-history was explicit.
        require(config.get('run_history') is (not links) and config.get('access_links', False) is links
                and config.get('current_links', False) is (links and arm in ('current', 'structured'))
                and config.get('structured_runs', False) is structured
                and all(config.get(k) == v for k, v in expected.items()) and all(config.get(k) is True for k in (
                'captions', 'forced_passes', 'packed_rollout', 'defer_hashes', 'bucket',
                'cuda_graphs', 'compact_graphs', 'bf16')) and not any(config.get(k) for k in (
                'reference', 'transfer', 'corp_text', 'pack_readout', 'joint_recovery',
                'pinned_readback', 'split_cohorts', 'pipeline', 'pump_gae')), 'Changed training settings')
    logs, segments, counts, second = [], set(), [], []
    opening = None
    wall = 0.
    for i, spec in enumerate(rounds):
        key = f'{arm}/{i:04d}'
        row = json.loads(files[key + '.ready.json'])
        expected = check_handoff._files(hashes, key)
        expected.update({k: hashes[key + k] for k in check_handoff.OPTIONAL if key + k in hashes})
        expected.update({f'{i:04d}' + k: hashes[key + k] for k in check_handoff.REPAIRS if key + k in hashes})
        expected['args.json'] = hashes[arm + '/args.json']
        require(row['identity'] == identity and row['files'] == expected, key + ' commit mismatch')
        check_handoff._resume(row, key, i, 'scratch')
        segments.add(row['segment'])
        logs.extend(row['log'])
        update, = [r for r in row['log'] if 'iteration' in r]
        verified, = [r for r in row['log'] if 'verified' in r]
        epochs = [r['ppo'] for r in row['log'] if 'ppo' in r]
        stats, proof = checked_round(files, key, spec, update, verified, epochs)
        if overlap:
            timer = row['log'][-1]
            # Credit is charged once, including discarded provisional work.
            require(wall < row['wall_s'] <= performance['wall_s']
                    and 0 <= timer['early_credit_s'] <= timer['credit_s']
                    and type(timer['reused_credit']) is bool
                    and (not timer['reused_credit'] or (timer['early_credit_s'] > 0 and not stats['replayed'])),
                    key + ' inconsistent credit or timing')
            wall = row['wall_s']
        counts.append(stats)
        second.append(dict(iteration=i, **{k: epochs[1][k] for k in (
            'choices', 'behavior_kl', 'clip_fraction', 'entropy')}))
        if i == 0:
            # The policies may learn differently as soon as PPO begins.
            proof.pop('epochs')
            opening = dict(proof, decisions=stats['decisions'],
                           recovery={k: expected.get(k) for k in check_handoff.OPTIONAL})
    # Independent arena telemetry is outside the worker's committed log. It
    # can repeat during recovery and is absent when a round is restored.
    recorded = [json.loads(line) for line in files[arm + '.log'].splitlines()]
    require(logs == [r for r in recorded if set(r) != {'arena'}]
            and performance['timing_segments'] == len(segments) and performance['epoch2'] == second
            and all(performance[k] == sum(r[k] for r in counts) for k in counts[0])
            and all(same_time(performance[k], sum(r[k] for r in logs if 'verified' in r))
                    for k in ('native_s', 'audit_s', 'recovery_s')), arm + ' inconsistent metrics')
    updates, timings = check_epochs(logs, 2)
    stats = cost(performance, updates, timings, 2)
    if overlap:
        require(same_time(performance['games_s'], stats['games'] / stats['wall_s'])
                and same_time(performance['decisions_s'], stats['decisions_per_second'])
                and all(math.isfinite(r[k]) for r in second for k in ('behavior_kl', 'clip_fraction', 'entropy')),
                arm + ' inconsistent rates or nonfinite diagnostics')
        stats.update(lr=rate, epoch2=second, early_credit_s=sum(r['early_credit_s'] for r in timings),
                     reused_credit_rounds=sum(r['reused_credit'] for r in timings))
    return dict(stats, segments=len(segments), replayed=performance['replayed'],
                disputed=performance['disputed']), config, opening


def exact_report(rows, expected):
    """Frozen Linux scores may differ by one bit from a Windows libm calculation."""
    if evaluate(rows, games=GAMES, details=True) == expected:
        return True
    # Keep exact verification even on another platform. Opt in on Windows
    # with the name of a trusted WSL distribution containing Python 3.
    import os
    import subprocess
    distro = os.environ.get('TRACE7_SCORE_WSL')
    if sys.platform != 'win32' or not distro:
        return False
    require(re.fullmatch(r'[\w][\w.-]*', distro), 'Invalid scoring distribution')
    program = """import json,sys
sys.path.insert(0,'.')
from scorecard import evaluate
json.dump(evaluate(json.load(sys.stdin), games=144, details=True),sys.stdout,allow_nan=False)
"""
    result = subprocess.run(['wsl.exe', '-d', distro, '--exec', 'python3', '-IBc', program],
                            cwd=Path(__file__).resolve().parent, input=json.dumps(rows, allow_nan=False).encode(),
                            stdout=subprocess.PIPE, check=True, timeout=60)
    return json.loads(result.stdout) == expected


def panel(files, name, checkpoint, past, deals, study=HEADS, *, profile=PROFILE, cache_hashes=None):
    rows = []
    for opponent in ('guarded', 'past', 'medium', 'hard'):
        start = len(rows)
        for line in files[f'{name}/{opponent}.jsonl'].splitlines():
            row = json.loads(line)
            require(next((row[k] for k in SIDES if row[k] not in ('hard', 'net')), 'hard') == opponent,
                    'Misfiled opponent')
            rows.append(row)
        if cache_hashes is not None:
            # The cache stores original scripted and frozen-opponent rows in
            # simulator order. load() also recomputes the keyed checksum.
            subset = rows[start:]
            key = subset[0]['control_key']
            entry = dict(controls=[r['outcome'] for r in subset if 'net' not in (r['corp'], r['runner'])],
                         checksum=subset[0]['control_reference'])
            raw = json.dumps(entry, separators=(',', ':'), allow_nan=False).encode()
            require(cache_hashes.get(f'dev/{key}.json') == digest(raw), 'Changed cached ' + opponent)
    settings, games, opponents = load(rows, 0, GAMES, False)
    profiles = None if name == 'full' else {'net': profile}
    require(set(opponents) == set(FINAL) and settings['checkpoint'] == checkpoint
            and settings.get('profiles') == profiles and settings['reference'] == study.reference
            and settings['pool'] == 'dev' and settings['deals'] == deals and settings['past'] == past
            and settings['seed'] == 17 and settings['version'] == 2 and settings['temperature'] == .6
            and settings['max_steps'] == 6000 and settings['workers'] == 12 and settings['parallel'] == 144
            and settings['runtime'] == 'bun' and settings['groups'] == 1 and all(settings['controls'].values())
            and all(settings[k] for k in ('manual', 'deterministic', 'sample', 'split_controls', 'binary', 'headless'))
            and not any(settings.get(k) for k in ('selective', 'search', 'routes', 'refinement', 'ensemble', 'run_audit'))
            and exact_report(rows, json.loads(files[name + '/report.json'])),
            name + ' development protocol or score mismatch')
    return {k: v for k, v in settings.items() if k not in ('profiles', 'checkpoint')}, games


def compare(before, after, *, field=False):
    require(before[0] == after[0], 'Changed controls or settings')
    old, new = before[1], after[1]
    for a, b in zip(old, new, strict=True):
        require((a.identities, a.lists, a.labels) == (b.identities, b.lists, b.labels)
                and all(a.winners[k] == b.winners[k] for k in a.winners if 'net' not in k),
                'Unmatched deal or baseline')
    for seat in SIDES:
        groups = {k: (k,) for k in TRANSFER}
        groups.update(transfer=TRANSFER, hard=('hard',))
        if field:
            groups['medium+guarded'] = ('medium', 'guarded')
        for group, rivals in groups.items():
            x, y = (paired(games, seat, rivals) for games in (old, new))
            yield dict(seat=seat, opponent=group, games=x['games'], before=x['wins'], after=y['wins'],
                       **difference(new, old, seat, rivals))


def efficiency(panels, training, seat, group, study=HEADS):
    """Measure learning since compact transfer on a matched development grid.

    No extrapolation to a longer run. The training clock includes both PPO
    passes and verification, and excludes development panels and archiving.
    """
    rivals = TRANSFER if group == 'transfer' else (group,)
    before = paired(panels['direct'], seat, rivals)
    require(len(panels['direct']) == before['family_pairs'] == 144 and
            all(len({d.families[j] for d in panels['direct']}) == 12 for j in (0, 1)),
            'Expected one opening for each of 12 by 12 families')
    rates = {}
    for arm in study.arms:
        change = difference(panels[arm], panels['direct'], seat, rivals)
        stats = training[arm]
        pp = 100 * change['delta']
        rates[arm] = dict(pp=pp, pp_per_1000_games=pp * 1000 / stats['games'],
                          pp_per_training_hour=pp * 3600 / stats['wall_s'])
    sensitivity = family_effects(panels[study.treatment], panels['control'], seat, rivals)
    return dict(hard_control=before['hard_wins'], since_direct=rates, families=sensitivity)


def rate_curve(panels, treatment='higher'):
    """Keep endpoint, parent and within-arm gains paired on each opening."""
    pairs = [('control-mid', treatment+'-mid'), ('control', treatment)]
    for arm in ('control', treatment):
        pairs.extend([('full', arm + '-mid'), ('full', arm), (arm + '-mid', arm)])
    return [dict(before=a, after=b, rows=list(compare(panels[a], panels[b], field=True)))
            for a, b in pairs]


def trial(attempt, job, pins, sha):
    name, args = job['name'], job['args']
    protocol = STUDIES[attempt.parent.name]
    seed = protocol.seeds[name]
    arms, n, treatment = protocol.arms, protocol.rounds, protocol.treatment
    longer = protocol == RATE_LONG
    cache = {} if longer else None
    files, hashes = read_archive(attempt / (name + '.tar.gz'), job, sha, cache_hashes=cache, extended=longer)
    queue, exp, study = (json.loads(files[k + '.json']) for k in ('queue', 'experiment', 'study'))
    initial, schedule = hashes['scratch.pt'], hashes['workload.json']
    frozen = {k: pins[args[args.index('--' + k) + 1]] for k in ('scratch', 'past', 'exe')}
    checkpoints = dict(full=frozen['scratch'], direct=initial,
                       **{arm: hashes[f'{arm}/{n-1:04d}.pt'] for arm in arms})
    arguments = exp['arguments']
    if longer:
        require(args[-1] == '--rate-halves' and schedule == LONG_WORKLOADS[name], 'Changed long Rate workload')
        args = args[:-1]  # The queue wrapper alone consumes the midpoint flag.
    if protocol.key == 'rate':
        expected = dict(directory=args[1], exe=protocol.exe, runtime='bun', iterations=n, slots=384,
                        games=GAMES, parallel=144, workers=12, device='cuda', control_cache=job['outputs'][1],
                        scratch=args[args.index('--scratch') + 1], past=args[args.index('--past') + 1])
        require(all(arguments.get(k) == v for k, v in expected.items())
                and all(arguments.get(k) is True for k in ('overlap_credit', 'catalogue_padding', 'run_history',
                                                           'packed_rollout', 'defer_hashes', 'persistent_audit'))
                and not any(arguments.get(k) for k in ('smoke', 'validate', 'heads', 'corp_text', 'access_links')),
                name + ' unexpected Rate protocol')
    require(queue['args'] == args[1:] and queue['trial'] == pins[args[0]]
            and queue['worker'] == pins[args[0].replace('native_trial.py', 'native.py')]
            and (queue['parent'], queue['past'], queue['simulator']) == tuple(frozen.values())
            and exp['frozen'] == frozen and exp['arm'] == 'v6-pass' and exp['rates'] == {'scratch': 3e-6}
            and arguments[protocol.key] == study['lane'] == 'scratch'
            and arguments['training_seed'] == seed and arguments['seed'] == name
            and arguments['deals'] == name + '-dev' and arguments['threads'] == 6
            and exp['transferred'] == {'scratch': initial} and study['initial'] == initial
            and exp['workload'] == study['workload'] == schedule and study['treatments'] == arms
            and study['performance'].keys() == arms.keys()
            and study['checkpoints'] == checkpoints and len(set(checkpoints.values()) | {queue['past']}) == 5
            and {k for k in hashes if k.endswith('.ready.json')} ==
            {f'{arm}/{i:04d}.ready.json' for arm in arms for i in range(n)}, name + ' provenance')
    rounds = workload(files['workload.json'], name, protocol)
    runs = {arm: training(files, hashes, queue, arm, study['performance'][arm], rounds, seed, protocol)
            for arm in arms}
    require(runs['control'][1:] == runs[treatment][1:], name + ' unmatched opening rollout or settings')
    panels = {k: panel(files, k if k not in arms else k + '-after', h, queue['past'], name + '-dev',
                       protocol, cache_hashes=cache) for k, h in checkpoints.items()}
    changes = [dict(before=a, treatment=b, rows=list(compare(panels[a], panels[b])))
               for i, b in enumerate(panels) for a in list(panels)[:i]]
    require(study['comparisons'] == changes, name + ' contrasts differ from raw paired outcomes')
    rows = [dict(seat=r['seat'], opponent=r['opponent'], games=r['games'],
                 full=initial['before'], direct=initial['after'], control=r['before'], **{treatment: r['after']},
                 pp=100*r['delta'], paired95_pp=[100*x for x in r['paired95']] if r['paired95'] else None)
            for initial, r in zip(changes[0]['rows'], changes[-1]['rows'], strict=True)]
    trained = {k: v[0] for k, v in runs.items()}
    extra = {}
    if longer:
        for arm in arms:
            label = arm + '-mid'
            sha_mid = hashes[f'{arm}/0015.pt']
            require(sha_mid not in (*checkpoints.values(), queue['past']), 'Repeated midpoint')
            checkpoints[label] = sha_mid
            panels[label] = panel(files, label, sha_mid, queue['past'], name + '-dev',
                                  protocol, cache_hashes=cache)
        extra['curve'] = rate_curve(panels)
    games = {k: v[1] for k, v in panels.items()}
    for row in rows:
        row.update(efficiency(games, trained, row['seat'], row['opponent'], protocol))
    # fullSchedule changes chance streams between seeds, not the opponent
    # rotation. Preserve the order of physical cards inside every deck.
    registrations = digest(json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode())
    return dict(name=name, seed=seed, deals=name + '-dev', archive=sha, device=queue['device'],
                registrations=registrations, controls=panels['full'][0]['controls'],
                workload=schedule, opening=runs['control'][2]['rollout'], checkpoints=checkpoints,
                past=queue['past'], training=trained,
                capped_nonwins={k: sum(len(d.capped) for d in games) for k, (_, games) in panels.items()},
                rows=rows, **extra)


def report(attempt, controller):
    jobs, pins = plan(attempt.parent)
    hashes = receipts(controller, attempt)
    repeats = [trial(attempt, j, pins, hashes[j['name']]) for j in jobs]
    a, b = repeats
    require(a['checkpoints']['direct'] == b['checkpoints']['direct'] and a['opening'] != b['opening']
            and a['workload'] != b['workload'] and a['registrations'] == b['registrations']
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Expected independent seeds and one shared initialization and registration schedule')
    summary = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        values = x['pp'], y['pp']
        summary.append(dict(seat=x['seat'], opponent=x['opponent'], mean_pp=fmean(values),
                            range_pp=[min(values), max(values)]))
    return dict(repeats=repeats, summary=summary)


def display(result):
    treatment = next(k for k in result['repeats'][0]['training'] if k != 'control')
    label = '1e-5 minus 3e-6' if treatment == 'higher' else 'Attention minus control'
    print(label + ' in percentage points. Intervals pair deals within each training seed.')
    for run in result['repeats']:
        print(run['name'], 'training seed', run['seed'], run['device'], 'capped nonwins', run['capped_nonwins'])
        for arm, row in run['training'].items():
            print(f"  {arm:10} {row['games']} games  {row['games_per_hour']:,.0f} training games/h"
                  f"  {row['segments']} segments  {row['replayed']} recovered")
        print(f'  Seat    Opponent   Games  Full Direct Control {treatment.title():>9}  Hard    Change [95%]')
        for r in run['rows']:
            ci = r['paired95_pp']
            interval = f'[{ci[0]:+.2f}, {ci[1]:+.2f}]' if ci else 'inconclusive'
            print(f"  {r['seat']:7} {r['opponent']:9} {r['games']:6} {r['full']:5} {r['direct']:6}"
                  f" {r['control']:7} {r[treatment]:9}"
                  f" {r['hard_control']:5}   {r['pp']:+.2f} {interval}")
        for change in run.get('curve', []):
            print('  Medium + Guarded', change['before'], 'to', change['after'])
            for r in change['rows']:
                if r['opponent'] == 'medium+guarded':
                    ci = r['paired95']
                    bounds = f'[{100*ci[0]:+.2f}, {100*ci[1]:+.2f}]' if ci else 'inconclusive'
                    print(f"  {r['seat']:7} {r['before']} to {r['after']} of {r['games']} "
                          f"{100*r['delta']:+.2f} pp {bounds}")
        print('  Learning since direct transfer in pp per 1,000 games and per training GPU-hour')
        for r in run['rows']:
            if r['opponent'] in ('transfer', 'hard'):
                print(f"  {r['seat']:7} {r['opponent']:9}", *(
                    f"{arm} {rate['pp_per_1000_games']:+.2f}, {rate['pp_per_training_hour']:+.2f}"
                    for arm, rate in r['since_direct'].items()))
    print('Equal-seed mean and range in percentage points')
    for r in result['summary']:
        lo, hi = r['range_pp']
        print(f"  {r['seat']:7} {r['opponent']:9} {r['mean_pp']:+.2f} [{lo:+.2f}, {hi:+.2f}]")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path, required=True)
    parser.add_argument('--json', action='store_true')
    opts = parser.parse_args()
    try:
        result = report(opts.attempt, opts.controller)
    except (ValueError, OSError, KeyError, TypeError, IndexError, RecursionError) as exc:
        parser.error(str(exc))
    if opts.json:
        print(json.dumps(result, allow_nan=False))
    else:
        display(result)
