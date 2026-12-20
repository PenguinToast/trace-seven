"""CPU-only reciprocal exchange on two real E689 deals per stream.

Run from game/ with Bun on PATH and CUDA hidden. Use the two pinned
E686 parents. This checks the transport and routing before PPO, without
updating either network or writing anything to the production run folders.
"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import monotonic
from types import SimpleNamespace

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from continued_source import PARENTS, PINS, SEEDS
from duplex_worker import _Gate
from engine_release import EXE, EXE_SHA256
from lagged_credit import _update
from model import load
from native import Manual, _prepare_credit
from native_audit import POLICY_LIMIT, StreamAudit
from reciprocal import CONTROL, League, SEATS, folder, roles, write_json
from stream_fixture import require


INDEX = 1
VISITORS = roles(INDEX)[:2]


def rollout(root, slot, policies):
    arm = 'ab'[slot]
    data = PARENTS[arm]['path'].read_bytes()
    require(sha256(data).hexdigest() == policies[slot], 'Wrong home policy')
    spec = torch.load(BytesIO(data), weights_only=True, map_location='cpu')['schema']
    net, state = load(BytesIO(data), spec, 'cpu')
    require(state['metadata']['teacher_free'] is True and spec['profile'] == 'manual-compact-9-pass'
            and net.width == 192, 'Expected E686 Scratch')
    net.eval()
    raw = (CONTROL/(arm+'.json')).read_bytes()
    require(sha256(raw).hexdigest() == PINS[arm], 'Wrong E689 schedule')
    source = json.loads(raw)['rounds'][INDEX]
    n = len(VISITORS)
    info = dict(source, games=n, pairs=source['pairs'][:n], parallel=n, mode='policy', warmup=0,
                forced_passes=True, live_ice=True, subroutines=True, captions=True, run_history=True,
                access_links=True, current_links=True)
    target = folder(root, slot)
    target.mkdir()
    file = target/f'{INDEX:04d}.json'
    write_json(file, info)
    args = SimpleNamespace(output=target, device='cpu', bf16=False, shared_encoder=True,
                           packed_rollout=True, stream_audit=True, audit_workers=1,
                           repair_mismatches=True, reference=False)
    gate = _Gate(root, slot, (1, 1), False, float('inf'), None)
    league = League(args, play, slot, dict(opening=policies), gate)
    league.current = dict(index=INDEX, assignment=VISITORS, policies=policies)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    settings = dict(runtime='bun', parallel=n, seed=source['seed'], maxSteps=POLICY_LIMIT, bf16=False)
    torch.manual_seed(SEEDS[arm])
    with StreamAudit(file, 'bun', 1) as referee:
        sim = Manual(file, EXE, shadow=True, defer_hashes=True, audit=referee)
        # CrossActor tags original game IDs and records the interleaving of
        # both seats. The real exchange verifies these against every TS digest.
        results, tapes = league.cross.play_cross(
            PARENTS['ab'[1-slot]]['path'], policies[1-slot], VISITORS, settings, jobs, {'net': net},
            simulator=sim, graphs=None, sample=True, record=True, packed_rollout=True, pinned_readback=True)
        checked = referee.finish(results, sim.trace, sim.digests)
    write_json(file.with_suffix('.audit.json'), dict(checked=checked))
    prepared = _prepare_credit(results, tapes, n, False, None)
    return league, (INDEX, prepared, results, tapes, sim, checked)


def fingerprint(seq):
    # Bind every observation as well as the complete behavior and credit.
    d = sha256()
    for row in seq.rows:
        d.update(row)
    _update(d, seq)
    return seq.result, d.hexdigest()


def run(root):
    torch.set_num_threads(1)
    require(set(VISITORS) == set(SEATS) and sha256(EXE.read_bytes()).hexdigest() == EXE_SHA256,
            'Expected both visiting seats and E678 simulator')
    policies = [PARENTS[a]['checkpoint'] for a in 'ab']
    # The actor adapter temporarily changes the packed forward in this
    # process. Only exchange the verified tapes concurrently.
    launches = [rollout(root, s, policies) for s in range(2)]
    played = [[fingerprint(seq) for seq in args[1][0]] for _, args in launches]
    with ThreadPoolExecutor(max_workers=2) as pool:
        futures = []
        for league, args in launches:
            league.gate.deadline = monotonic() + 15
            futures.append(pool.submit(league.exchange, *args))
        outputs = [f.result() for f in futures]

    visited = set()
    rows = decisions = 0
    for slot, (sequences, masks, rollout_hash, behavior, count, info) in enumerate(outputs):
        origin = launches[slot][1][1]
        require(len(sequences) == 2*len(VISITORS) and not masks and rollout_hash.digest() == origin[2].digest(),
                'Changed physical rollout')
        h = sha256()
        local = 0
        for k, seq in enumerate(sequences):
            deal, seat = divmod(k, 2)
            source = 1-slot if VISITORS[deal] == SEATS[seat] else slot
            require((source, k) not in visited and fingerprint(seq) == played[source][k]
                    and seq.rows[0][4] == seat, 'Wrong source or changed trajectory')
            visited.add((source, k))
            _update(h, seq)
            rows += len(seq.rows)
            local += sum(int(row[1]) > 1 for row in seq.rows)
        require(behavior.hexdigest() == h.hexdigest() == info['reciprocal']['behavior']
                and local == count == info['reciprocal']['decisions'], 'Changed PPO behavior')
        decisions += count
    require(len(visited) == 4*len(VISITORS) and not list(root.rglob('*.bin'))
            and decisions == sum(args[1][4] for _, args in launches), 'Incomplete exchange or stale payload')
    return dict(verified_games=2*len(VISITORS), seats=len(visited), rows=rows, decisions=decisions,
                steps=sum(row['steps'] for _, args in launches for row in args[-1]),
                visitors=VISITORS, behaviors=[out[3].hexdigest() for out in outputs])


if __name__ == '__main__':
    with TemporaryDirectory() as directory:
        print(json.dumps(run(Path(directory)), allow_nan=False))
