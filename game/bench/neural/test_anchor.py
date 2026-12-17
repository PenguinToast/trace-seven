"""A restarted comparison must inherit two matched, independently verified lanes."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, save, schema
from scale import anchor


BLOCK = 8
AT = 2 * BLOCK
LANES = ('scratch', 'imitation')


class AnchorTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        cls.spec = schema(2)
        cls.model = Policy(cls.spec, width=32, depth=1, mechanics=True)
        cls.optimizer = torch.optim.AdamW(cls.model.parameters())

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.parent = Path(temp.name)
        self.fixed = dict(imitation='a'*64, rival='b'*64, config=self.model.config,
                          source='c'*64, training='matched', games=4)
        (self.parent / 'experiment.json').write_text(json.dumps(dict(fixed=self.fixed)), encoding='utf8')
        self.hashes = {}
        for lane in LANES:
            for end in (AT - BLOCK, AT):
                self.hashes[lane, end] = self.checkpoint(lane, end)

    def checkpoint(self, lane, end, **changes):
        path = self.parent / f'{lane}-{end:06d}.pt'
        metadata = dict(teacher_free=lane == 'scratch', games=end)
        metadata.update(changes)
        save(path, self.model, self.optimizer, end * 10, **metadata)
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        assignments = [hashlib.sha256(f'{end}/{i}'.encode()).hexdigest() for i in range(2)]
        metrics = dict(lane=lane, start=end - BLOCK, end=end, assignments=assignments,
                       scheduled=BLOCK, incomplete=0, sha256=digest)
        path.with_suffix('.json').write_text(json.dumps(metrics), encoding='utf8')
        return digest

    def test_current_and_previous_digests_are_bound_to_their_lanes(self):
        result = anchor(self.parent, AT, BLOCK, self.fixed, self.spec)
        self.assertEqual(result['games'], AT)
        self.assertEqual(result['source'], self.fixed['source'])
        self.assertEqual(result['parent'], hashlib.sha256((self.parent / 'experiment.json').read_bytes()).hexdigest())
        self.assertEqual(result['models'], {lane: self.hashes[lane, AT] for lane in LANES})
        self.assertEqual(result['past'], {lane: self.hashes[lane, AT - BLOCK] for lane in LANES})

    def test_new_evaluation_rival_preserves_parent_training_evidence(self):
        new = dict(self.fixed, rival='d'*64)
        result = anchor(self.parent, AT, BLOCK, new, self.spec, new_rival=True)
        self.assertEqual(result.pop('parent_rival'), self.fixed['rival'])
        self.assertEqual(result, anchor(self.parent, AT, BLOCK, self.fixed, self.spec))
        for bad in [self.fixed, dict(new, imitation='e'*64), dict(new, rival=self.hashes['scratch', AT])]:
            with self.assertRaises(ValueError):
                anchor(self.parent, AT, BLOCK, bad, self.spec, new_rival=True)

    def test_parent_ready_order_is_bound_to_both_learner_generations(self):
        parent = dict(self.fixed, ready_ms=0.)
        (self.parent / 'experiment.json').write_text(json.dumps(dict(fixed=parent)), encoding='utf8')
        for lane, end in self.hashes:
            path = self.parent / f'{lane}-{end:06d}.json'
            record = json.loads(path.read_bytes())
            payload = f'{lane}-{end}'.encode()
            path.with_suffix('.dispatch.jsonl').write_bytes(payload)
            record['dispatch_sha256'] = hashlib.sha256(payload).hexdigest()
            path.write_text(json.dumps(record), encoding='utf8')
        result = anchor(self.parent, AT, BLOCK, self.fixed, self.spec)
        self.assertEqual(set(result['dispatch']), {'models', 'past'})
        path = self.parent / f'scratch-{AT-BLOCK:06d}.dispatch.jsonl'
        path.write_bytes(b'altered')
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            anchor(self.parent, AT, BLOCK, self.fixed, self.spec)
        path.unlink()
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            anchor(self.parent, AT, BLOCK, self.fixed, self.spec)

    def test_requires_two_complete_blocks_and_matching_inputs(self):
        for at in (0, BLOCK, AT + 1):
            with self.subTest(at=at), self.assertRaises(ValueError):
                anchor(self.parent, at, BLOCK, self.fixed, self.spec)
        for change in (dict(imitation='d'*64), dict(rival='d'*64),
                       dict(config=dict(self.model.config, width=64))):
            with self.subTest(change=change), self.assertRaises(ValueError):
                anchor(self.parent, AT, BLOCK, dict(self.fixed, **change), self.spec)

    def test_checkpoint_must_match_architecture_even_if_both_manifests_agree(self):
        changed = dict(self.fixed, config=dict(self.model.config, width=64))
        (self.parent / 'experiment.json').write_text(json.dumps(dict(fixed=changed)), encoding='utf8')
        with self.assertRaises(ValueError):
            anchor(self.parent, AT, BLOCK, changed, self.spec)

    def test_rejects_unmatched_assignments_or_stale_metrics_in_either_block(self):
        for end in (AT - BLOCK, AT):
            path = self.parent / f'imitation-{end:06d}.json'
            original = json.loads(path.read_text(encoding='utf8'))
            for change in (dict(assignments=list(reversed(original['assignments']))),
                           dict(sha256='d'*64), dict(lane='scratch'), dict(start=end - BLOCK + 1),
                           dict(end=end + 1), dict(scheduled=BLOCK - 1), dict(incomplete=1)):
                with self.subTest(end=end, change=change):
                    path.write_text(json.dumps(dict(original, **change)), encoding='utf8')
                    with self.assertRaises(ValueError):
                        anchor(self.parent, AT, BLOCK, self.fixed, self.spec)
            path.write_text(json.dumps(original), encoding='utf8')

    def test_ancestry_and_game_count_are_checked_even_with_a_valid_file_hash(self):
        for lane in LANES:
            for end in (AT - BLOCK, AT):
                for change in (dict(teacher_free=lane != 'scratch'), dict(games=end + 1)):
                    with self.subTest(lane=lane, end=end, change=change):
                        self.checkpoint(lane, end, **change)
                        with self.assertRaises(ValueError):
                            anchor(self.parent, AT, BLOCK, self.fixed, self.spec)
                self.checkpoint(lane, end)


if __name__ == '__main__':
    unittest.main()
