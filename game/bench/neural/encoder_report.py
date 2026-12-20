"""E631. Verify the ordered, eager and captured encoder updates on both tapes.

From game/ run python -IB bench/neural/encoder_report.py ATTEMPT.
The operator reads authenticated CPU records without loading any GPU code.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import integrated_activity
import queue_encoder_graph
from stream_fixture import require
from stream_results import _same
import union_report as union


JOBS = ['encoder-631-a', 'encoder-631-b']
SIZES = (0, 1, 2)
PACKED = (union.EVIDENCE - {'coverage'}) | {'graph'}
COUNTS = ('eligible', 'dynamic', 'captures', 'readout')


def _work(row, size, ref):
    if not size:
        return union._work(row, size, ref)
    # The packed path bypasses the ordered kernels. The archived schedule
    # still authenticates the exact two shuffles, PPO counts and clipping.
    work = union._update(row, size, ref, PACKED, 16)
    graph = row['graph']
    require(type(graph) is dict and graph.keys() == {*COUNTS, 'capture_host_s'}
            and all(type(graph[k]) is int and graph[k] >= 0 for k in COUNTS),
            'Invalid encoder counts')
    passes = ref['coverage']['passes']
    require(graph['eligible'] + graph['dynamic'] == sum(p['forward'] for p in passes)
            and graph['readout'] >= sum(p['actions'] for p in passes),
            'Missing minibatches or padded scores')
    count, setup = graph['captures'], graph['capture_host_s']
    require(union._number(setup) and (count == setup == 0 if size == 1 else
            1 <= count <= min(3, graph['eligible']) and setup > 0), 'Invalid graph capture')
    # Setup is measured inside PPO. Repeat identity includes the number of
    # graphs, but deliberately excludes their elapsed construction time.
    work['graph'] = {k: graph[k] for k in COUNTS}
    return work


def _summarize(summary, devices):
    arms = summary['arms']
    for key in ('1', '2'):
        graphs = [d['evidence'][key]['graph'] for d in devices]
        arms[key]['graph'] = {k: sum(g[k] for g in graphs) for k in COUNTS}
    setup = [t for d in devices for t in d['warm_capture_host_s']]
    arms['2'].update(per_repeat_capture_host_s=setup, capture_host_s=sum(setup),
                     eager_ratio=arms['1']['warm_s']/arms['2']['warm_s'])


def analyze(records, header, ticks):
    data = union.analyze(records, header, ticks, sizes=SIZES, library=queue_encoder_graph.LIB_SHA, verify=_work)
    for device in data['devices']:
        rows = records[device['slot']][0]['trial']['results']
        evidence = device['evidence']
        require(_same(evidence['1'], evidence['2']), 'Graph changed eager update or projection counts')
        for size in (1, 2):
            graph = next(r['graph'] for r in rows if r['size'] == size)
            evidence[str(size)]['graph'] = {k: graph[k] for k in COUNTS}
        require(all(evidence['1']['graph'][k] == evidence['2']['graph'][k] for k in COUNTS if k != 'captures'),
                'Different eager and graph padding or eligibility')
        captures = [r for r in rows if r['size'] == 2]
        require(all(r['graph']['capture_host_s'] <= sum(r['ppo_s']) for r in captures),
                'Capture setup exceeds measured PPO time')
        device['cold_capture_host_s'] = captures[0]['graph']['capture_host_s']
        device['warm_capture_host_s'] = [r['graph']['capture_host_s'] for r in captures[1:]]
        _summarize(device['combined'], [device])
    _summarize(data['combined'], data['devices'])
    data['note'] = ('Arms 0, 1 and 2 use ordered dense, padded eager and padded graph updates. '
                    'Two warm repeats per device include layout and both passes. Capture time is inside PPO. '
                    'Ratios compare with dense, eager_ratio with eager. Above one favors the measured arm. '
                    'Work counts each E428 tape once. Activity uses warm interiors. No new training games.')
    return data


def report(attempt):
    import encoder_graph_plan as plan
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Wrong experiment')
    pins = plan.build(check=True)
    require([job['name'] for job in plan.jobs()[0]] == JOBS, 'Wrong encoder jobs')
    archives = index.receipts(attempt/'campaign.log', attempt, pins['launch'], JOBS)
    records = {i: index.records(attempt, name, archives[name]) for i, name in enumerate(JOBS)}
    header, ticks = integrated_activity.read_trace(attempt, pins['launch'])
    return dict(pins=pins, archives=archives, **analyze(records, header, ticks))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False))
