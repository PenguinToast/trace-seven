"""E848. Verify every saved update before and after the local memory interruption."""
from io import BytesIO
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_trial as trial
import scatter_readback as ledger
from scatter_readback import GAMES, PHASES, ROUNDS, read, require
from reference_kl import Reference, fingerprint
from reference_trial import CONFIG, HASHES, RECOVERY, ROOT, START


FAILURE_END = 1797790148.6061275
FAILURE_LOG = '69a2ba22b5cf602f6593e85316a765b16b1c5cc2785f2c7af827c7f0eaac2c96'
INTERRUPTED = {'choices': 'cb511ce227f44d26b6fa4e3ec18791769795d56e764c043027478710f8d1c2ed',
               'audit': '801343f641fa188aef2c945bd24a6a8165e49b7118faeb1ae9999657db8fec9f'}


def clock(root):
    resumed = root == RECOVERY
    graph = root/'graph'
    info = read(graph/'clock.json')
    require(info['starts'] == [START if resumed else 0]*2 and info['rounds'] == ROUNDS
            and info['serial'] is False and info['fresh'] == 'graph' and info['continuation'] == CONFIG
            and info['caps'] == (trial.CAPS if resumed else [.27, .65])
            and 'anchor_resume' not in info and 'scatter_resume' not in info
            and all(info[k] is True for k in ('early_release', 'tail_release', 'delivery')),
            'Changed E848 launch')
    events = [list(map(json.loads, (graph/f'{slot}.jsonl').read_bytes().splitlines())) for slot in (0, 1)]
    if resumed:
        require(info['reference_resume'] == trial.crossover(arguments(root, 0)), 'Changed remaining crossover')
        return ledger.completion(graph, info, events)
    require(root == ROOT and ledger.digest(root/'run.err') == FAILURE_LOG and not (graph/'finish.json').exists()
            and 'reference_resume' not in info, 'Changed E848 failure evidence')
    for kind, sha in INTERRUPTED.items():
        require(ledger.digest(graph/'a-graph'/f'{START:04d}.{kind}.json') == sha
                and not (graph/'b-graph'/f'{START:04d}.{kind}.json').exists(), 'Different uncommitted rollout')
    elapsed = FAILURE_END-info['unix_start']
    for slot, trace in enumerate(events):
        expected = [(2*i+slot, phase) for i in range(START) for phase in PHASES]
        expected += [(2*START+slot, phase) for phase in PHASES[:2-slot]]
        require([(r['index'], r['event']) for r in trace] == expected
                and all(a['clock'] < b['clock'] for a, b in zip(trace, trace[1:]))
                and info['start'] < trace[0]['clock'] < trace[-1]['clock'] <= info['start']+elapsed,
                'Unexpected interruption point')
    return dict(seconds=elapsed, unix_start=info['unix_start'], unix_end=FAILURE_END,
                failure_sha256=FAILURE_LOG, last_save_s=events[1][-2]['clock']-info['start'])


def arguments(root, slot):
    arm = 'ab'[slot]
    folder = root/'graph'/(arm+'-graph')
    args = trial.native.arguments(trial.training.command(root, slot, folder, CONFIG))
    old = read(trial.controls.ROOT/'graph'/folder.name/'args.json')
    expected = dict(old, reference_kl=True, workload=str(args.workload), output=str(folder))
    if root == RECOVERY:
        expected.update(start_iteration=START, checkpoint=None, checkpoint_sha256=None,
                        resume=str(trial.checkpoint(slot)), resume_sha256=HASHES[slot])
    actual = dict(vars(args), profile='manual-compact-9-pass',
                  **{k: expected[k] for k in ('workload_sha256', 'initial_sha256', 'checkpoint_sha256', 'start_iteration')})
    del actual['mechanics_weight'], actual['action_attention_lr']
    require(json.loads(json.dumps(actual, default=str)) == expected, 'Changed E848 arguments')
    if root == ROOT or (root/'graph').exists():
        require(read(folder/'args.json') == expected, 'Changed E848 learner settings')
    return args


def learner(slot, failed_s, resumed_s=None):
    arm = 'ab'[slot]
    plan = trial.training.check(ROOT, CONFIG)
    old, new = (arguments(root, slot) for root in (ROOT, RECOVERY))
    trial.opening(old.output)
    raw = old.workload.read_bytes()
    require(new.workload.read_bytes() == raw, 'Changed E848 schedule')
    rounds = trial.native.schedules(json.loads(raw), ROUNDS, old.parallel)
    rng = ledger.np.random.default_rng(plan.seeds[arm])
    receipts, epochs = [], []
    source = torch.load(old.checkpoint, weights_only=True, map_location='cpu')
    expected = fingerprint(source['model'])
    del source

    def check(i, meta, update, timer, n):
        nonlocal expected
        require(i == len(receipts) and meta['reference_kl'] is meta['resume']['config']['reference_kl'] is True
                and 'anchor_credit' not in meta and update['reference_kl']['rows'] == n
                and update['reference_kl']['seconds'] <= timer['credit_s'], 'Changed regularizer or credit clock')
        if i and i % trial.PERIOD == 0:
            prior = torch.load(new.output/f'{i-1:04d}.pt', map_location='cpu', weights_only=True)
            expected = fingerprint(prior['model'])
        trial.verify(i, plan.fingerprints[arm], update, epochs[2*i:2*i+2], expected, meta['resume']['reference_state'])
        receipts.append(update['reference_kl'])

    def delivery(log, proofs, start, end):
        epochs.extend(r['ppo'] for r in log if 'ppo' in r)
        require(len(epochs) == 2*end, 'Wrong PPO pass count')
        return ledger.lane(log, proofs, **trial.crossover(new)) if start else []

    prefix, schema, _ = ledger.segment(old, raw, rounds, 0, START, failed_s, rng, plan.ages[arm], plan,
                                       delivery=delivery, validate_update=check)
    require(prefix['checkpoints'][-1] == HASHES[slot], 'Changed final committed update')
    boundary = dict(ledger.restore(new, raw, rounds, schema, start=START), adam_steps=prefix['final_step'])
    with torch.random.fork_rng(devices=[]):
        model, state = trial.native.load(BytesIO(new.resume.read_bytes()), schema, 'cpu')
        ref = Reference(model, plan.fingerprints[arm], START, state['metadata']['resume']['reference_state'])
        require(ref.sha == expected and ref.next == START, 'Wrong frozen reference at restart')
        boundary['reference_sha256'] = ref.sha
    if resumed_s is None:
        return boundary
    boundary.update(matched_actions=trial.retry(new.output), matched_audits=0 if slot else GAMES)
    suffix, _, _ = ledger.segment(new, raw, rounds, START, ROUNDS, resumed_s, rng, prefix['final_step'], plan,
                                  trailing=(), delivery=delivery, validate_update=check)
    totals = {k: prefix[k]+suffix[k] for k in ('games', 'decisions', 'observations', 'passes', 'steps',
                                              'replayed', 'disputed', 'checkpoints')}
    require(len({p['reference_sha256'] for p in receipts}) == ROUNDS
            and sum(p['rows'] for p in receipts) == totals['observations'], 'Incomplete reference histories')
    return dict(totals, prefix=prefix, suffix=suffix, resume=boundary, final_step=suffix['final_step'],
                reference_s=sum(p['seconds'] for p in receipts),
                reset_iterations=[i for i, p in enumerate(receipts) if p['reset']],
                mean_reference_kl=sum(p['reference_kl']*p['choices'] for p in epochs)/sum(p['choices'] for p in epochs))


def preflight():
    import continuation_index as index
    trial.check()
    failed = clock(ROOT)
    RECOVERY.mkdir(exist_ok=True)
    require(not (RECOVERY/'graph').exists(), 'Recovery already attempted')
    for arm in 'ab':
        path = RECOVERY/(arm+'.json')
        if not path.exists():
            with path.open('xb') as out:
                out.write((ROOT/path.name).read_bytes())
    plan = trial.training.check(RECOVERY, CONFIG)
    index.check_fresh(index.requested(RECOVERY, CONFIG, plan), index.attempts())
    return {arm: learner(slot, failed['seconds']) for slot, arm in enumerate('ab')}


def report():
    trial.check()
    failed, timeline = clock(ROOT), clock(RECOVERY)
    seconds = failed['seconds'] + timeline['seconds']
    idle = timeline['unix_start']-failed['unix_end']
    require(idle >= 0, 'Overlapping E848 launches')
    learners = {arm: learner(slot, failed['seconds'], timeline['seconds']) for slot, arm in enumerate('ab')}
    games, choices = (sum(v[k] for v in learners.values()) for k in ('games', 'decisions'))
    trained = sum(v['suffix']['games'] for v in learners.values())
    timeline.update(games=trained, games_h=trained*3600/timeline['seconds'])
    require(games == 20736 and len({h for v in learners.values() for h in v['checkpoints']}) == 2*ROUNDS,
            'Repeated or incomplete E848 training')
    return dict(games=games, decisions=choices, seconds=seconds, games_h=games*3600/seconds,
                decisions_s=choices/seconds, idle_excluded_s=idle, failed=failed, timeline=timeline,
                end_to_end_seconds=seconds+idle, end_to_end_games_h=games*3600/(seconds+idle), learners=learners,
                note='Both process clocks include interrupted work. Only committed games count. The failed '
                     'launch lacks final delivery ledgers. Its end uses the error log timestamp.')
