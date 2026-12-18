"""Read the two E254 terminal timing receipts offline, without unpacking worker code.

From game/ run python -B bench/neural/edge_results.py .neural/cloud-edges-e254/attempt-...
--controller PATH/TO/LOG [--json]. The two devices use different Scratch
captures. Neither warm repeat contributes additional training games.
"""
import argparse
import json
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
from dual_report import require


ARMS = ('padding', 'edges')
EDGE_FIELDS = {'host_link_rows', 'server_link_rows', 'link_elements', 'dense_link_elements', 'selector_bytes'}


def benchmark(rows, slot, checkpoint):
    require(len(rows) == 12, 'Expected one capture, three pairs and a summary')
    source = index.capture(rows[:5], slot, checkpoint)
    require(source['matches_moves_capture'], 'Changed historical Scratch capture')
    by_arm = {a: [] for a in ARMS}
    reference = None
    order = (*ARMS, *reversed(ARMS), *ARMS)
    for i, (arm, row) in enumerate(zip(order, rows[5:-1], strict=True)):
        fields = index.PREFILL_FIELDS | (EDGE_FIELDS if arm == 'edges' else set())
        require(row.keys() == fields and row['arm'] == arm and row['cold'] is (i < 2)
                and type(row['peak_mib']) is int and row['ppo_prefill'] is True,
                'Unexpected arm, repeat order or prefill setting')
        key = index.trial(row, source, True)
        if reference is None:
            reference = key
            require(index.fingerprint(key[:2]) == index.MOVES[slot][1], 'Changed historical dense result')
        require(key == reference and row['exact'] is True and not any(row['max_abs_delta'].values()),
                'Different metrics, weights, optimizer or policy probe')
        by_arm[arm].append(row)

    counts = index.link_counts(by_arm['edges'])
    hosts, servers = counts['host_link_rows'], counts['server_link_rows']
    # Same physical steps, including repeated tails, in both PPO passes.
    # A route consists of exactly two int32 selectors, one per endpoint.
    require(hosts % 2 == servers % 2 == 0 and counts['link_elements'] == 48 * (hosts + servers)
            and all(all(type(row[k]) is int for k in EDGE_FIELDS)
                    and row['selector_bytes'] == 8 * (hosts + servers) for row in by_arm['edges']),
            'Invalid selector volume, width or channel coverage')
    times = {a: median(t['seconds'] for t in trials[1:]) for a, trials in by_arm.items()}
    speedup = times['padding'] / times['edges']
    require(rows[-1] == dict(warm_s=times, speedup=speedup), 'Wrong warm summary')
    arms = {}
    for arm, trials in by_arm.items():
        warm = trials[1:]
        arms[arm] = dict(cold_s=trials[0]['seconds'], warm_seconds=[r['seconds'] for r in warm],
                         seconds=times[arm], prep_s=median(t['prep_s'] for t in warm),
                         updates_s=median(sum(t['epochs_s']) for t in warm),
                         peak_mib=max(t['peak_mib'] for t in trials))
    arms['edges'].update(**counts, selector_bytes=8 * (hosts + servers),
                         routed_pct=100 * counts['link_elements'] / counts['dense_link_elements'])
    return dict(slot=slot, source=source, arms=arms, exact=True, matches_moves_dense=True,
                state_sha256=reference[0], metrics=reference[1],
                **{k + '_sha256': v for k, v in zip(index.VECTOR, reference[2:], strict=True)},
                speedup=speedup, time_saved_pct=100 * (1 - 1 / speedup),
                paired_speedups=[a / b for a, b in zip(arms['padding']['warm_seconds'],
                                                       arms['edges']['warm_seconds'], strict=True)])


def report(attempt, controller):
    require(attempt.parent.name == 'cloud-edges-e254', 'Expected the pinned E254 study')
    jobs, files, launch = index.plan(attempt.parent)
    names = [job['name'] for job in jobs]
    require(names == ['edges-a-0', 'edges-a-1'], 'Unexpected paired jobs')
    hashes = index.receipts(controller, attempt, launch, names)
    devices = []
    for slot, job in enumerate(jobs):
        args, name = job['args'], job['name']
        bench = Path(args[0])
        flags = dict(zip(args[2::2], args[3::2], strict=True))
        require(bench.name == 'edge_scatter.py' and args[1] == index.SOURCE and job['outputs'] == []
                and len(args) == 14 and flags == {'--iteration': str(slot), '--device': 'cuda',
                                                '--runtime': 'bun', '--audit-workers': '12',
                                                '--exe': '.neural/progress-e116b', '--repeat': '2'},
                'Expected one plain two-pass edge comparison with two warm repeats')
        sources = ('edge_scatter.py', 'index_bench.py', 'pack_bench.py', 'model.py', 'learning.py', 'resident.py')
        implementation = {k: files.get(bench.with_name(k).as_posix()) for k in sources}
        require(all(map(index.sha256, implementation.values())), 'Missing benchmark source')
        checkpoint = files[index.SOURCE + ('/0000.pt' if slot else '.pt')]
        result = benchmark(index.records(attempt, name, hashes[name]), slot, checkpoint)
        devices.append(dict(job=name, archive_sha256=hashes[name], implementation=implementation,
                            schedule_sha256=files[f'{index.SOURCE}/{slot:04d}.json'], **result))
    return dict(attempt=attempt.name, devices=devices)


def display(result):
    print('Separate verified Scratch captures. Both passes and staging only. '
          'Repeats use the same games. No action tapes in these receipts.')
    for device in result['devices']:
        print(f"Slot {device['slot']} matched historical capture and update. All six trials exact.")
        for arm, r in device['arms'].items():
            print(f"  {arm:8} {r['seconds']:.3f}s warm ({r['prep_s']:.3f}s staging, "
                  f"{r['updates_s']:.3f}s PPO), {r['peak_mib']} MiB peak")
        e = device['arms']['edges']
        a, b = device['paired_speedups']
        print(f"  {device['time_saved_pct']:+.2f}% saved, paired ratios {a:.3f}/{b:.3f}. "
              f"Routed {e['link_elements']:,}/{e['dense_link_elements']:,} elements "
              f"({e['routed_pct']:.2f}%), {e['selector_bytes']:,} selector bytes.")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', required=True, type=Path)
    parser.add_argument('--json', action='store_true')
    opts = parser.parse_args()
    result = report(opts.attempt, opts.controller)
    if opts.json:
        print(json.dumps(result, indent=2, allow_nan=False))
    else:
        display(result)
