"""E621. Do hidden assignments change a frozen critic's choice on the same roots?

From game/ run python -IB bench/neural/world_leverage.py a DIR, then b in
the same directory. CPU only. The two initial policies are the E475 Scratch
parents. Real trajectories always follow the audited lane 1 self-play actions.
Only the counterfactual probe draws a fresh pair of alternatives at temperature .6.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import random
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import arena
import compact_search
import controls
from dual_report import digest, require
import opening_tapes
import paired_capacity


SCRIPT = HERE/'offline/world_leverage.ts'
BELIEF = Path('.neural/belief-e614/verified')


def pins(arm):
    scores = (BELIEF/'scores.json').read_bytes()
    model = digest((BELIEF/f'{arm}.json').read_bytes())
    require(digest(scores) == compact_search.SCORES and model == json.loads(scores)['models'][arm]
            and controls.reference_hash() == compact_search.REFERENCE, 'Unexpected hidden-card or game model')
    return dict(arm=arm, generator=model, referee=compact_search.REFERENCE,
                policy=paired_capacity.PARENTS['span-'+arm]['checkpoint'],
                python=digest(Path(__file__).read_bytes().replace(b'\r\n', b'\n')),
                script=digest(SCRIPT.read_bytes().replace(b'\r\n', b'\n')),
                bun=subprocess.check_output(['bun', '--version'], text=True).strip(), torch=torch.__version__)


def roots(arm, net, games):
    """Advance the whole private history, including mandatory decisions."""
    memory, hidden = {}, {}
    menus = {i: [] for i in games}
    streams = {(i, s): random.Random(f'e621/{arm}/{i}/{s}') for i in games for s in ('corp', 'runner')}

    def observe(frame):
        batch = [r for r in frame if r['i'] in menus]
        if not batch:
            return
        choices = arena._decide(batch, {'net': net}, memory, None, streams, False, Counter(),
                                False, .6, refinement=True)
        for r, choice in zip(batch, choices, strict=True):
            i, side = r['i'], r['side']
            if isinstance(choice, list):
                hidden[i, len(menus[i]), side] = memory[i, side].clone()
            menus[i].append([side, choice])

    tape = paired_capacity.run(arm, 1, observe)
    return tape, menus, hidden


def values(net, hidden, rows):
    """Use the actual arena branch evaluator, retaining both estimates before resolution."""
    requests, batch, memory = [], [], {}
    for row in rows:
        if 'pairs' not in row:
            continue
        pairs = [pair for pair in row['pairs'] if pair is not None]
        if not pairs:
            continue
        i, side = len(batch), row['side']
        memory[i, side] = hidden[row['deal'], row['index'], side]
        batch.append(dict(i=i, side=side))
        requests.append((i, dict(moves=[0, 1], pairs=pairs)))
    if batch:
        # _resolve normally reduces the two chosen worlds to one answer.
        # Keep each of the eight pairs in its original proposal slot instead.
        answers = [None]*len(requests)
        with patch.object(arena, '_resolve', lambda request, _: request['outcomes']):
            arena._refine(batch, requests, net, answers, memory)
        scored = iter(answers)
        for row in rows:
            if any(row.get('pairs', ())):
                estimates = iter(next(scored))
                row['pairs'] = [None if p is None else next(estimates) for p in row['pairs']]


def collect(arm, folder):
    """Probe a prespecified hash sample of ordinary held-out self-play games."""
    pins_before = pins(arm)
    net = paired_capacity.policy(arm)
    folder.mkdir(parents=True, exist_ok=True)
    output = folder/f'{arm}.json'
    require(not output.exists(), 'Already collected')
    with TemporaryDirectory(dir=folder) as tmp:
        path, ordinary = opening_tapes.stage(arm, 1, tmp)
        games = sorted(sorted(ordinary, key=lambda i: digest(f'e621/{arm}/{i}'.encode()))[:144])
        tape, menus, hidden = roots(arm, net, games)
        print(arm, 'verified tape', tape, 'decisions', sum(map(len, menus.values())), flush=True)
        menu = Path(tmp)/'choices.json'
        menu.write_text(json.dumps(menus))
        expected = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
        cmd = ['bun', SCRIPT, path.with_suffix(''), menu, BELIEF/f'{arm}.json']
        rows, seen = [], []
        with subprocess.Popen(cmd, stdout=subprocess.PIPE) as proc:
            group = []
            try:
                for line in proc.stdout:
                    row = json.loads(line)
                    if 'receipt' not in row:
                        group.append(row)
                        continue
                    i = games[len(seen)]
                    require(row['receipt'] == expected[i] and all(r['deal'] == i for r in group)
                            and all([r['window'] for r in group if r['side'] == s]
                                    == list(range(1, row['windows'][s]+1)) for s in ('corp', 'runner')),
                            'Incomplete replay or missing roots')
                    values(net, hidden, group)
                    rows.extend(group)
                    group = []
                    seen.append(i)
                    if len(seen) % 24 == 0:
                        print(arm, len(seen), 'games', len(rows), 'roots', flush=True)
            except BaseException:
                proc.kill()
                raise
        require(proc.returncode == 0 and seen == games and not group and pins_before == pins(arm),
                'Incomplete capture or changed model')
    data = json.dumps(dict(**pins_before, tape=tape, games=games, rows=rows), allow_nan=False).encode()
    with output.open('xb') as f:
        f.write(data)
    print(arm, digest(data), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=('a', 'b'))
    parser.add_argument('folder', type=Path)
    args = parser.parse_args()
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    with torch.inference_mode():
        collect(args.arm, args.folder)
