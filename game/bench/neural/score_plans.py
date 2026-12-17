"""Intervene once at a Corp scoring opportunity, using only the player's v2 rows."""
from collections import Counter, defaultdict

import numpy as np

from plans import unpack
from wire import words

ARMS = ('baseline', 'advance', 'finish')
ADVANCE, SCORE = 5, 6


def agendas(ids, catalog):
    return {i: name for i, name in enumerate(ids, 1) if catalog[name]['type'] == 'agenda'}


def menu(state, board, actions, prints):
    """Require exactly one installed agenda. No special text or out-of-turn payments."""
    if state[0] or state[1] or state[24]:
        return
    slots = [i for i in np.flatnonzero(board[:, 1] == 16) if board[i, 0] in prints]
    if len(slots) != 1:
        return
    i, = slots
    face = board[i]
    if not face[22]:
        return
    # This agenda cannot be scored on the turn it was installed.
    if prints[face[0]] == 'vulnerability_audit' and face[19] & 1:
        return
    remaining = int(face[22]-face[7])
    options = {}
    for j in np.flatnonzero((actions[:, 2] == i+1) & np.isin(actions[:, 1], (ADVANCE, SCORE))):
        k = int(actions[j, 1])
        if k in options:
            return
        if k == ADVANCE and (actions[j, 5] not in (0, 1) or actions[j, 6] not in (0, 1)):
            continue
        options[k] = int(j)
    key = [int(state[2]), int(state[23]), int(face[2]), int(face[3]), prints[face[0]], int(face[22])]
    return key, remaining, options


def propose(row, sampled, prints):
    state, board, actions = unpack(row)
    if (state[3] != 2 or state[6] not in (2, 3) or state[5] < state[6]
            or not np.any(actions[:, 1] == ADVANCE) or np.any(actions[:, 1] == SCORE)):
        return
    candidate = menu(state, board, actions, prints)
    if candidate:
        key, remaining, options = candidate
        advance = options.get(ADVANCE)
        if remaining == state[6] and advance is not None and sampled != advance:
            return dict(target=key, left=remaining-1, sampled=int(sampled), kind=int(actions[sampled, 1]),
                        credits=int(state[5]), clicks=int(state[6]), advance=advance, extra=0, status=None)


def follow(row, sampled, prints, event):
    """Recheck each step. Leave payments, card effects and opponent reactions to the policies."""
    state, board, actions = unpack(row)
    if state[2] != event['target'][0] or state[1] or state[24]:
        event['status'] = 'turn-ended'
        return sampled
    if state[3] != 2 and not np.any(actions[:, 1] == SCORE):
        return sampled
    candidate = menu(state, board, actions, prints)
    if not candidate or candidate[0] != event['target'] or candidate[1] != event['left']:
        event['status'] = 'changed'
        return sampled
    _, left, options = candidate
    if left == 0 and SCORE in options:
        event['status'] = 'score-selected'
        move = options[SCORE]
    elif (left > 0 and state[3] == 2 and left <= min(state[5], state[6]) and ADVANCE in options):
        event['left'] -= 1
        move = options[ADVANCE]
    else:
        event['status'] = 'unavailable'
        return sampled
    event['extra'] += int(move != sampled)
    return move


class Triples:
    def __init__(self, driver, jobs, seed, prints):
        if len(jobs) % 3 or any(jobs[i] != jobs[i-i%3] for i in range(len(jobs))):
            raise ValueError('Expected three identical Corp jobs per deal')
        self.driver, self.remaining = driver, driver.remaining
        self.jobs, self.prints = jobs, prints
        self.events, self.pending = {}, {}
        self.scored = defaultdict(set)

    def receive(self, w):
        value = self.driver.receive(w)
        if value['batch']:
            self.pending[w] = value['batch']
        return value

    def send(self, w, answers):
        batch = self.pending.pop(w)
        positions = {item['i']: j for j, item in enumerate(batch)}
        reply = list(answers)
        for root in sorted({i-i%3 for i in positions}):
            event = self.events.get(root)
            # Even a Past reaction must match until its two histories diverge.
            together = range(root, root+3) if not event else (
                range(root+1, root+3) if not event['extra'] else ())
            active = [i for i in together if i in positions]
            if active:
                first = positions[active[0]]
                if len(active) != len(together) or any(
                    batch[positions[i]]['side'] != batch[first]['side']
                    or batch[positions[i]]['row'] != batch[first]['row']
                    or answers[positions[i]] != answers[first] for i in active
                ):
                    raise ValueError('Divergent histories before a scoring override')
            if not event:
                j = positions[root]
                if batch[j]['side'] != 'corp':
                    continue
                row = words(batch[j]['row'])
                if row[7] != 2 or row[10] not in (2, 3):
                    continue
                event = propose(row, answers[j], self.prints)
                if not event:
                    continue
                self.events[root] = event
                reply[positions[root+1]] = reply[positions[root+2]] = event['advance']
            elif event['status'] is None and root+2 in positions:
                j = positions[root+2]
                if batch[j]['side'] == 'corp':
                    reply[j] = follow(words(batch[j]['row']), answers[j], self.prints, event)
            for i in range(root, root+3):
                if i in positions and batch[positions[i]]['side'] == 'corp':
                    j = positions[i]
                    row = words(batch[j]['row'])
                    if row[6] == event['target'][0]:
                        if row[52+32*int(row[0])+36*int(reply[j])+1] == SCORE:
                            self.scored[i].add(int(row[6]))
        self.driver.send(w, reply)

    def results(self, games):
        if len(games) != len(self.jobs):
            raise ValueError('Incomplete scoring comparison')
        for root in range(0, len(games), 3):
            group = games[root:root+3]
            if any(g['lists'] != group[0]['lists'] for g in group):
                raise ValueError('Changed scoring assignment')
            event = self.events.get(root)
            if event and event['status'] is None:
                event['status'] = 'game-ended' if group[-1].get('winner') else 'step-cap'
            outcomes = {}
            for offset, (arm, g) in enumerate(zip(ARMS, group, strict=True)):
                outcomes[arm] = dict(winner=g.get('winner'), reason=g.get('reason'), steps=g['steps'],
                                     score_selected=bool(self.scored[root+offset]))
            if ((not event and outcomes['baseline'] != outcomes['advance'])
                    or ((not event or not event['extra']) and outcomes['advance'] != outcomes['finish'])):
                raise ValueError('Unchanged scoring continuation diverged')
            yield dict(index=self.jobs[root]['index'], lists=group[0]['lists'], event=event, **outcomes)


def summarize(rows):
    from plans_field import paired

    def outcomes(group):
        return dict(games=len(group), wins={a: sum(r[a]['winner'] == 'corp' for r in group) for a in ARMS},
                    score_selected={a: sum(r[a]['score_selected'] for r in group) for a in ARMS},
                    caps={a: sum('step_cap' in r[a] for r in group) for a in ARMS},
                    **{f'{a}_vs_{b}': paired(group, a, b, 'corp')
                       for a, b in [('advance', 'baseline'), ('finish', 'baseline'), ('finish', 'advance')]})

    events = [r['event'] for r in rows if r['event']]
    different = [r['index'] for r in rows if len({'step_cap' in r[a] for a in ARMS}) > 1]
    totals = outcomes(rows)
    return dict(all=totals, eligible=outcomes([r for r in rows if r['event']]),
                rates=dict(eligible=len(events)/len(rows), further=sum(bool(e['extra']) for e in events)/len(rows)),
                follow=dict(Counter(e['status'] for e in events)), sampled=dict(Counter(e['kind'] for e in events)),
                differential_caps=different, blocked_by_caps=bool(different) or max(totals['caps'].values()) > .005*len(rows))
