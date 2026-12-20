"""A shared rollout clock must count only the intended, fully audited mode."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scatter_crossover as trial


def sample():
    events, logs, proofs = [[], []], [[], []], [[], []]
    clock = captures = 0
    for i in range(24):
        scatter = 'ABBABAAB'[i//3] == 'B'
        clock += 100 if i % 3 == 0 else 5 if scatter else 8
        captures += int(scatter and not captures)
        for slot in range(2):
            events[slot].append(dict(event='saved', index=i*2+slot, clock=clock+slot))
            repair = i == 4 and slot == 1
            logs[slot].extend([
                dict(arena=dict(games=432, upload_bytes=1400, neural_steps=500, batches=12,
                                read_s=1., pack_s=.1, inference_s=1., sample_record_s=.2, seconds=2.3)),
                dict(audit_s=1., streamed=True, verified=432, disputed=[], replayed=[1] if repair else []),
                dict(iteration=i, teacher_free=True, games=432, decisions=400),
                dict(replays=10, graphs=captures+1, oom=0),
                dict(ppo=dict(choices=400)), dict(ppo=dict(choices=400)),
                dict(total_s=8., staging_s=1., rollout_s=4., epochs_s=[1., 1.])])
            proofs[slot].append(dict(frames=[10+repair, 0, 2], ordered=[436 if repair else 440, 380],
                                     discarded=[5, 4] if repair else [0, 0],
                                     scatter=dict(index=i, limit=384 if scatter else 0, bytes=1400,
                                                  calls=10 if scatter else 0, rows=440 if scatter else 0,
                                                  graphs=captures)))
    return events, logs, proofs


class ScatterTest(unittest.TestCase):
    def test_only_actor_mode_varies_and_recovery_never_uses_primary(self):
        self.assertEqual(trial.training.schedule(trial.CONFIG).rounds, 24)
        for flag in ('dispatch', 'two_step', 'history_critic', 'frame_storage'):
            with self.assertRaisesRegex(ValueError, 'ordinary recipe'):
                trial.training.schedule(dict(trial.CONFIG, **{flag: True}))
        session = trial.Crossover(SimpleNamespace(net=None, bf16=True), None)
        session.primary = SimpleNamespace()
        repair = object()
        with patch.object(trial.scatter_session.Session, 'actor', side_effect=[session.primary, repair]*24), \
                patch.object(trial.scatter_session.Session, 'finish') as finish:
            for i in range(24):
                limit = 384 if 'ABBABAAB'[i//3] == 'B' else 0
                self.assertEqual(session.actor([]).limit, limit)
                self.assertIs(session.actor([]), repair)
                finish.return_value = dict(scatter=dict(calls=int(bool(limit))))
                proof = session.finish([], [])['scatter']
                self.assertEqual((proof['index'], proof['limit']), (i, limit))
            with self.assertRaisesRegex(ValueError, 'Unexpected'):
                trial.enabled(24)

    def test_shared_clock_drops_transitions_and_includes_repaired_games_once(self):
        result = trial.measure(*sample())
        self.assertEqual([b['seconds'] for b in result['blocks']], [16, 10, 10, 16, 10, 16, 16, 10])
        for mode, seconds, repairs in [('ordinary', 64, 0), ('scatter', 40, 1)]:
            t = result[mode]
            self.assertEqual((t['seconds'], t['games'], t['repairs']), (seconds, 6912, repairs))
            self.assertEqual(t['decisions_s'], 6400/seconds)

    def test_wrong_graph_mode_incomplete_capture_or_ppo_fails_even_on_transition(self):
        for index, key, value in [(0, 'calls', 1), (3, 'graphs', 0), (4, 'rows', 100),
                                  (8, 'calls', 9), (9, 'graphs', 0), (16, 'limit', 384)]:
            events, logs, proofs = sample()
            proofs[0][index]['scatter'][key] = value
            with self.subTest(index=index, key=key), self.assertRaises(ValueError):
                trial.measure(events, logs, proofs)
        for epoch in (0, 1):
            events, logs, proofs = sample()
            logs[1][4+epoch]['ppo']['choices'] -= 1
            with self.assertRaisesRegex(ValueError, 'PPO choices'):
                trial.measure(events, logs, proofs)


if __name__ == '__main__':
    unittest.main()
