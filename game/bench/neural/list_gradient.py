"""E1050. Read the first audited E1027 games with their actual Scratch parents.

Run list_gradient.py E1027_ATTEMPT --exe WINDOWS_ACTOR --sha256 PIN --out PATH with
CUDA hidden from the operator game directory. No checkpoint or training
update is written. Inputs to the network are the archived seat views only.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
from time import perf_counter, sleep

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_promotion as actor
import anchor_sensitivity
import cache_results as cache
import circuit_panels
from dual_report import require


ORDINARY = 430


@dataclass
class Game:
    # Ragged legal menus concatenated in observation order, one Runner per game.
    pool: torch.Tensor
    lengths: torch.Tensor
    chosen: torch.Tensor
    logits: torch.Tensor
    readout: torch.Tensor
    context: torch.Tensor
    gae: torch.Tensor
    terminal: torch.Tensor


def parents(course):
    # Take only the four continuation weights. Never load an archived Python module.
    expected = {f'.neural/study/{name}/{file}.pt': (name, lane, record['checkpoint'])
                for name, pair in course.parents.items() for lane, record in pair.items()
                for file in ['parent' if lane == 'lane0' else 'lane1']}
    seen = {}
    with tarfile.open(cache.plan.TARGET/'inputs.tar.gz', 'r|gz') as archive:
        for member in archive:
            if member.name not in expected:
                continue
            name, lane, pin = expected[member.name]
            require((name, lane) not in seen and member.isfile() and 0 < member.size <= 64 << 20,
                    'Unexpected parent member')
            data = archive.extractfile(member).read()
            require(sha256(data).hexdigest() == pin, 'Wrong Scratch parent')
            seen[name, lane] = data
    require(len(seen) == len({info[2] for info in expected.values()}) == 4, 'Incomplete parent weights')
    return seen


def replay(exe, work, moves, evidence, count, *, both=False):
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = '2'
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'work.json'
        path.write_bytes(work)
        with subprocess.Popen([exe, 'shadow-policy', path], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, env=env) as child:
            try:
                stream = anchor_sensitivity.Answers(child.stdout, moves)
                stream.seats = [[[], []] for _ in range(count)]
                stats = actor.curve_replay.check_frames(stream, child.stdin, moves, evidence, 384)
                child.stdin.close()
                require(child.wait(timeout=15) == 0 and not child.stdout.read(1) and stats['games'] == 432
                        and stream.frame is None, 'Incomplete verified game batch')
            finally:
                if child.poll() is None:
                    child.kill()
    for i, pair in enumerate(stream.seats):
        require(sum(map(len, pair)) == len(moves[i]) and all(pair), 'Incomplete seat history')
    return stream.seats if both else [pair[1] for pair in stream.seats]


def registration(cards, board):
    """Pool only the registered Corp print IDs and their public multiplicities."""
    keep = board[..., 1] == 1
    copies = torch.where(keep, board[..., 4], 0).float()
    require((copies.sum(1) > 0).all() and (copies[keep] > 0).all(), 'Empty registration')
    designs = cards[torch.where(keep, board[..., 0], 0)]
    return (designs*copies[..., None]).sum(1) / copies.sum(1, keepdim=True)


@torch.inference_mode()
def capture(model, learning, net, histories, evidence):
    # Group similar lengths to limit padding. Feed all decisions in order,
    # with a private recurrent stream for each seat in each game.
    order = sorted(range(len(histories)), key=lambda i: len(histories[i]))
    result = [None]*len(order)
    saved = {}
    def save(key):
        def hook(module, inputs, output):
            saved[key] = output
        return hook

    hooks = [net.context.register_forward_hook(save('context')), net.readout.register_forward_hook(save('readout'))]
    try:
        cards = net.design.weight + net.text(net.prints)*8.
        for first in range(0, len(order), 24):
            ids = order[first:first+24]
            memory = torch.zeros(len(ids), net.width)
            parts = [[] for _ in ids]
            pool = None
            for start in range(0, len(histories[ids[-1]]), 16):
                active = [j for j, i in enumerate(ids) if len(histories[i]) > start]
                pieces = [histories[ids[j]][start:start+16] for j in active]
                rows = [r for part in pieces for r in part+[part[-1]]*(16-len(part))]
                state, board, actions = model.batch_rows(rows, net.device, net.spec)
                require((state[:, 0] == 1).all(), 'Unexpected seat')
                if not start:
                    pool = registration(cards, board[::16])
                saved.clear()
                logits, values, _, final = net(state, board, actions, memory[active], compute_belief=False)
                memory[active] = final
                valid = actions[..., 1] != 0
                require(torch.equal(logits.isfinite(), valid), 'Unexpected legal mask')
                for k, (j, part) in enumerate(zip(active, pieces, strict=True)):
                    sl = slice(16*k, 16*k+len(part))
                    mask = valid[sl]
                    parts[j].append((logits[sl][mask], saved['readout'][sl][mask], saved['context'][sl].clone(),
                                     values[sl].clone()))
            for j, i in enumerate(ids):
                logits, readout, context, values = (torch.cat(xs) for xs in zip(*parts[j], strict=True))
                hist = histories[i]
                lengths = torch.tensor([int(r[1]) for r in hist])
                choice = torch.tensor([int(r[2]) for r in hist])
                require((lengths > 0).all() and (choice >= 0).all() and (choice < lengths).all()
                        and len(logits) == lengths.sum() and values.shape == lengths.shape,
                        'Bad menu or value alignment')
                win = 1 if evidence[i]['winner'] == 'runner' else -1
                # Labels enter only after all of this seat's forward passes.
                seq = learning.Sequence(hist, win, [(None, v, None) for v in values.tolist()])
                learning.credit(seq, .8, .95)
                result[i] = Game(pool[j], lengths, choice, logits, readout, context,
                                 torch.from_numpy(seq.advantages), win-values)
    finally:
        for handle in hooks:
            handle.remove()
    return result


def publication(attempt, job):
    """The local rename can precede the journal entry. Never accept an uncommitted window."""
    for delay in (0, 2, 4, 8, 16):
        if delay:
            sleep(delay)
        try:
            return actor.published_window.read(attempt, job)
        except ValueError as exc:
            if delay == 16 or str(exc) not in ('Unpublished snapshot', 'Snapshot changed while reading'):
                raise


def sources(attempt, *, count=ORDINARY, slots=range(4)):
    """Read immutable round-zero evidence before either rolling archive changes."""
    require(attempt.parent == cache.plan.TARGET.absolute() and attempt.resolve(strict=True) == attempt,
            'Expected E1027 attempt')
    jobs, course, scripts = cache._inputs(attempt)
    selected = []
    registrations, streams = None, set()
    for device, job in enumerate(jobs):
        if not any(2*device+j in slots for j in (0, 1)):
            continue
        name = job['name']
        files, window, archive = publication(attempt, job)
        cache._review(files, window, job, course, scripts)
        for slot, lane in enumerate(('lane0', 'lane1')):
            if 2*device+slot not in slots:
                continue
            stem = lane+'/0000'
            marker = window['markers'][stem]
            schedule = json.loads(files[lane+'-workload.json'])['rounds'][0]
            work, moves, evidence, counts = actor.inputs(name, stem, marker, files, schedule,
                                                        gates=cache.worker.CROSSOVER)
            if registrations is None:
                registrations = schedule['pairs'][:count]
            require(counts['recovered'] == 0 and schedule['pairs'][:count] == registrations
                    and schedule['seed'] not in streams, 'Changed course or repeated deals')
            streams.add(schedule['seed'])
            selected.append((name, lane, archive, marker, work, moves, evidence))
        del files
    require(len(streams) == len(slots), 'Incomplete capture')
    return course, selected, registrations


def run(attempt, exe, pin, score, *, count=ORDINARY, slots=range(4)):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and 0 < count <= ORDINARY, 'CPU only, ordinary training games only')
    torch.set_num_threads(5)
    actor.pinned(exe, pin)
    field = circuit_panels.study(cache=True)
    key = field.reference()
    root = (field.source/circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    import learning
    sys.path.pop(0)
    require(all(Path(m.__file__).resolve() == root/(m.__name__+'.py') for m in (model, learning)),
            'Expected frozen scorer')
    results = []
    course, selected, registrations = sources(attempt, count=count, slots=slots)
    raw = parents(course)
    # Authenticate both publications before doing any expensive inference.
    # The next rolling snapshot can replace either file while we score.
    for name, lane, archive, marker, work, moves, evidence in selected:
        start = perf_counter()
        data = raw[name, lane]
        state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
        require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass'
                and state['config'] == dict(width=192, depth=3, mechanics=True), 'Wrong policy')
        net, _ = model.load(BytesIO(data), state['schema'], torch.device('cpu'))
        histories = replay(exe, work, moves, evidence, count)
        games = capture(model, learning, net.eval(), histories, evidence)
        record = dict(job=name, lane=lane, archive=archive, marker=marker, parent=sha256(data).hexdigest(),
                  games=count, rows=sum(len(g.chosen) for g in games),
                  decisions=sum(int((g.lengths > 1).sum()) for g in games))
        result = score(games, registrations)
        print(json.dumps(dict(record, seconds=round(perf_counter()-start, 2)), sort_keys=True), flush=True)
        results.append((record, result))
        del games, histories, net, state, _
    require(key == field.reference(), 'Changed scorer')
    actor.pinned(exe, pin)
    return results, registrations


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    import list_fit
    out = args.out.absolute()
    require(out.parent == Path('.neural').resolve(strict=True) and out.suffix == '.npz'
            and not os.path.lexists(out), 'Use a fresh operator capture path')
    results, pairs = run(args.attempt.absolute(), args.exe.resolve(strict=True), args.sha256, list_fit.score)
    records, scores = zip(*results, strict=True)
    with out.open('xb') as dest:
        np.savez_compressed(dest, records=json.dumps(records), pairs=json.dumps(pairs), scores=np.stack(scores),
                            actor=args.sha256, names=list_fit.NAMES, kl=list_fit.TARGET, shuffles=list_fit.SHUFFLES)
    print('sha256', sha256(out.read_bytes()).hexdigest())


if __name__ == '__main__':
    main()
