"""E825 compact/padded selection and clocks on CPU-only synthetic receipts."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import offset_pair as trial
from test_scatter_crossover import sample


def inputs():
    events, logs, proofs = sample()
    # Both implementations capture eligible primary frames in E825.
    for lane in proofs:
        for i, proof in enumerate(lane):
            proof['scatter'].update(limit=384, calls=10, rows=440, graphs=1)
            proof['input'] = dict(indexed='ABBABAAB'[i//3] == 'B',
                                  stream=trial.STREAM, decoder=trial.DECODER)
    return events, logs, proofs


class OffsetPairTest(unittest.TestCase):
    def test_only_compact_primary_installs_decoder_and_recovery_keeps_assignment(self):
        actor = SimpleNamespace(staged=None, limit=384, indexed=None)
        dispatcher = trial.Dispatch.__new__(trial.Dispatch)
        dispatcher.proofs = []
        dispatcher.session = SimpleNamespace(primary=actor, finish=lambda *_: dict(scatter={}))
        ordinary, indexed = trial.native.Driver, object()

        def run(shadow):
            return dispatcher({}, [], {}, graphs={}, simulator=SimpleNamespace(shadow=shadow))

        with patch.object(trial.offset_check, 'primary_driver', return_value=indexed), \
                patch.object(trial.delivery_training.Actor, '__call__', side_effect=lambda *a, **k: trial.native.Driver):
            for i in range(24):
                enabled = 'ABBABAAB'[i//3] == 'B'
                self.assertIs(run(True), indexed if enabled else ordinary)
                self.assertIs(trial.native.Driver, ordinary)
                self.assertIs(run(False), ordinary)
                dispatcher.primary = SimpleNamespace(trace=[])
                dispatcher.finish(dict(audit=dict(replayed=[1])))
                receipt = dispatcher.proofs[-1]
                self.assertEqual(receipt['scatter'], dict(index=i, limit=384))
                self.assertIs(receipt['input']['indexed'], enabled)

    def test_rejects_stale_or_missing_packet_before_inference(self):
        actor = trial.Primary.__new__(trial.Primary)
        for indexed, staged in [(True, None), (False, object())]:
            actor.indexed, actor.staged = indexed, staged
            with self.subTest(indexed=indexed), self.assertRaisesRegex(ValueError, 'Wrong primary packet'):
                actor.step([], bf16=True)

    def test_both_arms_use_second_save_clock_and_drop_first_pair_even_on_repeated_mode(self):
        events, logs, proofs = inputs()
        events[0][2]['clock'] -= 3  # A different learner's clock must not affect this block.
        total = dict(timeline=dict(runs=[dict(events=e) for e in events]))
        detail = {arm: (None, None, dict(streaming_encoder=trial.STREAM)) for arm in 'ab'}
        files = [json.dumps(obj).encode() for obj in (dict(caps=trial.CAPS), *proofs)]
        with patch.object(trial.training, 'report', return_value=(total, detail)), \
                patch.object(trial.training, 'records', side_effect=logs), \
                patch.object(Path, 'read_bytes', side_effect=files):
            report = trial.report()['input']
        self.assertEqual([b['actor'] for b in report['blocks']],
                         ['padded', 'indexed', 'indexed', 'padded', 'indexed', 'padded', 'padded', 'indexed'])
        self.assertEqual([b['seconds'] for b in report['blocks']], [16, 10, 10, 16, 10, 16, 16, 10])
        for mode, seconds, repairs in [('padded', 64, 0), ('indexed', 40, 1)]:
            row = report[mode]
            self.assertEqual((row['seconds'], row['games'], row['repairs']), (seconds, 6912, repairs))
            self.assertEqual(row['decisions_s'], 6400/seconds)

    def test_rejects_mismatched_input_or_uncaptured_reference_even_on_excluded_update(self):
        for update, field, name, value in [(0, 'input', 'indexed', True), (3, 'input', 'indexed', False),
                                           (0, 'input', 'indexed', 0), (3, 'input', 'indexed', 1),
                                           (6, 'input', 'decoder', 'other'), (14, 'input', 'stream', 'other'),
                                           (9, 'scatter', 'limit', 0), (17, 'scatter', 'calls', 0)]:
            _, logs, proofs = inputs()
            proofs[1][update][field][name] = value
            with self.subTest(update=update, field=name), self.assertRaises(ValueError):
                trial.lane(logs[1], proofs[1])


if __name__ == '__main__':
    unittest.main()
