"""E1170. Extend compact Scratch policies to the executable current TS catalogue in memory.

Run from operator game/ with CUDA hidden. The policy and AdamW fork are private
to this process. Never use expanded indexes with the frozen Rust worker.
"""
from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import random
import subprocess
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace

import numpy as np
import torch
from torch import nn

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
from dual_report import require
import model
from native_resume import _names, _optimizer
from span_window import _bind

ORIGINAL = 613
EXTENSION = '2c520cc92d5e40733d8afc8deb92ebb474345f8a3ef0ae45b754f091c506abb6'
PARENT = 'ea9680d68b2f2a4766b7099f0b569a09495c5c77c6ad284d7616bea6d507ba09'
PANEL = Path('.neural/sustain-field-e1148/weights')


def extend_ids(base, cards):
    ids = [c['id'] for c in cards]
    require(ids[:len(base)] == list(base) and len(base) < len(ids) <= 32767
            and all(type(i) is str and i for i in ids) and len(set(ids)) == len(ids)
            and ids[len(base):] == sorted(ids[len(base):])
            and all(c['side'] in ('corp', 'runner') and not c.get('replayOnly') for c in cards),
            'Invalid extension or changed original IDs')
    return ids


def features(base, cards):
    """Reuse the exact tokenizer. Append new words instead of renumbering trained columns."""
    ids = extend_ids(base, cards)
    columns = []

    def ordered(terms):
        columns.extend(sorted(set(terms)-set(columns)))
        return columns

    old = _bind(model.card_features, sorted=ordered)(base)
    frozen = len(columns)
    data = json.dumps(cards, allow_nan=False)
    source = SimpleNamespace(read_text=lambda encoding: data)
    table = _bind(model.card_features, sorted=ordered, CATALOG=source)(ids)
    require(torch.equal(old, table[:len(old), :frozen]) and not table[:len(old), frozen:].any()
            and torch.isfinite(table).all() and not table[0].any() and table[1:].abs().sum(1).min() > 0,
            'Changed original features or missing design')
    return ids, table, columns


def widen(value, shape):
    require(len(shape) == value.ndim == 2 and all(a <= b for a, b in zip(value.shape, shape)),
            'Invalid expansion dimensions')
    out = value.new_zeros(shape)
    out[:value.size(0), :value.size(1)] = value
    return out


def fork(net, saved, cards):
    """Transfer trained vectors and AdamW history. Unseen designs start from shared print features."""
    require(saved['schema'] == net.spec and net.spec['profile'] == 'manual-compact-9-pass'
            and saved['metadata']['teacher_free'] is True and net.catalog_hash == saved['catalog_hash']
            and len(net.spec['cardIds']) == ORIGINAL and net.config == dict(width=192, depth=3, mechanics=True)
            and net.device.type == 'cpu', 'Expected original CPU Scratch learner')
    ids, table, columns = features(net.spec['cardIds'], cards)
    lr = saved['optimizer']['param_groups'][0]['lr']
    opt = torch.optim.AdamW(net.parameters(), lr=lr, fused=False)
    names = _names(net, opt)
    state = dict(saved, optimizer=deepcopy(saved['optimizer']))
    _optimizer(state, net, opt, names, True)
    require(len(names) == 1, 'Unexpected training groups')
    # Retain parameter ordering, including heads whose AdamW state is absent.
    candidate = deepcopy(net).train()
    candidate.prints = table
    candidate.catalog_hash = sha256(table.numpy().tobytes()).hexdigest()
    fingerprint = sha256(json.dumps([ids, columns, candidate.catalog_hash], separators=(',', ':')).encode()).hexdigest()
    candidate.spec = dict(net.spec, cardIds=ids, extended_catalog=fingerprint)
    shapes = {'design.weight': (len(ids)+1, net.width), 'text.weight': (net.width, len(columns))}
    for key, layer in [('design.weight', candidate.design), ('text.weight', candidate.text)]:
        shape = shapes[key]
        layer.weight = nn.Parameter(widen(layer.weight.detach(), shape))
        if key == 'design.weight':
            layer.num_embeddings = shape[0]
        else:
            layer.in_features = shape[1]
        i = state['optimizer']['param_groups'][0]['params'][names[0].index(key)]
        slot = state['optimizer']['state'][i]
        for attr in ('exp_avg', 'exp_avg_sq'):
            slot[attr] = widen(slot[attr], shape)
    state['model'] = candidate.state_dict()
    current = torch.optim.AdamW(candidate.parameters(), lr=lr, fused=False)
    _optimizer(state, candidate, current, names, True)
    return candidate, current


def decode(payload, size):
    require(set(payload) == {'side', 'row'}, 'Unexpected packet fields')
    side = payload['side']
    row = np.asarray(payload['row'])
    require(side in ('corp', 'runner') and row.dtype.kind in 'iu' and row.ndim == 1 and len(row) >= 52
            and row.min() >= -32768 and row.max() <= 32767, 'Invalid compact packet')
    b, a, selected, outcome, who = map(int, row[:5])
    require(b > 0 and a > 0 and who == int(side == 'runner') and selected == -1 and outcome == 0
            and len(row) == 52+33*b+36*a and (row[-b:] == -1).all(), 'Unexpected label or seat')
    board = row[52:52+32*b].reshape(b, 32)
    actions = row[52+32*b:-b].reshape(a, 36)
    for rows, link in ((board, 20), (actions, 2)):
        require(((rows[:, 0] >= 0) & (rows[:, 0] <= size)).all() and (rows[:, 1] > 0).all()
                and ((rows[:, link:link+2] >= 0) & (rows[:, link:link+2] <= b)).all(),
                'Unknown print, padding or dangling pointer')
    registration = tuple(tuple(map(int, r[[0, 1, 4]])) for r in board if r[1] in (1, 2))
    require({r[1] for r in registration} == {1, 2} and all(i and count > 0 for i, _, count in registration),
            'Missing open lists')
    return row.astype(np.int16), registration


@torch.inference_mode()
def play(cmd, pair, net, label, original=None, *, history=None):
    """One explicit memory per seat. A second actor checks all original-only rows on a legacy pairing."""
    net.eval()
    if original is not None:
        original.eval()
    seats = ('corp', 'runner')
    hidden = {s: torch.zeros(1, net.width) for s in seats}
    baseline = {s: h.clone() for s, h in hidden.items()}
    draws = {s: random.Random(json.dumps([1170, pair['seed'], s])) for s in seats}
    turns = dict.fromkeys(seats, 0)
    lists = None
    tape = sha256()
    drift = 0.
    with TemporaryDirectory() as tmp:
        plan = Path(tmp)/'match.json'
        plan.write_text(json.dumps(pair), encoding='utf8')
        with subprocess.Popen([*cmd, '--play', plan], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
            try:
                for line in proc.stdout:
                    msg = json.loads(line)
                    if 'winner' in msg:
                        require(msg['winner'] in seats and min(turns.values()) and msg['steps'] <= 24000
                                and msg['steps'] == sum(turns.values()) + msg['passes'], 'Incomplete game')
                        proc.stdin.close()
                        require(proc.wait(timeout=20) == 0 and not proc.stdout.read(), 'Failed engine exit')
                        counts = {s: sum(c for i, zone, c in lists if i > ORIGINAL and zone == j)
                                  for j, s in enumerate(seats, 1)}
                        return dict(msg, label=label, rows=turns, extra_copies=counts, digest=tape.hexdigest(),
                                    max_error=drift if original is not None else None)
                    row, registered = decode(msg, len(net.spec['cardIds']))
                    if lists is None:
                        lists = registered
                    s = msg['side']
                    require(registered == lists and sum(turns.values()) < 24000, 'Changing lists or step cap')
                    x = model.batch_rows([row], net.device, net.spec)
                    previous = hidden[s]
                    scores, value, _, hidden[s] = net(*x, hidden[s], compute_belief=False)
                    require(torch.isfinite(scores).all() and torch.isfinite(value).all()
                            and scores.shape == (1, int(row[1])), 'Invalid legal scores')
                    if original is not None:
                        ref, val, _, baseline[s] = original(*x, baseline[s], compute_belief=False)
                        for left, right in ((ref, scores), (val, value), (baseline[s], hidden[s])):
                            drift = max(drift, (left-right).abs().max().item())
                        require(drift < 1e-4, 'Changed original policy')
                    turns[s] += 1
                    if history is not None:
                        logp = scores[0].float().log_softmax(0)
                        prob = logp.exp().numpy()
                    else:
                        prob = torch.softmax(scores[0]/.6, 0).numpy()
                    pick = min(len(prob)-1, int((prob.cumsum() <= draws[s].getrandbits(24)*2.**-24).sum()))
                    tape.update(row.tobytes())
                    tape.update(pick.to_bytes(4, 'little'))
                    if history is not None:
                        row[2] = pick
                        history[s].append((row, float(logp[pick]), float(value.item()), previous[0].numpy().copy()))
                    proc.stdin.write(f'{pick}\n'.encode())
                    proc.stdin.flush()
                raise ValueError('No terminal game receipt')
            finally:
                if proc.poll() is None:
                    proc.kill()


def load(cmd):
    doc = json.loads(subprocess.check_output([*cmd, '--catalog'], timeout=90))
    data = regular((PANEL/(PARENT+'.pt')).resolve(strict=True)).read_bytes()
    require(sha256(data).hexdigest() == PARENT, 'Different original model')
    parent, saved = model.load(BytesIO(data), torch.load(BytesIO(data), map_location='cpu',
                                                       weights_only=True)['schema'], torch.device('cpu'))
    net, opt = fork(parent, saved, doc['cards'])
    require(net.spec['extended_catalog'] == EXTENSION and len(doc['historical']) == 1405
            and len(doc['reboot']) == 635, 'Unexpected extended features or format split')
    return doc, parent, net, opt


@torch.no_grad()
def coverage(parent, net):
    """Count collisions before any learning, excluding the original rows with learned ID offsets."""
    start = len(parent.spec['cardIds'])+1
    table = net.prints[start:]
    trained = table[:, :parent.text.in_features]
    vectors = net.design.weight[start:] + net.text(table)*8.
    require(torch.isfinite(vectors).all(), 'Non-finite transfer')
    _, counts = torch.unique(vectors, dim=0, return_counts=True)
    return dict(added=len(table), with_trained_features=int(trained.ne(0).any(1).sum()),
                using_new_columns=int(table[:, parent.text.in_features:].ne(0).any(1).sum()),
                distinct_features=len(torch.unique(table, dim=0)), distinct_vectors=len(counts),
                in_collision=int(counts[counts > 1].sum()), largest_group=int(counts.max()))


def update_check(cmd, doc, parent, net, opt):
    """Rehearse ordinary training on the in-memory fork. No publication or claim of audit parity."""
    trainees, results = [], []
    for label, plan in doc['pairs'].items():
        history = {s: [] for s in ('corp', 'runner')}
        game = play(cmd, plan, net, label, parent if label == 'standard' else None, history=history)
        for s, rows in history.items():
            require(len(rows) == game['rows'][s] and rows, 'Incomplete seat history')
            rows[-1][0][3] = 1 if game['winner'] == s else -1
            trainees.append(rows)
        results.append(game)
    require(len(results) == 3 and len(trainees) == 6, 'Expected all three format samples')
    return train_sample(doc, parent, net, opt, results, trainees, formats=('historical', 'reboot'))


def train_sample(doc, parent, net, opt, results, trainees, *, formats, seed=1171, entropy=0., visits=None):
    """Check behavior replay, two PPO epochs and gradient reach on an in-memory fork."""
    import native
    from learning import epoch
    require(formats in (('historical',), ('historical', 'reboot')), 'Unexpected sample scope')
    seqs, _, trace, behavior, count, _ = native._prepare_credit(results, trainees, len(results), False, None)
    steps = sum(len(s.rows) for s in seqs)
    seen = set()
    for seq in seqs:
        for row in seq.rows:
            n = 52+32*int(row[0])
            seen.update(map(int, row[52:n:32]))
            seen.update(map(int, row[n:-int(row[0]):36]))
    seen = {i for i in seen if i > ORIGINAL}
    index = {card['id']: i for i, card in enumerate(doc['cards'], 1)}
    groups = {name: {index[k] for k in doc[name]} for name in formats}
    require(all(seen & ids for ids in groups.values()), 'Missing new prints in training')
    start = int(opt.state[net.design.weight]['step'])
    # Check credit and stored recurrent inputs before fitting anything.
    args = SimpleNamespace(length=16, batch=128, entropy=entropy, kl_penalty=0., belief_mode='none')
    if visits is not None:
        args.policy_logits = visits.prepare(seqs)
    rng = random.Random(seed)
    # Before the first expanded update these rows are all zero. On later
    # rounds AdamW can also move prior rows through momentum and decay.
    prior = set(net.design.weight.detach().ne(0).any(1).nonzero().flatten().tolist())
    rows = []
    for do_update in (False, True, True):
        metrics = epoch(net, opt if do_update else None, seqs, args, rng, rl=True)
        require(metrics['choices'] == count and metrics['steps'] == steps and
                all(np.isfinite(v) for v in metrics.values()), 'Incomplete or nonfinite epoch')
        if not do_update:
            require(abs(metrics['behavior_kl']) <= 1e-6 and metrics['clip_fraction'] == 0.,
                    'Changed pre-update action probabilities')
        rows.append(metrics)
    end = int(opt.state[net.design.weight]['step'])
    updated = set(net.design.weight.detach().ne(0).any(1).nonzero().flatten().tolist())
    updated = {i for i in updated if i > ORIGINAL}
    words = int(net.text.weight.detach()[:, parent.text.in_features:].ne(0).any(0).sum())
    # A fixed breaker can use only previously known text columns. The
    # full three-format regression must additionally teach new columns.
    require(start < end and updated <= (seen | prior) and (words or formats == ('historical',))
            and all(updated & ids for ids in groups.values())
            and all(torch.isfinite(p).all() for p in net.parameters()), 'Invalid or missing learning')
    return dict(games=results, trace=trace.hexdigest(), behavior=behavior.hexdigest(), epochs=rows,
                adam=[start, end], columns=words, designs={k: dict(observed=len(v & seen), updated=len(v & updated & seen))
                                                         for k, v in groups.items()})


def run(candidate, bun, *, games=True, pair=None, train=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    cmd = [bun.resolve(strict=True), '--no-env-file', '--no-install', HERE/'offline/expanded_catalog.ts',
           candidate.resolve(strict=True)]
    doc, parent, net, opt = load(cmd)
    result = dict(designs=len(net.spec['cardIds']), historical=len(doc['historical']), reboot=len(doc['reboot']),
                  inputs=net.text.in_features, extension=net.spec['extended_catalog'],
                  steps=int(opt.state[net.design.weight]['step']), parent=PARENT)
    result['coverage'] = coverage(parent, net)
    if train:
        require(pair is None and games, 'Training check takes only the three pinned presets')
        result['rehearsal'] = update_check(cmd, doc, parent, net, opt)
    elif pair is not None:
        require(games, 'Choose catalogue or custom game')
        plan = json.loads(regular(pair.resolve(strict=True)).read_text(encoding='utf8'))
        result['games'] = [play(cmd, plan, net, 'custom')]
    elif games:
        require(set(doc['pairs']) == {'standard', 'historical', 'reboot'}, 'Missing game group')
        result['games'] = [play(cmd, pair, net, name, parent if name == 'standard' else None)
                           for name, pair in doc['pairs'].items()]
    return result


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--bun', type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--catalog-only', action='store_true')
    mode.add_argument('--update-check', action='store_true', help='Rehearse temperature-one PPO in RAM only')
    mode.add_argument('--pair', type=Path, help='JSON with corp, runner and seed. Each list is a library key or deck.')
    args = parser.parse_args()
    print(json.dumps(run(args.candidate, args.bun, games=not args.catalog_only, pair=args.pair, train=args.update_check),
                     allow_nan=False))
