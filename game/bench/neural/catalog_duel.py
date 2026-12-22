"""E1418. Check both seats of the E1415 checkpoint on 24 development pairs.

Use from operator game/ under E1415 conditions. Cache each completed
panel independently. This is a recovery test, not a selection criterion.
"""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from async_snapshot import _claim
import catalog_plan as trial
from catalog_plan import checkpoint, game, parent, regular, require
import expanded_duel as duel
from span_window import _bind


LABEL = 'catalog-duel-e1418'
CHILD = '3cac27aeddce9388c6016b97285b3dbcb9adf0ec1da72c16b2bd0f0f65315bcc'
OUTPUT = Path('.neural/catalog-duel-e1418')


def run():
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1418)
    bun = shutil.which('bun')
    old = Path('.neural/expanded-e1243/rules').absolute()
    folder = Path('.neural/catalog-plan-e1415').absolute()
    with TemporaryDirectory() as tmp:
        latest = Path(tmp).resolve()/parent.NEW
        require(parent.stage(latest, parent.NEW) == parent.EXPECTED[parent.NEW], 'Changed engine')
        anchors, training, models, _ = parent.field(bun, old, latest)
        anchors['software'] = trial.software(bun)
        checked = trial.verify(folder, CHILD, anchors, training, bun, latest, False)
        require(checked == json.loads(regular(folder/'verified.json').read_bytes()), 'Changed E1415 receipt')
        _, _, frozen, opt = models
        actor, new_opt = deepcopy((frozen, opt))
        require(checkpoint.restore(folder, CHILD, actor, new_opt) == checked['receipt'], 'Changed actor')
        original = game.resolve(bun, latest, duel.requests())
        require(game.hash_json(original) == duel.SCHEDULE and not duel.lists(training) & duel.lists(original)
                and game.hash_json(sorted(duel.lists(original))) == anchors['excluded'], 'Changed holdout')
        pairs = [dict(r, seed=f'{LABEL}/{i}') for i, r in enumerate(original)]
        require(game.resolve(bun, latest, pairs) == pairs, 'Changed registration')

        def identity():
            return dict(software=trial.software(bun), rules=parent.EXPECTED[parent.NEW][1],
                        label=LABEL, parent=parent.PREVIOUS, temperature=duel.TEMP,
                        schedule=game.hash_json(pairs),
                        code=sha256(regular(Path(__file__)).read_bytes().replace(b'\r\n', b'\n')).hexdigest())

        field = identity()
        require(OUTPUT.absolute() == OUTPUT.resolve(), 'Unexpected trial directory')
        OUTPUT.mkdir(exist_ok=True)
        play = _bind(game.play, check_rules=parent.current)

        def panel(arm):
            path = OUTPUT/('mirror.json' if arm == duel.MIRROR else f'{CHILD}-{arm}.json')

            def simulate():
                nets = deepcopy(duel.policies(arm, frozen, actor))
                ends, _, _ = play(bun, latest, pairs, [nets]*len(pairs), label=LABEL, temperature=duel.TEMP)
                require(identity() == field, 'Changed reference')
                return ends

            return duel.collect(path, arm, field, CHILD, simulate)

        arms = (duel.MIRROR, *duel.SIDES)
        with _claim(OUTPUT), ThreadPoolExecutor(max_workers=3) as pool:
            table = dict(zip(arms, pool.map(panel, arms), strict=True))
        parent.current(latest)
        require(field == identity(), 'Changed inputs')
        return dict(control=game.hash_json(table[duel.MIRROR]), field=game.hash_json(field),
                    games=sum(map(len, table.values())), steps=sum(r['steps'] for v in table.values() for r in v),
                    checkpoint=CHILD, outcomes=game.hash_json(table), scores=duel.score(table))


if __name__ == '__main__':
    print(json.dumps(run(), sort_keys=True, allow_nan=False))
