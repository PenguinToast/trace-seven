"""Validate per-update exposure for the fixed versus rotating Scratch peers.

Run from game/ with Bun available, using the E475 deal generator and both
original registrations. No games are played. Opponent assignment must match
at every update, registration index and seat across all four seeds.
"""
from collections import Counter
from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
import heads_replicates as heads
from index_replicates import fingerprint
from lagged_credit import rotation
from lagged_proof import _roles
from peer_league import assignment, NAMES, PEERS, require, SEEDS
from segment_plan import members, read_plan
import warm_plan as prior


WORKLOADS = {
    'peer-a': '2b3e8de51af537cd893e9da0aedd9b289357240da851f50b6f8e017adc36e457',
    'peer-b': 'be3f3faa60ac9a8dfcd8a0b2bfc27b1d8fd143d9308d881a56fb8014434f3e74',
    'peer-c': '76c0acc89e7e264aed2430111aeacb5b97229ccc0a106a324f928dd3790e310d',
    'peer-d': '77e0970a35ee66bdbf505bb606def768ae1341fb99161b952a2c552768c7e3c5',
}


def coverage(role_seeds):
    """The key includes the actual opponent and registration, independent of shuffle."""
    require(len(role_seeds) == len(set(PEERS)) == len(SEEDS) == 4, 'Expected four distinct peers')
    arms = (Counter(), Counter())
    for seed, role_seed in zip(SEEDS, role_seeds, strict=True):
        for i in range(40):
            roles = rotation(432, role_seed, i)
            require(_roles(role_seed, i, 432) == sha256(json.dumps(roles, separators=(',', ':')).encode()).hexdigest()
                    and roles.count('corp') == roles.count('runner') == 54
                    and roles.count(None) == 324, 'Changed peer seat assignment')
            for lane in ('lane0', 'lane1'):
                a = assignment(seed, lane, i)
                arms[a['rotating']].update((i, j, side, a['peer_sha256'])
                                           for j, side in enumerate(roles) if side)
    fixed, rotating = arms
    require(sum(fixed.values()) == sum(rotating.values()) == 17280
            and all(max(counts.values()) == 1 for counts in arms), 'Unexpected peer exposure')
    return sum((fixed-rotating).values())


def workload(probe, name):
    label = name+'-0'
    raw = subprocess.check_output(['bun', probe, '--seed', label, '--rounds', '40', '--shards', '1', '--shard', '0'])
    require(sha256(raw).hexdigest() == WORKLOADS[name], 'Changed deal generation')
    rounds = heads.workload(raw, label, replace(heads.HEADS, rounds=40), links='current')
    encoded = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
    require(sha256(encoded).hexdigest() == prior.REGISTRATIONS, 'Changed registration sequence')
    return raw


def print_exposure(raw, role_seed):
    """Count print availability after the two frozen seats per eight games are removed."""
    learner, frozen = Counter(), Counter()
    per_update = []
    for step, r in enumerate(json.loads(raw)['rounds']):
        roles = rotation(432, role_seed, step)
        seen = set()
        for pair, role in zip(r['pairs'], roles, strict=True):
            for deck, seat in zip(pair, ('corp', 'runner'), strict=True):
                require(deck['side'] == seat, 'Unexpected registration seat')
                prints = {deck['identity'], *deck['cards']}
                if role == seat:
                    frozen.update(prints)
                else:
                    learner.update(prints)
                    seen.update(prints)
        per_update.append(len(seen))
    require(len(learner) == 613 and len(per_update) == 40, 'Incomplete learner print coverage')
    return dict(learner_prints=len(learner), frozen_prints=len(frozen),
                learner_min_lists=min(learner.values()), per_update_min=min(per_update),
                complete_updates=per_update.count(613))


def report():
    from peer_league import ROLE_SEED
    jobs, lanes, files = read_plan(prior.TARGET)
    require(fingerprint([jobs, lanes, files]) == prior.PLAN and dual_queue.plan(prior.TARGET)[1] == prior.LAUNCH
            and tuple(WORKLOADS) == NAMES and len(set(WORKLOADS.values())) == 4, 'Wrong peer inputs')
    with tempfile.TemporaryDirectory(dir='.neural') as tmp:
        overlay = Path(tmp)
        members(prior.TARGET, jobs, files, overlay=overlay, replace={'bun', prior.EXE, prior.PAST,
                prior.parent_file('warm-a'), prior.parent_file('warm-b')})
        for name in NAMES:
            raw = workload(overlay/'.neural/bounded-ab-source/bench/rust/policy_probe.ts', name)
            # The registration digest and role schedule are common to all seeds.
            if name == NAMES[0]:
                exposure = print_exposure(raw, ROLE_SEED)
    matched = coverage([ROLE_SEED]*4)
    require(matched == 0, 'Unmatched peer exposures')
    return dict(workloads=WORKLOADS, registrations=prior.REGISTRATIONS, role_seed=ROLE_SEED, exposure=exposure,
                games_per_arm=69120, peer_games_per_arm=17280, unmatched=matched,
                unmatched_with_independent_roles=coverage(SEEDS))


if __name__ == '__main__':
    print(json.dumps(report()))
