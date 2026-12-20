"""Reciprocal Scratch league on the E689 registrations, starting after update 0.

Only current policies play. Exchange actor histories between the independent
processes after both TS audits. Every player keeps its own decisions.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from continued_source import ROUNDS, PINS
import continued_training as ordinary
import delivery_training
from encoder_matched import digest
from lagged_credit import _update
import ordered_actor
from paired_actor import _verify, SEATS
from stream_fixture import require

CONTROL = Path('.neural/extended-e689')
ORDINARY = dict(extend=True, dispatch=False, two_step=False)
PROTOCOL = 'current-pair-1-in-3-v1'
GAMES = 432


def roles(index, games=GAMES):
    """One visiting policy in each crossed game. Same role in the reverse fixture."""
    require(type(index) is int and 0 <= index < ROUNDS and type(games) is int
            and games > 0 and not games % 2, 'Invalid fixture')
    if index % 3 != 1:
        return ()
    # Within each pair of visits use both seats at each registration
    # index. Only public schedule indices determine assignments.
    order = sorted(range(games), key=lambda j: sha256(f'{PROTOCOL}/{index//6}/{j}'.encode()).digest())
    result = [None]*games
    for k, j in enumerate(order):
        result[j] = SEATS[(k + index//3) % 2]
    return tuple(result)


def seal(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()).hexdigest()


def folder(root, slot):
    return root/('ab'[slot]+'-graph')


def opening(slot):
    return folder(CONTROL/'graph', slot)/'0000.pt'


def assignment():
    total, _ = ordinary.report(CONTROL, ORDINARY)
    return dict(protocol=PROTOCOL, opening=[total['learners'][a]['checkpoints'][0] for a in 'ab'])


def check(base, plan):
    require(plan.keys() == {'protocol', 'opening'} and plan['protocol'] == PROTOCOL
            and len(plan['opening']) == len(set(plan['opening'])) == 2
            and all(digest(opening(s)) == pin for s, pin in enumerate(plan['opening'])),
            'Wrong reciprocal opening')
    ordinary.check(base, ORDINARY)
    return ROUNDS


def command(base, slot, target, plan):
    check(base, plan)
    args = ordinary.command(base, slot, target, ORDINARY)
    pos = args.index('--checkpoint')
    args[pos:pos+2] = ['--resume', str(opening(slot)), '--resume-sha256', plan['opening'][slot]]
    return args


def write_json(path, obj):
    with path.open('x', encoding='utf8') as out:
        json.dump(obj, out, allow_nan=False)


def read_json(path):
    return json.loads(path.read_bytes())


def verify_source(prepared, results, trajectories, sim, evidence, assignment):
    """Check both played seats, including recovered games, before separating them."""
    sequences, masks, _, _, decisions, extra = prepared
    n = len(assignment)
    require(n > 0 and len(sequences) == len(trajectories) == 2*n and not masks and not extra
            and len(results) == len(evidence) == len(sim.trace) == len(sim.digests) == n, 'Missing paired games')
    for j, side in enumerate(assignment):
        record = evidence[j]
        trace = sim.trace[j]
        require(record['deal'] == results[j]['i'] == j and record['winner'] == results[j]['winner'] in SEATS
                and record['digest'] == sim.digests[j] and record['steps']-record['passes'] == len(trace),
                'Mismatched referee or chance order')
        pair, tapes = sequences[2*j:2*j+2], trajectories[2*j:2*j+2]
        _verify(pair, tapes, trace, sim.digests[j])
        for seat, seq, tape in zip(SEATS, pair, tapes, strict=True):
            require(tape.rotation == (j, seat, seat == side)
                    and seq.result == (1 if record['winner'] == seat else -1)
                    and seq.rows[-1][3] == seq.result, 'Wrong policy, seat or outcome')
    require(decisions == sum(sum(int(row[1]) > 1 for row in seq.rows) for seq in sequences),
            'Lost sampled choices')


def bind(slot, index, assignment, policies, checked):
    return dict(slot=slot, index=index, roles=seal(assignment), policies=policies,
                workload=PINS['ab'[slot]], audit=seal(checked))


def merge(local, incoming, assignment, peer_checked):
    """Keep role order, replacing just the visitor with our matching away history.

    After exchange, two adjacent sequences can have the same outcome.
    Each has already received credit on its own complete original game.
    """
    n = len(assignment)
    require(n and len(local) == 2*n and len(incoming) == len(peer_checked) == n, 'Missing seat')
    result = list(local)
    for j, (seat, seq, checked) in enumerate(zip(assignment, incoming, peer_checked, strict=True)):
        role = SEATS.index(seat)
        require(checked['deal'] == j and checked['winner'] in SEATS
                and seq.result == (1 if seat == checked['winner'] else -1)
                and seq.rows[0][4] == role and seq.rows[-1][3] == seq.result, 'Misrouted away history')
        result[j*2+role] = seq
    require(len({id(s) for s in result}) == 2*n and all(s.rows[0][4] == i % 2
            for i, s in enumerate(result)), 'Duplicate or swapped history')
    return result


class League:
    def __init__(self, args, play, slot, plan, gate):
        from reciprocal_actor import CrossActor
        self.args, self.slot, self.plan, self.gate = args, slot, plan, gate
        self.root = args.output.parent
        self.cross = CrossActor(args, play)
        # The first active update resumes from the verified ordinary policy.
        self.live = None
        self.play = play
        self.proofs = []
        self.current = None
        self.last_sha = plan['opening'][slot]

    def source(self, slot, index):
        if index == 1:
            return opening(slot), self.plan['opening'][slot]
        self.gate.wait(f'saved-{2*(index-1)+slot}')
        path = folder(self.root, slot)/f'{index-1:04d}.pt'
        return path, read_json(path.with_suffix('.published.json'))['sha256']

    def __call__(self, *args, simulator, graphs, **kwargs):
        index = self.gate.index//2
        if self.live is None:
            # Actor reads the starting file for ancestry. The live network
            # itself comes from Boundary.restore and owns all future updates.
            from copy import copy
            setup = copy(self.args)
            setup.checkpoint = setup.resume
            self.live = delivery_training.Actor(setup, self.play)
            self.live.session = ordered_actor.attach(graphs, setup, self.live.teacher_free)
        if simulator.shadow:
            require(index == len(self.proofs)+1 and self.current is None, 'Repeated primary')
            assignment = roles(index)
            self.current = dict(index=index, assignment=assignment)
            if assignment:
                sources = [self.source(s, index) for s in range(2)]
                require(self.last_sha == sources[self.slot][1], 'Changed home policy')
                self.current.update(policies=[s[1] for s in sources], peer=sources[1-self.slot][0])
        ctx = self.current
        require(ctx and ctx['index'] == index, 'Recovery from wrong round')
        if not ctx['assignment']:
            return self.live(*args, simulator=simulator, graphs=graphs, **kwargs)
        return self.cross.play_cross(ctx['peer'], ctx['policies'][1-self.slot], ctx['assignment'],
                                     *args, simulator=simulator, graphs=graphs, **kwargs)

    def exchange(self, index, prepared, results, trajectories, sim, evidence):
        import reciprocal_tapes
        slot, peer = self.slot, 1-self.slot
        assignment, policies = self.current['assignment'], self.current['policies']
        verify_source(prepared, results, trajectories, sim, evidence, assignment)
        seqs, _, rollout, behavior, decisions, _ = prepared
        out, other = [folder(self.root, s)/f'{index:04d}.pt' for s in (slot, peer)]
        sending = [seqs[2*j+SEATS.index(role)] for j, role in enumerate(assignment)]
        path = out.with_suffix('.away.bin')
        offer = dict(binding=bind(slot, index, assignment, policies, evidence),
                     receipt=reciprocal_tapes.write(path, sending), physical_behavior=behavior.hexdigest(),
                     physical_decisions=decisions, physical_rows=sum(len(s.rows) for s in seqs))
        write_json(out.with_suffix('.offer.json'), offer)
        self.gate.signal(f'offer-{index}-{slot}')
        self.gate.wait(f'offer-{index}-{peer}')
        received = read_json(other.with_suffix('.offer.json'))
        audited = read_json(other.with_suffix('.audit.json'))['checked']
        require(received['binding'] == bind(peer, index, assignment, policies, audited),
                'Wrong recipient, policy age, audit or streamed deal')
        away = reciprocal_tapes.read(other.with_suffix('.away.bin'), received['receipt'], assignment)
        chosen = merge(seqs, away, assignment, audited)
        actual = sha256()
        for seq in chosen:
            _update(actual, seq)
        kept = sum(sum(int(row[1]) > 1 for row in seq.rows) for seq in chosen)
        count = sum(len(seq.rows) for seq in chosen)
        for key, value in (('rows', count), ('decisions', kept)):
            require(offer['physical_'+key] - offer['receipt'][key] + received['receipt'][key] == value,
                    'Inconsistent exchanged '+key)
        proof = dict(index=index, policies=policies, sent=seal(offer), received=seal(received),
                     decisions=kept, rows=count, behavior=actual.hexdigest())
        # No learner can start until the other has verified the complete
        # payload and matched both original independent audits.
        write_json(out.with_suffix('.paired.json'), proof)
        self.gate.signal(f'paired-{index}-{slot}')
        self.gate.wait(f'paired-{index}-{peer}')
        reverse = read_json(other.with_suffix('.paired.json'))
        require(proof['sent'] == reverse['received'] and proof['received'] == reverse['sent']
                and reverse['policies'] == policies and reverse['index'] == index, 'Unconfirmed seat exchange')
        path.unlink()
        return chosen, [], rollout, actual, kept, dict(reciprocal=proof)

    def accepted(self, index, prepared, results, trajectories, sim, checked):
        require(self.current['index'] == index and checked['streamed'] and len(results) == GAMES,
                'Expected the complete audited round')
        if self.current['assignment']:
            output = self.exchange(index, prepared, results, trajectories, sim, checked['checked'])
        else:
            require(not prepared[-1], 'Changed ordinary targets')
            output = (*prepared[:-1], dict(reciprocal=dict(index=index, home=self.last_sha)))
        self.current['proof'] = output[-1]['reciprocal']
        return output

    def finish(self, resume):
        ctx = self.current
        require(ctx['index'] == resume['next_iteration']-1 and 'proof' in ctx, 'Incomplete round')
        if ctx['assignment']:
            session = self.live.session
            require(not session.oom and not self.cross.graph.oom, 'Insufficient actor headroom')
            session.previous = [session.fast.replays, session.stock.replays, session.fallback]
            delivery = dict(live=session.previous, rival=[self.cross.graph.replays, self.cross.graph.fallback])
        else:
            self.live.finish(resume)
            delivery = self.live.proofs[-1]
        item = dict(proof=ctx['proof'], delivery=delivery)
        following = ctx['index']+1
        if following < ROUNDS and bool(roles(following)) != bool(ctx['assignment']):
            # A split collector and the ordinary ordered actor each need
            # their own graphs. Keep the actor cap and cumulative counters,
            # releasing captures before switching modes at a save boundary.
            import torch
            session = self.live.session
            caches = [session.fast, session.stock, self.cross.graph]
            require(not session.ledger.games and not any(c.oom for c in caches), 'Unfinished graph')
            torch.cuda.synchronize()
            item['retired'] = [len(c.entries) for c in caches]
            for cache in caches:
                cache.entries.clear()
        self.proofs.append(item)
        self.current = None

    def published(self, path):
        require(path.name == f'{len(self.proofs):04d}.pt', 'Unexpected save order')
        self.last_sha = digest(path)
        write_json(path.with_suffix('.published.json'), dict(sha256=self.last_sha))
