"""Verify terminal index_bench timings offline, without extracting or executing packages.

From game/, pass .neural/cloud-links-e127/attempt-... --controller .neural/cloud-links-e127/after9.log
and optionally --json. Each device tests a DIFFERENT Scratch capture. The two
warm repeats reuse that capture. Gains include staging and exclude generation,
the worker's rules audit and its final dense probe. No gameplay comparison.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controller_log import launches
from dual_report import digest, require
from selfplay_cost import positive
import snapshot_delta as archive


# Canonical [jobs, lanes, files] pin and dual launch signature. The latter
# binds the job command, input tar digest, worker packer, GPU map and sampler.
STUDIES = {
    'cloud-edges-e254': ('8fd2eabe3fbbd11d78c82583e0acacd9cf7f4fdcbd97a5e2e83a209db9311160',
                         '202f1337b366119cfe2730a3aac7efd87ddff63dbcdf5cf1c02bad8478ae356e'),
    'cloud-replay-e255': ('b0127e7dbb4709804ee4b32407d3a1c5f3217d3102a783f2d57feed9f2fb47b4',
                          '77ab6e7fbce9b4e1e77ffa04deaa14d992ff32f8fd09fe3010117adee10144e7'),
    'cloud-clock-e217': ('839a1e4c1d443cee59da9f9d9b13496c0be466174a8acfc86a13cbec781efade',
                         '4f46dc0da6bf63cbb385275bfb2f1a448166e944a4d71e39819e4b0ff56ddbbe'),
    'cloud-catalogue-e200': ('bf79bf0109e838c70d4c515332dd3bb53d230e77730a5df5b485e4d53e00eada',
                             '03c09f7316f026ab34889ae080616cb476c3066311a8e56ad6a21311f11dd976'),
    'cloud-prefill-e186': ('2bde269cb3f2b2da3a742fee23248b62d08fe54c42a29034ac3279716d0e397b',
                           '6c2d580a70285a2ae275117d961a7dc031d38cc32f62e4c7a0cf04ab9ea7ce99'),
    'cloud-pooled-e177': ('ee0a8b3371e2cdb0a36498baf27ca6bd0ac66fdbeb36c1f73a20e5bab3bffa0d',
                          '81a244f7d80e9d21e641a749f1da3103769f8d9ea8da32311a813492341b6b81'),
    'cloud-pointers-e164': ('02fc679cd29fee119d78e21b0b5eed16f5971284cec72785202e0e511549d54d',
                            'f00d83b9157afe14c041c6c6b16c00e7e738e59dc35d6bf0fc04289f36ef07d6'),
    'cloud-links-e127': ('0238ce63ead3540663f060228917f2498f4daeb2a519fe7182664c1d9f327bfb',
                         'facc74386abb09772bcee547c3f74c2e0189de1778d746117497f4f22a786c19'),
    'cloud-moves-e121': ('dfff4880477f65cac8971d79233937cef1d07a3c34030901078f814753b9167c',
                         '10287634678f01d73f009ec6b0ab20de0aa988a8eb9fdb961583098971203649'),
    'cloud-bands-e133': ('91aa41ba3009455ef65ce10722afba996445d204acd47065a593ea8edc36c1a1',
                         'bcf01b657799c389167994b49c5009fe3cc2b741df1596f43665ae63781a8c58'),
    'cloud-incidence-e140': ('c0881cb5240cc9b5adda825c9da7a4c44c5db50c864b712291a70076323e2121',
                             '272deb62cb9c317700733ec6ee785e812426c723d4bd3f3e62c5a6a5c1ec02fa'),
}
# The earlier Moves receipts on these exact two workloads give a separate
# comparison for the capture and trained dense control, excluding clocks.
MOVES = [
    ('8c77a7e79668b9bc427e6cf0a3374764b81f2e07fb15850bdd82dc0cb1b165d2',
     'cf621bccb4c9db2db73ad9591fd3d40a231ac813f6c81836e95cc114edf7f35d'),
    ('5892e428b888a932aa74b059385dda5cf6dae72e86a1ecec71ec53528607c435',
     '1617869124a0b6cde85a12dad5a4ba82408a4c85398f043f02d3c189687742b6'),
]
VECTOR = ('parameter', 'optimizer', 'probe')
POINTERS = ('padding-pointers', 'padding-prior', 'padding-both')
NO_PREFILL = 'padding-no-prefill'
CATALOGUE = ('padding-live', 'padding-segment')
TRIAL_FIELDS = {'arm', 'cold', 'seconds', 'prep_s', 'epochs_s', 'metrics',
                'rows_s', 'choices_s', 'peak_mib', 'exact', 'max_abs_delta', 'state_sha256',
                *(k + '_sha256' for k in VECTOR)}
PREFILL_FIELDS = TRIAL_FIELDS | {'ppo_prefill'}
SOURCE = '.neural/native-c2/scratch'


def fingerprint(obj):
    return digest(json.dumps(obj, sort_keys=True, separators=(',', ':'), allow_nan=False).encode())


def plan(root):
    require(root.name in STUDIES, 'Unknown index trial')
    jobs, lanes, files = [json.loads((root / (s + '.json')).read_bytes()) for s in ('jobs', 'lanes', 'files')]
    pin, launch = STUDIES[root.name]
    require(fingerprint([jobs, lanes, files]) == pin, 'Changed index trial plan or inputs')
    with (root / 'inputs.tar.gz').open('rb') as stream:
        require(hashlib.file_digest(stream, 'sha256').hexdigest() == jobs['inputs'], 'Changed input archive')
    return jobs['jobs'], files, launch


def receipts(controller, attempt, launch, names):
    # after9 includes unrelated Windows-encoded console output before the
    # ASCII launch. Never relax checks on the actual receipt fields.
    result, devices = {}, {}
    active = pinned = False
    for line in launches(controller):
        fields = line.split()
        if line.startswith('dual plan '):
            active = False
            pinned = fields == ['dual', 'plan', attempt.parent.name, launch]
        elif line.startswith('attempt '):
            active = re.split(r'[/\\]', line.strip())[-1] == attempt.name
            if active:
                require(pinned, 'Wrong index launch')
        elif active:
            for slot, job in re.findall(r'device (\d+) (\S+)', line):
                if job in names:
                    require(int(slot) == names.index(job), 'Wrong device')
                    devices[job] = int(slot)
            if len(fields) >= 2 and fields[0] in names and fields[1] == 'completed':
                name = fields[0]
                require(len(fields) == 6 and name not in result and int(fields[2]) > 0
                        and fields[3] == '0' and re.fullmatch('[0-9a-f]{64}', fields[4])
                        and positive(float(fields[5])), 'Invalid or duplicate receipt')
                result[name] = fields[4]
    require(set(result) == set(names) == set(devices), 'Missing device or terminal receipt for this attempt')
    return result


def records(attempt, name, sha):
    """The worker declares no artifacts beyond one plain report log."""
    path = attempt / (name + '.tar.gz')
    require(path.stat().st_size <= 1 << 20, 'Oversized snapshot')
    with archive._input(path, stamp=dict(size=path.stat().st_size, sha256=sha)) as stream:
        member, _ = archive._header(stream, archive._read(stream, 512))
        require(member.name == f'reports/{name}.log' and 0 < member.size <= 1 << 20, 'Unexpected log')
        data = archive._read(stream, member.size)
        end = stream.read(10753)
        require(not any(end) and 1024 <= len(end) <= 10752 and stream.tell() % 10240 == 0,
                'Additional members or invalid trailer')
    return [json.loads(line) for line in data.splitlines()]


def sha256(value):
    return isinstance(value, str) and re.fullmatch('[a-f0-9]{64}', value)


def capture(header, slot, checkpoint):
    arena, audit, graphs, rollout, source = header
    arena = arena['arena']
    require(source == dict(checkpoint=checkpoint, profile='manual-compact-6-pass', iteration=slot,
                           games=432, batch=1024, epochs=2, device='cuda', bf16=True, seed=17,
                           length=16, lr=3e-6, initial_state=source['initial_state'])
            and sha256(source['initial_state']), 'Unexpected capture protocol or checkpoint')
    require(audit['verified'] == 432 and audit['streamed'] is True and audit['disputed'] == []
            and audit['replayed'] == [] and graphs['oom'] == 0, 'Incomplete, repaired or disputed capture')
    # capture() replays the chosen iteration as round zero of a one-round run.
    require(rollout['iteration'] == 0 and rollout['teacher_free'] is True
            and arena['games'] == rollout['games'] == 432 and arena['parallel'] == 384
            and 0 < rollout['decisions'] <= arena['neural_steps'] <= arena['steps']
            and arena['steps'] == arena['neural_steps'] + rollout['forced_passes']
            and 0 <= rollout['corp_wins'] <= 432
            and all(sha256(rollout[k]) for k in ('behavior_sha256', 'rollout_sha256')),
            'Invalid Scratch rollout')
    evidence = {k: v for k, v in rollout.items() if k != 'decisions_per_second'}
    return dict(**source, **{k: v for k, v in evidence.items() if k not in source},
                rows=arena['neural_steps'], verified=audit['verified'],
                matches_moves_capture=fingerprint([source, evidence]) == MOVES[slot][0])


def trial(record, source, check_vectors):
    epochs, prep, elapsed = record['epochs_s'], record['prep_s'], record['seconds']
    require(len(epochs) == len(record['metrics']) == 2 and all(map(positive, [*epochs, prep, elapsed]))
            and 0 <= elapsed - (prep + sum(epochs)) <= .05 and positive(record['peak_mib'])
            and math.isclose(record['rows_s'], 2 * source['rows'] / elapsed)
            and math.isclose(record['choices_s'], 2 * source['decisions'] / elapsed), 'Inconsistent timing')
    delta = record['max_abs_delta']
    require(sha256(record['state_sha256']) and set(delta) == set(VECTOR)
            and all(type(v) in (int, float) and math.isfinite(v) and v >= 0 for v in delta.values()),
            'Invalid numerical evidence')
    for m in record['metrics']:
        require(m['steps'] == source['rows'] and m['choices'] == source['decisions']
                and set(m['padding']) == {'steps', 'board', 'actions'}
                and all(type(m[k]) in (int, float) and math.isfinite(m[k]) for k in
                        ('policy_loss', 'value_mse', 'entropy', 'change_loss', 'behavior_kl', 'clip_fraction'))
                and m['padding']['steps']['live'] == m['steps']
                and all(0 < x['live'] <= x['allocated'] and x['multiple'] == round(x['allocated'] / x['live'], 3)
                        for x in m['padding'].values()), 'Changed epoch population')
    key = [record['state_sha256'], record['metrics']]
    if check_vectors:
        vectors = [record[k + '_sha256'] for k in VECTOR]
        require(all(map(sha256, vectors)), 'Missing vector hashes')
        key += vectors
    return key


def catalogue_trial(record, coverage, batch):
    """Both backward variants see the same logical rows, including real design zero."""
    arm = record['arm']
    fields = TRIAL_FIELDS | ({'catalogue_reads'} if arm in CATALOGUE else set())
    require(record.keys() == fields and type(record['peak_mib']) is int, 'Unexpected catalogue trial fields')
    if arm not in CATALOGUE:
        return
    reads = record['catalogue_reads']
    require(isinstance(reads, dict) and set(reads) == {'board', 'actions'}, 'Missing catalogue reads')
    pads = [m['padding'] for m in record['metrics']]
    require(len(pads) == 2 and pads[0]['steps']['allocated'] == pads[1]['steps']['allocated']
            and all(pads[0][k]['live'] == pads[1][k]['live'] for k in reads),
            'Changed two-pass catalogue population')
    calls = sum(math.ceil(p['steps']['allocated'] / batch) for p in pads)
    for channel, counts in reads.items():
        live, allocated = (sum(p[channel][k] for p in pads) for k in ('live', 'allocated'))
        require(isinstance(counts, dict) and counts.keys() == {
            'allocated', 'live', 'zero', 'segmented', 'calls', 'reduced', 'selector_bytes'
        } and all(type(n) is int for n in counts.values()), 'Malformed catalogue counts')
        zero = counts['zero']
        # One int32 selector per retained row. A nonempty segment adds one
        # int32 length per minibatch, even if it includes every live row.
        lengths, extra = divmod(counts['selector_bytes'] - 4 * live, 4)
        split = arm == 'padding-segment'
        require(0 < zero <= live <= allocated and zero % 2 == 0 and counts['reduced'] == counts['live'] == live
                and counts['calls'] == calls and counts['allocated'] == allocated
                and counts['segmented'] == (zero if split else 0)
                and not extra and (2 <= lengths <= min(calls, zero) if split else lengths == 0)
                and zero == coverage.setdefault(channel, zero)
                and lengths == coverage.setdefault((arm, channel), lengths),
                'Wrong catalogue coverage or transfer size')


def benchmark(rows, slot, checkpoint, arms):
    require(len(rows) == 6 + 3 * len(arms), 'Incomplete benchmark or extra trials')
    source = capture(rows[:5], slot, checkpoint)
    incidence = 'incidence-padding' in arms
    pointers = bool(set(POINTERS).intersection(arms))
    if pointers:
        require(arms == ['dense', 'padding', *POINTERS], 'Expected both controls and all three pointer arms')
    pooled = 'pooled-padding' in arms
    if pooled:
        require(arms == ['dense', 'padding', 'pooled-padding'], 'Expected paired board reads')
    prefill = NO_PREFILL in arms
    if prefill:
        require(arms == ['dense', 'padding', NO_PREFILL], 'Expected both stock prefill controls')
    catalogue = bool(set(CATALOGUE).intersection(arms))
    if catalogue:
        require(arms == ['dense', 'padding', *CATALOGUE], 'Expected both controls and both catalogue arms')
    coverage = {}
    check_vectors = incidence or pointers or pooled or prefill or catalogue
    bands = 'pass-six-padding' in arms
    by_arm = {arm: [] for arm in arms}
    expected = {}
    order = [*arms, *reversed(arms), *arms]
    for i, (arm, r) in enumerate(zip(order, rows[5:-1], strict=True)):
        require(r['arm'] == arm and r['cold'] is (i < len(arms)), 'Changed cold or warm order')
        if prefill:
            require(r.keys() == PREFILL_FIELDS and r['ppo_prefill'] is (arm != NO_PREFILL)
                    and type(r['peak_mib']) is int, 'Invalid prefill trial or settings')
        if catalogue:
            catalogue_trial(r, coverage, source['batch'])
        key = trial(r, source, check_vectors)
        if pooled:
            if arm == 'pooled-padding':
                # Two cross reads, eight queries and eight heads at width 192.
                # Both passes retain the standard length-16, 1024-row schedule.
                pads = [m['padding'] for m in key[1]]
                observations = 2 * sum(p['steps']['allocated'] for p in pads)
                rows_read = 2 * sum(p[k]['allocated'] for p in pads for k in ('board', 'actions'))
                calls = 2 * sum(math.ceil(p['steps']['allocated'] / 1024) for p in pads)
                require(r.get('cross_reads') == dict(calls=calls, observations=observations, source_rows=rows_read,
                        dense_macs=2 * 192 * 200 * rows_read,
                        pooled_macs=2 * 8 * 192 * (192 * observations + 8 * rows_read)),
                        'Incomplete cross-attention coverage')
            else:
                require('cross_reads' not in r, 'Changed board read controls')
        if pointers:
            if arm in POINTERS:
                a, b = (sum(m['padding'][k]['allocated'] for m in key[1]) for k in ('actions', 'board'))
                require(r.get('pointer_reads') == dict(pointers=0 if arm == 'padding-prior' else 2 * a,
                                                       prior=0 if arm == 'padding-pointers' else b),
                        'Wrong pointer coverage')
            else:
                require('pointer_reads' not in r, 'Pointer reads on control')
        require(key == expected.setdefault(arm, key), 'Non-repeatable trained result')
        require(r['exact'] is (key == expected['dense']), 'Inconsistent exactness claim')
        delta = r['max_abs_delta']
        if prefill or catalogue:
            require(r['exact'] and not any(delta.values()), 'PPO comparison drifted from stock')
        if key[0] == expected['dense'][0]:
            require(delta['parameter'] == delta['optimizer'] == 0, 'Conflicting trained state and drift')
        if check_vectors:
            for k, h, ref in zip(VECTOR, key[2:], expected['dense'][2:], strict=True):
                require(h != ref or delta[k] == 0, 'Conflicting vector hash and drift')
        if bands:
            group = 'pass-six' if arm.startswith('pass-six') else 'dense'
            require(r['verified_order'] == group and key == expected[group]
                    and (not by_arm[group] or delta == by_arm[group][0]['max_abs_delta']),
                    'Changed within-schedule control')
        for m, dense in zip(key[1], expected['dense'][1], strict=True):
            require(all(v['live'] == m['padding'][k]['live'] for k, v in dense['padding'].items())
                    and (arm.startswith('pass-six') or dense['padding'] == m['padding']),
                    'Changed live rows or unexpected minibatch layout')
        by_arm[arm].append(r)
    source['matches_moves_dense'] = fingerprint(expected['dense'][:2]) == MOVES[slot][1]
    source['dense_state'] = expected['dense'][0]
    reference = 'links-padding' if incidence else 'padding'
    times = {a: median(r['seconds'] for r in trials[1:]) for a, trials in by_arm.items()}
    summary = dict(warm_seconds=times, speedup={a: times['dense']/t for a, t in times.items()},
                   exact={a: t[0]['exact'] for a, t in by_arm.items()},
                   warm_prep_s={a: median(r['prep_s'] for r in t[1:]) for a, t in by_arm.items()},
                   warm_updates_s={a: median(sum(r['epochs_s']) for r in t[1:]) for a, t in by_arm.items()})
    if bands:
        summary['padding_speedup'] = {a: times[a] / times[b] for a, b in (
            ('dense', 'padding'), ('pass-six', 'pass-six-padding'))}
    require(rows[-1] == summary and (not (prefill or catalogue) or all(v is True for v in rows[-1]['exact'].values())),
            'Wrong warm summary')
    results = {}
    for arm, trials in by_arm.items():
        deltas = {k: max(t['max_abs_delta'][k] for t in trials) for k in VECTOR}
        if arm in ('dense', 'padding'):
            require(trials[0]['exact'] and not any(deltas.values()), 'Dense or padding control drift')
        ratio = times[reference] / times[arm]
        result = dict(seconds=times[arm], prep_s=summary['warm_prep_s'][arm],
                      updates_s=summary['warm_updates_s'][arm], speedup=ratio,
                      seconds_saved=times[reference] - times[arm],
                      time_saved_pct=100 * (1 - 1 / ratio), throughput_gain_pct=100 * (ratio - 1),
                      paired_speedups=[a['seconds']/b['seconds'] for a, b in
                                       zip(by_arm[reference][1:], trials[1:], strict=True)],
                      warm_seconds=[r['seconds'] for r in trials[1:]],
                      state_and_metrics_equal_dense=expected[arm][:2] == expected['dense'][:2],
                      state_and_metrics_equal_reference=expected[arm][:2] == expected[reference][:2],
                      probe_hash_equal_reference=(expected[arm][-1] == expected[reference][-1] if check_vectors else None),
                      max_abs_delta_vs_dense=deltas, state=expected[arm][0])
        if pooled:
            result.update(cross_reads=trials[0].get('cross_reads'),
                          peak_mib=max(t['peak_mib'] for t in trials),
                          vector_hashes=dict(zip(VECTOR, expected[arm][2:], strict=True)))
        if pointers:
            result.update(pointer_reads=trials[0].get('pointer_reads'), exact=summary['exact'][arm],
                          vector_hashes=dict(zip(VECTOR, expected[arm][2:], strict=True)))
        if prefill or catalogue:
            result.update(exact=summary['exact'][arm], peak_mib=max(t['peak_mib'] for t in trials),
                          vector_hashes=dict(zip(VECTOR, expected[arm][2:], strict=True)))
            if prefill:
                result['ppo_prefill'] = trials[0]['ppo_prefill']
            if arm in CATALOGUE:
                result['catalogue_reads'] = trials[0]['catalogue_reads']
        if arm in ('links', 'links-padding', 'incidence-padding'):
            layout = link_counts(trials)
            result.update(layout)
        results[arm] = result
    for arm in ('links', 'incidence-padding'):
        if arm not in results:
            continue
        require(all(results[arm][k] == results['links-padding'][k] for k in
                    ('host_link_rows', 'server_link_rows', 'link_elements', 'dense_link_elements')),
                'Changed message population')
    return dict(slot=slot, source=source, reference=reference, arms=results)


def link_counts(trials):
    first = trials[0]
    counts = {k: first[k] for k in ('host_link_rows', 'server_link_rows', 'link_elements', 'dense_link_elements')}
    slots = sum(m['padding']['board']['allocated'] for m in first['metrics'])
    # The model comes from a checkpoint. The fresh-init CLI width does not
    # establish its dimensions. Check both counters imply one integral width.
    width, remainder = divmod(counts['dense_link_elements'], 2 * slots)
    require(all(all(r[k] == v for k, v in counts.items()) for r in trials)
            and all(type(v) is int and v > 0 for v in counts.values())
            and not remainder and counts['link_elements'] == width * (counts['host_link_rows'] + counts['server_link_rows'])
            and max(counts['host_link_rows'], counts['server_link_rows']) <= slots,
            'Inconsistent bounded link counts')
    return counts


def clock(rows, slot, checkpoint):
    """Bind the untimed replay result to the historical dense and padding controls."""
    require(len(rows) == 7, 'Expected a complete clock and operator replay')
    source = capture(rows[:5], slot, checkpoint)
    data, ops = rows[5:]
    digest = fingerprint([data['state_sha256'], data['metrics']])
    require(source['matches_moves_capture'] and digest == MOVES[slot][1] and data['exact'] is True,
            'Different Scratch capture, weights, optimizer or metrics')
    pads = [m['padding'] for m in data['metrics']]
    require(data['clock'] == 'cuda' and len(pads) == 2
            and data['updates'] == sum(math.ceil(p['steps']['allocated'] / source['batch']) for p in pads)
            and data['slots'] == {k: sum(p[k]['allocated'] for p in pads) for k in ('board', 'actions')},
            'Clock does not cover both CUDA passes')
    phases = data['phase_ms']
    require(set(phases) == {'gather', 'inputs', 'backbone', 'memory', 'readout', 'loss',
                            'backward', 'board', 'actions', 'clip', 'adam'}
            and all(positive(t) for t in (data['plain_s'], data['observed_s']))
            and all(type(t) in (int, float) and math.isfinite(t) and t >= 0
                    for t in [*phases.values(), data['between_ms']]), 'Invalid stream intervals')
    timed = (sum(phases.values()) + data['between_ms']) / 1000
    require(0 < timed <= 1.02 * data['observed_s'], 'Overlapping or impossible clock coverage')
    timeline = ops['timeline']
    require(ops['profiled'] == 12 and {'cpu', 'device', 'cuda_events'} <= ops.keys()
            and timeline['status'] in ('ok', 'no_steps', 'no_cuda_events', 'no_cuda_kernels'),
            'Invalid profiler record')
    if timeline['status'] == 'ok':
        require(timeline['step_count'] == 12 and 0 <= timeline['kernel_busy_pct'] <= timeline['gpu_busy_pct'] <= 100
                and math.isclose(timeline['duration_us'], timeline['gpu_busy_us'] + timeline['idle_us']),
                'Inconsistent activity windows')
    catalogue_ms = phases['board'] + phases['actions']
    return dict(slot=slot, source=source, clock=data, profile=ops, accounted_s=timed,
                catalogue_pct=100 * catalogue_ms / (timed * 1000),
                instrumentation_pct=100 * (data['observed_s'] / data['plain_s'] - 1))


def report(attempt, controller):
    jobs, files, launch = plan(attempt.parent)
    names = [job['name'] for job in jobs]
    catalogue = attempt.parent.name == 'cloud-catalogue-e200'
    if catalogue:
        require(names == ['catalogue-a-0', 'catalogue-a-1'], 'Unexpected catalogue jobs')
    hashes = receipts(controller, attempt, launch, names)
    devices = []
    for slot, job in enumerate(jobs):
        name, args = job['name'], job['args']
        checkpoint = files[SOURCE + ('/0000.pt' if slot else '.pt')]
        if attempt.parent.name == 'cloud-clock-e217':
            result = clock(records(attempt, name, hashes[name]), slot, checkpoint)
            devices.append(dict(job=name, archive_sha256=hashes[name], **result))
            continue
        arms = ['dense', *args[args.index('--arms')+1:]]
        if catalogue:
            require(arms == ['dense', 'padding', *CATALOGUE] and args[1] == SOURCE
                    and all(flag in args and args[args.index(flag)+1] == value for flag, value in
                            (('--iteration', str(slot)), ('--device', 'cuda'), ('--epochs', '2'), ('--repeat', '2'))),
                    'Expected two-pass repeated catalogue timing on the matching capture')
        if NO_PREFILL in arms or catalogue:
            require('--require-exact' in args and job['outputs'] == []
                    and not any(a.split('=')[0] in ('--profile-batches', '--nvtx-update') for a in args),
                    'Expected exact, unprofiled timing only')
        result = benchmark(records(attempt, name, hashes[name]), slot, checkpoint, arms)
        if NO_PREFILL in arms or catalogue:
            bench = Path(args[0])
            sources = ('index_bench.py', 'pack_bench.py', 'model.py', 'learning.py')
            if catalogue:
                sources += ('catalogue_backward.py', 'resident.py')
            result['implementation'] = {f: files.get(bench.with_name(f).as_posix()) for f in sources}
            require(all(map(sha256, result['implementation'].values())), 'Missing benchmark sources')
        if 'pooled-padding' in arms:
            bench = Path(args[0])
            result['implementation'] = {f: files[bench.with_name(f).as_posix()] for f in
                                        ('index_bench.py', 'model.py', 'pooled_attention.py')}
            require(all(map(sha256, result['implementation'].values())), 'Missing attention sources')
        if 'padding-both' in arms:
            bench = Path(args[0])
            result['implementation'] = {f: files[bench.with_name(f).as_posix()] for f in
                                        ('index_bench.py', 'model.py', 'pointer_read.py')}
            require(all(map(sha256, result['implementation'].values())), 'Missing pointer sources')
        devices.append(dict(job=name, archive_sha256=hashes[name], schedule_sha256=files[f'{SOURCE}/{slot:04d}.json'],
                            **result))
    return dict(attempt=attempt.name, devices=devices)


def display(result):
    if 'clock' in result['devices'][0]:
        print('Separate Scratch captures. Two PPO epochs only. Stream intervals include host gaps.')
        for d in result['devices']:
            timing, trace = d['clock'], d['profile']['timeline']
            print(f"Slot {d['slot']} {timing['plain_s']:.3f}s plain, {timing['observed_s']:.3f}s observed "
                  f"({d['instrumentation_pct']:+.1f}%), catalogue backward {d['catalogue_pct']:.1f}% of stream. "
                  f"Timeline {trace['status']}.")
            for k, v in sorted(timing['phase_ms'].items(), key=lambda item: -item[1]):
                print(f'  {k:12s} {v/1000:7.3f}s')
            print(f"  between      {timing['between_ms']/1000:7.3f}s")
        return
    print('Separate Scratch captures. Timed staging and two epochs. Worker audit counts, no action tapes.')
    for device in result['devices']:
        src = device['source']
        print(f"Slot {device['slot']} {device['job']} vs {device['reference']}, {src['verified']} verified. "
              f"Matches Moves capture/dense: {src['matches_moves_capture']}/{src['matches_moves_dense']}")
        for arm, r in device['arms'].items():
            detail = ''
            if 'link_elements' in r:
                detail = f", link element ratio {r['link_elements']/r['dense_link_elements']:.2%}"
            if r['probe_hash_equal_reference'] is not None:
                detail += f", probe hash equal {device['reference']} {r['probe_hash_equal_reference']}"
            if 'pointer_reads' in r:
                detail += f", exact {r['exact']}, reads {r['pointer_reads']}"
            if 'ppo_prefill' in r:
                detail += f", PPO prefill {r['ppo_prefill']}, exact {r['exact']}, peak {r['peak_mib']} MiB"
            if 'catalogue_reads' in r:
                reads = r['catalogue_reads'].values()
                live, allocated, zero, size = (sum(c[k] for c in reads) for k in
                                               ('live', 'allocated', 'zero', 'selector_bytes'))
                detail += (f", {live:,}/{allocated:,} live ({zero:,} zero), {size:,} selector bytes, "
                           f"exact {r['exact']}, peak {r['peak_mib']} MiB")
            print(f"  {arm:20} {r['seconds']:7.3f}s ({r['prep_s']:.3f} prep + {r['updates_s']:.3f} updates) "
                  f"{r['time_saved_pct']:+6.2f}% time saved, {r['throughput_gain_pct']:+6.2f}% throughput, "
                  f"warm ratios {r['paired_speedups'][0]:.3f}/{r['paired_speedups'][1]:.3f}, "
                  f"state+metrics equal dense {r['state_and_metrics_equal_dense']}, "
                  f"max drift vs dense {r['max_abs_delta_vs_dense']}{detail}")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', required=True, type=Path)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    result = report(args.attempt, args.controller)
    if args.json:
        print(json.dumps(result, allow_nan=False, indent=2))
    else:
        display(result)
