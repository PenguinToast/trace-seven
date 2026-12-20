"""Verify the complete E802 pair across the interrupted fourth update, on CPU."""
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_trial as trial
import scatter_readback as ledger
from scatter_readback import GAMES, PHASES, read, require


# Last write of the failed launcher's error log, including shutdown.
FAILURE_END = 1797776540.0191104
FAILURE_LOG = '945fb8a72cdaa6a6f4d58496b4c5cfbd141a526f9f20c4c5eee2eeec8727f28e'
START = trial.START
ROUNDS = 24


def clock(root):
    resumed = root == trial.RECOVERY
    graph = root/'graph'
    info = read(graph/'clock.json')
    require(info['starts'] == [START if resumed else 0]*2 and info['rounds'] == ROUNDS
            and info['serial'] is False and info['fresh'] == 'graph' and info['continuation'] == trial.CONFIG
            and info['caps'] == ([.27, .65] if resumed else [.37, .55])
            and info.get('anchor_resume', False) is resumed and 'scatter_resume' not in info
            and all(info[k] is True for k in ('early_release', 'tail_release', 'delivery')),
            'Changed anchored run')
    traces = [list(map(json.loads, (graph/f'{i}.jsonl').read_bytes().splitlines())) for i in (0, 1)]
    if resumed:
        return ledger.completion(graph, info, traces)
    require(root == trial.ROOT and ledger.digest(root/'train.err') == FAILURE_LOG
            and not (graph/'finish.json').exists(), 'Changed failure evidence')
    elapsed = FAILURE_END-info['unix_start']
    for slot, trace in enumerate(traces):
        expected = [(2*i+slot, k) for i in range(START) for k in PHASES]
        expected += [(2*START+slot, k) for k in PHASES[:3-slot]]
        require([(e['index'], e['event']) for e in trace] == expected
                and all(a['clock'] < b['clock'] for a, b in zip(trace, trace[1:]))
                and info['start'] < trace[0]['clock'] < trace[-1]['clock'] <= info['start']+elapsed,
                'Unexpected interruption point')
    return dict(seconds=elapsed, unix_start=info['unix_start'], unix_end=FAILURE_END,
                end_source='failure log last write', failure_sha256=FAILURE_LOG,
                last_save_s=traces[1][-3]['clock']-info['start'])


def arguments(root, slot, plan):
    arm = 'ab'[slot]
    folder = root/'graph'/(arm+'-graph')
    args = trial.native.arguments(trial.training.command(root, slot, folder, trial.CONFIG))
    resumed = root == trial.RECOVERY
    expected = dict(vars(args), profile='manual-compact-9-pass', workload_sha256=plan.pins[arm],
                    initial_sha256=plan.fingerprints[arm], start_iteration=START if resumed else 0,
                    checkpoint_sha256=None if resumed else plan.fingerprints[arm])
    del expected['mechanics_weight'], expected['action_attention_lr']
    recorded = read(folder/'args.json')
    require(json.loads(json.dumps(expected, default=str)) == recorded, 'Changed anchored recipe')
    if not resumed:
        ordinary = read(trial.controls.ROOT/'graph'/folder.name/'args.json')
        require('anchor_credit' not in ordinary and recorded == dict(ordinary, anchor_credit=True,
                output=str(folder), workload=str(args.workload)), 'Changed matched settings')
    return args


def ordinary(log, proofs, start, end):
    require(len(proofs) == (end-start if start else 0) and all('scatter' not in p for p in proofs),
            'Missing delivery or unexpected scatter crossover')
    return []


def credit(i, meta, update, timer, n, parent):
    p = update['anchor_credit']
    hashes = [update['behavior_sha256'], update['baseline_behavior_sha256'], p['reference_sha256']]
    require(meta['anchor_credit'] is True and meta['resume']['config']['anchor_credit'] is True
            and p['coefficient'] == trial.anchor_learner.COEFFICIENT and p['parent'] == parent
            and timer['credit_s'] >= p['seconds'] > 0 and p['rows'] == n
            and n >= update['decisions'] == p['corp']['choices'] + p['runner']['choices']
            and all(len(h) == 64 and len(bytes.fromhex(h)) == 32 for h in hashes)
            and (hashes[0] == hashes[1]) == (i == 0), 'Wrong frozen reference or credit inputs')
    for side in ('corp', 'runner'):
        r = p[side]
        require(all(map(math.isfinite, r.values())) and r['base2'] > 0 and 0 <= r['changed'] <= r['choices']
                and (r['changed'] == r['kl'] == r['change2'] == r['sampled'] == 0 if i == 0
                     else min(r['changed'], r['kl'], r['change2']) > 0), 'Wrong actor credit')
    return p


def learner(slot, failed_s, resumed_s):
    arm = 'ab'[slot]
    plan = trial.training.check(trial.ROOT, trial.CONFIG)
    old, new = (arguments(root, slot, plan) for root in (trial.ROOT, trial.RECOVERY))
    raw = old.workload.read_bytes()
    require(raw == new.workload.read_bytes(), 'Changed deals after restart')
    rounds = trial.native.schedules(json.loads(raw), ROUNDS, old.parallel)
    rng = ledger.np.random.default_rng(plan.seeds[arm])
    receipts = []

    def check(i, meta, update, timer, n):
        require(i == len(receipts), 'Out-of-order credit')
        receipts.append(credit(i, meta, update, timer, n, plan.fingerprints[arm]))

    trial.opening(old.output, 2)
    trailing = ('arena', 'verified', 'replays', 'iteration')[:4-slot]
    prefix, schema, _ = ledger.segment(old, raw, rounds, 0, START, failed_s, rng, plan.ages[arm], plan,
                                      trailing=trailing, delivery=ordinary, validate_update=check)
    require(prefix['checkpoints'][-1] == trial.HASHES[slot], 'Changed restore boundary')
    trial.check_replay(new.output, slot)
    boundary = dict(ledger.restore(new, raw, rounds, schema, start=START), adam_steps=prefix['final_step'],
                    matched_actions=sum(map(len, read(new.output/f'{START:04d}.choices.json'))),
                    matched_audits=GAMES)
    suffix, _, _ = ledger.segment(new, raw, rounds, START, ROUNDS, resumed_s, rng, prefix['final_step'],
                                  plan, trailing=(), delivery=ordinary, validate_update=check)
    totals = {k: prefix[k]+suffix[k] for k in ('games', 'decisions', 'observations', 'passes', 'steps',
                                              'replayed', 'disputed', 'checkpoints')}
    require(len({r['reference_sha256'] for r in receipts}) == ROUNDS
            and sum(r['rows'] for r in receipts) == totals['observations'], 'Lost reference inputs')
    return dict(totals, prefix=prefix, resume=boundary, suffix=suffix, final_step=suffix['final_step'],
                reference_s=sum(p['seconds'] for p in receipts), final_cost=receipts[-1])


def report():
    trial.check()
    failed = clock(trial.ROOT)
    timeline = clock(trial.RECOVERY)
    idle = timeline['unix_start']-failed['unix_end']
    require(idle >= 0, 'Overlapping launches')
    seconds = failed['seconds'] + timeline['seconds']
    learners = {arm: learner(slot, failed['seconds'], timeline['seconds']) for slot, arm in enumerate('ab')}
    games, choices = (sum(v[k] for v in learners.values()) for k in ('games', 'decisions'))
    trained = sum(v['suffix']['games'] for v in learners.values())
    timeline.update(games=trained, games_h=trained*3600/timeline['seconds'])
    require(games == 20736 and len({h for v in learners.values() for h in v['checkpoints']}) == 2*ROUNDS,
            'Repeated checkpoint or missing games')
    return dict(games=games, decisions=choices, seconds=seconds, games_h=games*3600/seconds,
                decisions_s=choices/seconds, idle_excluded_s=idle, failed=failed, timeline=timeline,
                end_to_end_seconds=seconds+idle, end_to_end_games_h=games*3600/(seconds+idle),
                learners=learners, note='Both launches include startup, shutdown and interrupted work. '
                'Only saved games count. Failure end uses the launcher error log timestamp. The first '
                'launch lost its delivery and handoff ledgers. Both retries match the original tapes '
                'and audits. Resumed training used ordinary actor packing throughout.')
