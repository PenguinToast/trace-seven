"""Two audited, full-length CPU games for one two-round Runner comparison.

Keep the live draws exactly as in catalog_batch. After independent replay,
branch on an eligible opening using the saved memories of both players.
The extra game only contributes its score at the next two-round boundary.
"""
from dataclasses import asdict
from hashlib import sha256

import torch

import catalog_batch as batch
from checkpoint_window import require
import expanded_play as engine
from fork_coupling import masses
from fork_history import History
from plan_features import main_menu
from repeat_visits import Visits
from span_window import _bind


class Lines:
    def __init__(self, games, label, update):
        self.capture = History(games, label, update)
        self.label = label
        self.visits = Visits()
        self.ordinals = [0]*games
        self.index = {}
        self.live = None
        self.extra = {}
        self.reset()

    def reset(self):
        self.ticks = [0]*len(self.capture.data)
        self.hashes = [sha256() for _ in self.ticks]

    def choose(self, i, row, scores, draw):
        """Replay only up to the intervention. Keep unmatched suffix draws private."""
        root, t = self.capture.data[i], self.ticks[i]
        if not root or t < root['tick']:
            return self.live['choices'][i][t]
        if t == root['tick']:
            require(self.hashes[i].hexdigest() == root['prefix']
                    and self.live['choices'][i][t] == root['pair'].live,
                    'Different opening in replay')
            return root['pair'].extra
        if i in self.extra or row[1] == 1:
            return draw
        if row[6] >= root['turn'] + 2 and main_menu(row[4:52]):
            # The resulting value is available only after dispatch.
            return draw
        return root['clocks'].choose(row, masses([scores])[0])

    def dispatch(self, seats, rows, memory, rng, policies, temperature, visits):
        """Hook the single real call to the sampler before each row is labeled."""
        menus = []
        for (i, _), row in zip(seats, rows, strict=True):
            self.hashes[i].update(row.nbytes.to_bytes(4, 'little'))
            self.hashes[i].update(row)

        def sample(logp, keys, streams):
            require(keys == seats and not menus and temperature == 1., 'Expected one frozen self-play policy')
            menus.extend(z[:int(r[1])] for z, r in zip(logp, rows, strict=True))
            draws = batch._sample(logp, keys, streams)
            if self.live is None:
                return draws
            return [self.choose(i, r, s, a) for (i, _), r, s, a in zip(keys, rows, menus, draws, strict=True)]

        replies = _bind(batch.dispatch, _sample=sample)(seats, rows, memory, rng, policies, temperature, visits)
        for j, ((i, side), row, menu) in enumerate(zip(seats, rows, menus, strict=True)):
            move, score, value, after = replies[j]
            t, h, root = self.ticks[i], self.hashes[i], self.capture.data[i]
            if self.live is None:
                pair = torch.stack([after if who == side else memory[i, who] for who in batch.SIDES])
                self.capture.append(i, t, row, move, menu, value, h, pair)
                if root.get('tick') == t:
                    require(side == 'runner', 'Not a Runner choice')
                    self.index[i] = self.ordinals[i]
                self.ordinals[i] += int(side == 'runner')
            elif root and t == root['tick']:
                # Different batch shapes after other games diverge can change
                # recurrent roundoff. Resume the exact *live* post-observation pair.
                require(side == 'runner', 'Changed opening seat')
                memory[i, 'corp'] = root['after'][0].clone()
                replies[j] = move, score, value, root['after'][1].clone()
            elif root and t > root['tick'] and i not in self.extra and row[1] > 1:
                if row[6] >= root['turn'] + 2 and main_menu(row[4:52]):
                    self.extra[i] = (t, value)
            h.update(move.to_bytes(4, 'little'))
            self.ticks[i] += 1
        return replies

    def collect(self, *args, **kwargs):
        with torch.inference_mode():
            return _bind(batch.collect.__wrapped__, dispatch=self.dispatch)(*args, **kwargs)

    def checked(self, ends, choices):
        require(len(ends) == len(self.ticks) and self.ticks == list(map(len, choices))
                and all(e['deal'] == i and e['digest'] == self.hashes[i].hexdigest()
                        for i, e in enumerate(ends)), 'Incomplete independent replay')
        return dict(ends=ends, choices=choices)

    def finish(self, other):
        log, targets = [], {}
        for i, root in enumerate(self.capture.data):
            end = other['ends'][i]
            if not root:
                require(self.live['ends'][i] == end and self.live['choices'][i] == other['choices'][i],
                        'Changed game with no fork')
                continue
            t = root['tick']
            a, b = self.live['choices'][i], other['choices'][i]
            pair = root['pair']
            require(a[:t] == b[:t] and a[t] == pair.live and b[t] == pair.extra and a[t] != b[t],
                    'Wrong paired choices')
            final = 1. if end['winner'] == 'runner' else -1.
            tick, extra = self.extra.get(i, (None, final))
            targets[i, self.index[i]] = pair, root['before'], root['future'], extra
            log.append(dict(deal=i, tick=t, ordinal=self.index[i], turn=root['turn'], prefix=root['prefix'],
                            pair=asdict(pair), before=root['before'], live=root['future'], extra=extra,
                            live_cut=root.get('bootstrap'), extra_cut=tick))
        require(len(log) == len(self.index) > 0, 'Missing comparison')
        return log, targets

    def run(self, bun, latest, check_rules, pairs, net):
        require(self.live is None and not self.capture.closed, 'Already ran')
        play = _bind(engine.play, check_rules=check_rules, batch=self)
        args = bun, latest, pairs, [(net, net)]*len(pairs)
        ends, choices, histories = play(*args, label=self.label, visits=self.visits)
        self.live = self.checked(ends, choices)
        self.capture.finish(dict(trace=choices, digests=[e['digest'] for e in ends],
                                 ends=[dict(e, i=e['deal']) for e in ends]))
        self.reset()
        ends, choices, _ = play(*args, label=self.label+'/extra', visits=Visits())
        other = self.checked(ends, choices)
        log, targets = self.finish(other)
        return dict(pairs=pairs, live=self.live, other=other, log=log), histories, targets
