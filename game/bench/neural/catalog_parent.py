"""E1415. Restore the expanded E1310 learner on E1318 rules for fresh deals.

Run catalog_parent.py --check from operator game/ with CUDA hidden and
Bun 1.4.4 on PATH. No game is played and no checkpoint is published.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import catalog_ordinary as prior
from catalog_revision import NEW, EXPECTED, stage
from checkpoint_window import regular, require
import expanded_checkpoint as checkpoint
import expanded_play as game
from span_window import _bind

LABEL = 'catalog-plan-e1415'
SEED = 1415001
PREVIOUS = '02c8ea258d7bc476a030e51ad0e4b58e9a7bfb12b4a018a562599a7be7a4336d'
ANCHORS = '2c362304a8d620796ce883310294ae67773411943569f836b1db7b86e822020e'
KEYS = '4dc9edf592e8e1e25210e447a60f55ae5480b85ff00fe97b65cd77ac49619fde'
SCHEDULE = '0ac5f6e67b9570b22209eaf80a531550ea7bd0d79827272142e7fd7cbd346912'
current = _bind(prior.current, NEW=NEW, EXPECTED=EXPECTED)


def software(bun):
    files = ('catalog_parent.py', 'catalog_revision.py', 'trigger_ready.py', 'span_window.py')
    hashes = {f: sha256(regular(HERE/f).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for f in files}
    return dict(prior.software(bun), preparation=hashes)


def restore(net, opt, anchors, pairs):
    """The old transcript authenticates its child only. Never reuse its decisions."""
    root = Path('.neural/catalog-ordinary-e1310').absolute()
    raw = regular(root/'anchors.json').read_bytes()
    require(sha256(raw).hexdigest() == ANCHORS, 'Changed E1310 anchors')
    saved = json.loads(raw)
    # Keep the recorded software and historical rules with their original
    # evidence. Compare all other training settings to the resolved field.
    require(saved == dict(anchors, software=saved['software'], revision=prior.NEW,
                          rules=prior.EXPECTED[prior.NEW][1])
            and net._expanded_next == (saved['round'], saved['start'], saved['previous']),
            'Changed E1310 ancestry')
    proof = json.loads(regular(root/'games.json').read_bytes())
    receipt = checkpoint.restore(root, PREVIOUS, net, opt)
    require(json.loads(regular(root/'verified.json').read_bytes()) == dict(sha256=PREVIOUS, receipt=receipt)
            and all(receipt[k] == v for k, v in saved.items())
            and proof['pairs'] == pairs and len(proof['choices']) == len(proof['ends']) == len(pairs)
            and game.hash_json(proof) == receipt['tape'] and game.hash_json(proof['ends']) == receipt['audit']
            and receipt['adam'] == [saved['start'], 1_007_724]
            and net._expanded_next == (3, 1_007_724, PREVIOUS), 'Changed E1310 receipt')
    return receipt['adam'][1]


def rotate(rows):
    """Keep every physical matchup once. Change both its slot and its deal."""
    return [dict(row, seed=f'{LABEL}/{i}') for i, row in enumerate(rows[1:]+rows[:1])]


def field(bun, old, latest):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    # Recheck both E1243 generations and all 48 reserved physical lists.
    # Resolve E1310's unchanged 45 presets under the new engine before rotation.
    original = _bind(prior.field, current=current, NEW=NEW, EXPECTED=prior.EXPECTED | EXPECTED)
    anchors, pairs, models, registered = original(bun, old, latest)
    before = restore(*models[-2:], anchors, pairs)
    keys = rotate(prior.requests(latest))
    fresh = game.resolve(bun, latest, keys)
    require(game.hash_json(keys) == KEYS and fresh == rotate(pairs) and game.hash_json(fresh) == SCHEDULE,
            'Changed planning registration or deal')
    current(latest)
    return (dict(anchors, study='E1415', label=LABEL, seed=SEED, round=3, previous=PREVIOUS,
                 start=before, schedule=SCHEDULE, keys=KEYS, software=software(bun)),
            fresh, models, registered)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--check', action='store_true', required=True)
    cli.parse_args()
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    with TemporaryDirectory() as tmp:
        latest = Path(tmp).resolve()/NEW
        require(stage(latest, NEW) == EXPECTED[NEW], 'Changed E1318 source archive')
        anchors, pairs, _, registered = field(shutil.which('bun'), Path('.neural/expanded-e1243/rules').absolute(),
                                              latest)
        print('Checked', game.hash_json(anchors), len(pairs), len(registered), json.dumps(anchors, sort_keys=True))
