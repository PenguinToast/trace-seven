"""E1310. Ensure physical holdouts, optimizer ancestry and action counts stay meaningful."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_ordinary as study


class Ordinary(unittest.TestCase):
    def test_physical_exclusions_ignore_names_editions_and_key_order(self):
        def deck(i):
            return dict(name='deck', format='other', identity=str(i), cards={'x': 1, 'y': 2})
        held = [dict(corp=deck(i), runner=deck(i+24)) for i in range(24)]
        alias = dict(name='different', format='unlimited', identity='0', cards={'y': 2, 'x': 1})
        pairs = [dict(corp=alias, runner=deck(99))]
        with patch.object(study, 'RESERVED', study.game.hash_json(sorted(study.duel.lists(held)))):
            with self.assertRaisesRegex(ValueError, 'evaluation alias'):
                study.coverage(pairs, held, [])
            alias['cards']['x'] = 2
            with self.assertRaisesRegex(ValueError, 'E1243 registration'):
                study.coverage(pairs, held, [[dict(corp=alias, runner=deck(90))]])
            with self.assertRaisesRegex(ValueError, 'physical training schedule'):
                study.coverage(pairs, held, [])

    def test_momentum_and_previous_digest_must_cross_the_midpoint(self):
        folder = Path(self.enterContext(TemporaryDirectory())).resolve()
        pins = (study.FIRST, study.LAST)
        steps = (1_006_560, 1_006_946, 1_007_352)
        net = SimpleNamespace(_expanded_next=(2, steps[-1], study.LAST))
        opt = SimpleNamespace(param_groups=[dict(lr=.000003)])
        receipts = []
        for i, pin in enumerate(pins):
            receipt = dict(teacher_free=True, parent=study.GROW, previous=study.FIRST if i else None,
                           adam=list(steps[i:i+2]))
            receipts.append(receipt)
            path = folder/f'round-{i}'
            path.mkdir()
            study.game.store(path/'verified.json', dict(sha256=pin, receipt=receipt))

        def restore(origin, pin, actor, optimizer, rounds, i, previous):
            self.assertIs(actor, net)
            self.assertIs(optimizer, opt)
            self.assertEqual((origin, pin, previous), (folder, pins[i], study.FIRST if i else None))
            return receipts[i]

        with patch.object(study.course, 'resume', restore):
            self.assertEqual(study.ancestor(folder, [], net, opt), steps[-1])
            net._expanded_next = (2, steps[-1], study.FIRST)
            with self.assertRaisesRegex(ValueError, 'optimizer'):
                study.ancestor(folder, [], net, opt)
            receipts[1]['adam'][0] = steps[0]
            with self.assertRaisesRegex(ValueError, 'ancestry'):
                study.ancestor(folder, [], net, opt)

    def test_menu_presence_is_distinct_from_selecting_a_print_or_registering_it(self):
        row = np.zeros(52+33*5+36*3, dtype=np.int16)
        row[:3] = 5, 3, 2
        row[52:52+32*5].reshape(5, 32)[:, :2] = [[614, 1], [615, 2], [1, 3], [616, 4], [0, 5]]
        row[52+32*5:-5:36] = 0, 614, 617
        histories = {(0, 'corp'): [(row,), (row,)]}
        result = study.exposure(histories, {1, 614, 615, 616})
        self.assertEqual(result['corp']['board'], dict(prints=2, expanded=1, registered=2))
        self.assertEqual(result['corp']['menu'], dict(prints=2, expanded=2, registered=1))
        self.assertEqual(result['corp']['selected'], dict(prints=1, expanded=1, registered=0))
        self.assertEqual(result['runner']['menu']['prints'], 0)
        row[2] = -1
        with self.assertRaisesRegex(ValueError, 'Bad action tape'):
            study.exposure(histories, set())

    def test_reject_changed_training_tape_or_changed_replay(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        anchors = dict(start=9)
        games = dict(pairs=[dict(seed='fixture/0')], choices=[[0]], ends=[dict(winner='corp')])
        receipt = dict(anchors, adam=[9, 10], tape=study.game.hash_json(games), audit=study.game.hash_json(games['ends']))
        study.game.store(root/'anchors.json', anchors)
        study.game.store(root/'games.json', games)
        with patch.object(study.game, 'command', return_value=[]), \
                patch.object(study.checkpoint, 'load', return_value=(None,)*4), \
                patch.object(study.checkpoint, 'restore', return_value=receipt), \
                patch.object(study.subprocess, 'check_output', return_value=b'{"checked":[]}') as audit:
            args = root, 'a'*64, anchors, games['pairs'], None, None
            with self.assertRaisesRegex(ValueError, 'full Match'):
                study.verify(*args, replay=True)
            games['choices'][0][0] = 1
            (root/'games.json').write_text(json.dumps(games))
            with self.assertRaisesRegex(ValueError, 'evidence'):
                study.verify(*args, replay=True)
            audit.assert_called_once()


if __name__ == '__main__':
    unittest.main()
