"""E1364. Recover only retired or disputed two-round continuations.

Call supplement after Recorder.verified. A replacement begins at the
original opening with fresh state for both seats. It cannot itself retire.
No partial result is returned on malformed frames or failed verification.
"""
from time import perf_counter

from checkpoint_window import require
import fork_batch
import fork_wire


def supplement(net, exe, work, live, *, bf16=False, graphs=None, workers=1, compact=True):
    require(exe is not None, 'Missing native actor')
    ids = [i for i, root in enumerate(live['data']) if 'tick' in root]
    replayed = live['replayed']
    require(replayed == sorted(set(replayed)) and all(
        type(i) is int and 0 <= i < len(live['data']) for i in replayed), 'Invalid live repairs')
    known = set(replayed).intersection(ids)
    timings = {}

    def play(group, actor, phase):
        start = perf_counter()

        def drive(plans, answer):
            return fork_wire.provisional(actor, work, plans, answer, recover=actor is not None)

        values, cuts, rows = fork_batch.attempt(net, live, group, drive, bf16=bf16,
                                                graphs=graphs, restartable=True)
        simulated = perf_counter()
        candidates = [c for c in cuts if c['end'] != 'retired']
        disputes = fork_wire.referee(work, candidates, workers=workers, compact=compact,
                                     report=actor is not None) if candidates else {}
        timings[phase] = dict(rows=rows, actor_s=simulated-start, verify_s=perf_counter()-simulated)
        return values, cuts, disputes

    values, cuts, disputes = play([i for i in ids if i not in known], exe, 'native')
    retired = {c['deal']: c['steps'] for c in cuts if c['end'] == 'retired'}
    retry = sorted(known | retired.keys() | disputes.keys())
    for i in disputes:
        del values[i]
    accepted = {c['deal']: c for c in cuts if c['deal'] in values}
    if retry:
        replacements, fresh, rejected = play(retry, None, 'reference')
        require(not rejected and set(replacements) == set(retry) and set(retry).isdisjoint(values),
                'Invalid replacement records')
        values.update(replacements)
        accepted.update((c['deal'], c) for c in fresh)
    require(set(values) == set(accepted) == set(ids), 'Incomplete two-round supervision')
    stats = dict(ordinary=sorted(known), retired=retired, disputed=disputes, replayed=retry, **timings)
    return {i: values[i] for i in ids}, [accepted[i] for i in ids], stats
