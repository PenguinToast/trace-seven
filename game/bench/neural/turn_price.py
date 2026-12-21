"""First nominal one-credit gap on a public compact Runner menu, development only.

Caller observes each neural row, takes the usual draw even on the treatment
row, then calls choose. At most one credit action changes. The policy plays
out the rest of the game, including whether to run and how to break.
"""
from hashlib import sha256
import struct

import numpy as np

from plans import main_action, site
from price_field import BUDGETS, PAIRS, nominal


# Positive counters currently spendable on printed breaker abilities in
# a basic run. Cezve separately requires a central. No future trigger gains,
# refunds, event funding or guesses about hosted cards and suppression.
RUN_SOURCES = {'mantle', 'trickster_taka', 'penumbral_toolkit', 'methuselah', 'touchstone'}
BREAKERS = set().union(*PAIRS.values())


def basic(state):
    return main_action(state) and state[14] >= 2


class Detector:
    def __init__(self, ids):
        """Pass schema print IDs in encoder order, without a padding entry."""
        self.ids = ('', *ids)
        if len(set(self.ids)) != len(self.ids):
            raise ValueError('Duplicate print ID')

    def scan(self, state, board, actions):
        """Return eligible destinations in public server order before sampling.

        Each has one known rezzed ice, a visible matching rig breaker and
        clicks for both actions. Price is the nominal single-stop estimate
        plus the visible toll, not a guarantee of access or a profitable run.
        """
        if not basic(state):
            return []
        credits = np.flatnonzero(actions[:, 1] == 1)
        if len(credits) != 1:
            return []
        credit = int(credits[0])
        rig = board[(board[:, 1] == 13) & (board[:, 6] == 0)]
        pieces = [(self.ids[int(b[0])], b) for b in rig]
        breakers = [dict(id=name, strength=int(b[12])) for name, b in pieces if name in BREAKERS]
        if not breakers:
            return []
        shared = sum(int(b[8]) for name, b in pieces if name in RUN_SOURCES)
        central = sum(int(b[8]) for name, b in pieces if name == 'cezve')
        candidates = []
        for i in np.flatnonzero(actions[:, 1] == 3):
            target, fee, clicks = map(int, actions[i, [3, 5, 6]])
            if not 0 < target <= len(board) or fee < 0 or (
                    max(1, int(actions[credit, 6])) + max(1, clicks) > state[14]):
                continue
            server = board[target-1]
            if server[1] != 14 or server[5] != 1 or server[8] != 1:
                continue
            ice = board[(board[:, 1] == 15) & (board[:, 21] == target)]
            if len(ice) != 1 or not ice[0, 5] or ice[0, 6] or not ice[0, 0]:
                continue
            guard = dict(id=self.ids[int(ice[0, 0])], strength=int(ice[0, 12]))
            cost = nominal(guard, breakers, bool(state[28]))
            if cost is None:
                continue
            counters = shared + (0 if server[13] else central)
            funds = int(state[13]) + int(state[12]) + counters
            price = cost + fee
            delta = funds - price
            candidates.append(dict(
                turn=int(state[2]), clicks=int(state[14]), credits=int(state[13]),
                bad_pub=int(state[12]), counters=counters, funds=funds, price=price,
                fee=fee, guard=guard, delta=delta, budget=BUDGETS[max(-2, min(2, delta)) + 2],
                site=site(board, target), remote=bool(server[13]), advancement=int(server[7]),
                attack=int(i), credit=credit))
        return sorted(candidates, key=lambda c: c['site']['ordinal'])


def continuation(event, board, actions, sampled):
    """Describe the next natural choice, re-resolving the visible server."""
    if actions[sampled, 1] != 3:
        return 'credit' if actions[sampled, 1] == 1 else 'other'
    target = int(actions[sampled, 3])
    if not 0 < target <= len(board) or board[target-1, 1] != 14:
        raise ValueError('Invalid run destination')
    if board[target-1, 2] != event['site']['ordinal']:
        return 'other-run'
    return 'same-run' if site(board, target) == event['site'] else 'site-changed'


class Trial:
    """One game. Hash every observed neural row and its unmodified draw."""

    def __init__(self, detector, arm='baseline'):
        if arm not in ('baseline', 'credit'):
            raise ValueError('Unknown arm')
        self.detector, self.arm = detector, arm
        self.exposure = dict.fromkeys(('main', 'basic', 'priced', *BUDGETS), 0)
        self.event = self.follow = self.prefix = self.pending = None
        self.changed = False
        self.trace = sha256()
        self.rows = 0

    def observe(self, state, board, actions):
        """Register one unpadded compact row. Return only a new first short event."""
        if self.pending is not None:
            raise ValueError('Missing policy draw')
        if (state.shape != (48,) or board.shape[1:] != (32,) or actions.shape[1:] != (36,)
                or not len(actions) or not len(board) or not board[:, 1].all() or not actions[:, 1].all()):
            raise ValueError('Expected unpadded compact menu')
        self.trace.update(struct.pack('<II', len(board), len(actions)))
        for x in (state, board, actions):
            self.trace.update(np.ascontiguousarray(x, dtype='<i4'))
        self.rows += 1
        root = None
        if basic(state):
            candidates = self.detector.scan(state, board, actions)
            self.exposure['main'] += 1
            self.exposure['basic'] += int(np.count_nonzero(actions[:, 1] == 3))
            self.exposure['priced'] += len(candidates)
            for candidate in candidates:
                self.exposure[candidate['budget']] += 1
                if self.event is None and candidate['budget'] == 'short':
                    self.event = root = candidate
        self.pending = state, board, actions, root
        return root

    def choose(self, sampled, probabilities=None):
        if self.pending is None:
            raise ValueError('Missing observation')
        state, board, actions, root = self.pending
        sampled = int(sampled)
        if not 0 <= sampled < len(actions):
            raise ValueError('Illegal sampled move')
        self.pending = None
        self.trace.update(struct.pack('<I', sampled))
        if root is not None:
            self.prefix = self.trace.hexdigest()
            p_attack = p_credit = None
            if probabilities is not None:
                p = np.asarray(probabilities, dtype=float)
                if p.shape != (len(actions),) or not np.all(p >= 0) or not np.isclose(p.sum(), 1.):
                    raise ValueError('Expected unpadded probabilities')
                p_attack, p_credit = float(p[root['attack']]), float(p[root['credit']])
            choice = 'attack' if sampled == root['attack'] else 'credit' if sampled == root['credit'] else 'other'
            root.update(sampled=sampled, kind=int(actions[sampled, 1]), choice=choice,
                        p_attack=p_attack, p_credit=p_credit)
            if self.arm == 'credit':
                self.changed = sampled != root['credit']
                return root['credit']
        elif self.event is not None and self.follow is None and state[0] == 1:
            if state[2] != self.event['turn'] or not state[1]:
                self.follow = 'turn-ended'
            elif main_action(state):
                self.follow = continuation(self.event, board, actions, sampled)
        return sampled

    def finish(self, game):
        if self.pending is not None or not self.rows:
            raise ValueError('Missing policy draw')
        result = {key: game.get(key) for key in
                  ('winner', 'steps', 'reason', 'step_cap', 'lists', 'corp', 'runner', 'schedule')}
        follow = self.follow
        if self.event and follow is None:
            follow = 'game-ended' if result['winner'] else 'incomplete'
        return dict(**result, arm=self.arm, exposure=self.exposure, event=self.event, follow=follow,
                    prefix=self.prefix or self.trace.hexdigest(), trace=self.trace.hexdigest(),
                    changed=self.changed, rows=self.rows)


def audit(baseline, treated):
    """Check matched draws through the root and whole games for no-op pairs."""
    if baseline['arm'] != 'baseline' or treated['arm'] != 'credit' or baseline['changed']:
        raise ValueError('Wrong arms')
    if any(baseline[k] != treated[k] for k in ('corp', 'runner', 'lists', 'schedule', 'prefix')):
        raise ValueError('Divergent deal, observation or sampled prefix')
    event = baseline['event']
    if event != treated['event']:
        raise ValueError('Different intervention events')
    if treated['changed'] != (event is not None and event['sampled'] != event['credit']):
        raise ValueError('Incorrect intervention')
    if not treated['changed'] and any(baseline[k] != treated[k] for k in
                                      ('winner', 'steps', 'reason', 'step_cap', 'trace', 'rows', 'follow', 'exposure')):
        raise ValueError('Unchanged game diverged')
