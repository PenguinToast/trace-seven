"""CPU checks for frozen and recorded rollouts, including nonconsecutive seats."""
from io import BytesIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _Readback, _draws, play
from learning import Sequence, credit
from model import Policy, batch_rows
from native import END, HEADER, ROW, POLICY_LIMIT, POLICY_MAGIC, Manual
from native_audit import replace_games
from native_forward import Forward


SPEC = dict(version=2, profile='manual-compact-7', cardIds=['palisade', 'sure_gamble'],
            dimensions=dict(state=48, board=32, actions=36))


def request(i, side, b, a):
    row = np.zeros(52 + 33 * b + 36 * a, dtype='<i2')
    row[:5] = (b, a, -1, 0, int(side == 'runner'))
    row[9:11] = (i % 7, a - b)
    board = row[52:52 + 32*b].reshape(b, 32)
    board[:, 1] = 16
    board[0, 1] = 14
    board[-1, [0, 21, 31]] = (1, 1, -7)
    moves = row[52 + 32*b:-b].reshape(a, 36)
    moves[:, 1] = 1 + np.arange(a) % 10
    moves[-1, [0, 2, 3, 35]] = (2, 1, b, -5)
    row[-b:] = -1
    return dict(i=i, side=side, row=row.tobytes())


def manual(net, packed, frames, *, retry=False, record_menu=False, defer_hashes=False, pinned_readback=False):
    """Drive the real binary reader with scripted native and TS responses."""
    profile = net.spec['profile']
    version = int(profile.split('-')[2])
    forced = profile.endswith('-pass')
    ids = [1] if retry else [0, 1, 2]
    jobs = [dict(index=i, corp='net', runner='net') for i in ids]
    settings = dict(seed='sampled', parallel=min(2, len(ids)), maxSteps=POLICY_LIMIT)
    spec = dict(settings, games=len(ids), live_ice=True, subroutines=True, captions=True,
                run_history=version >= 6, corp_text=version == 7, access_links=version >= 8, current_links=version >= 9,
                structured_runs=version == 10, linked_choices=version == 11, forced_passes=forced)
    if retry:
        spec['ordinals'] = ids
    file = Mock()
    file.read_bytes.return_value = json.dumps(spec).encode()
    sim = Manual(file, 'unused', reference=retry, shadow=not retry, retry=ids if retry else None, defer_hashes=defer_hashes)
    magic = POLICY_MAGIC + 4 * (version - 2) + 2 * (not retry) + forced
    stream = bytearray()
    for rows, terminals in frames:
        body = bytearray()
        for i, winner, length in terminals:
            body += END.pack(i, winner, length + forced)
            if forced:
                body += (1).to_bytes(4, 'little')
        for i, side, b, a in rows:
            data = request(ids[i], side, b, a)['row']
            body += ROW.pack(i, len(data)//2) + data
        stream += HEADER.pack(magic, len(body), len(rows), len(terminals)) + body
    with patch('native.subprocess.Popen') as launch:
        process = launch.return_value.__enter__.return_value
        process.stdout, process.stdin = BytesIO(stream), BytesIO()
        process.wait.return_value = 0
        result, trajectories = play(settings, jobs, {'net': net}, sample=True, record=True,
                                    simulator=sim, record_menu=record_menu, packed_rollout=packed,
                                    pinned_readback=pinned_readback)
    return result, trajectories, sim


class NativeForwardTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(1729)
        cls.net = Policy(SPEC, width=16, depth=2).eval()

    @torch.inference_mode()
    def test_scores_match_original_loop_over_reordered_seats_and_tails(self):
        # The final seat index exceeds int16. A wider board and menu also
        # exercise the unbucketed fallback without truncating the last link.
        batches = [
            [request(20000, 'runner', 3, 7), request(4, 'corp', 8, 1)],
            [request(4, 'runner', 2, 1)],
            [request(4, 'corp', 6, 3), request(20000, 'runner', 3, 1)],
            [request(4, 'runner', 193, 2), request(7, 'corp', 2, 65)],
            [request(7, 'runner', 2, 1), request(4, 'corp', 3, 2), request(20000, 'corp', 3, 1)],
            [request(20000, 'runner', 3, 7), request(4, 'corp', 8, 1)],
        ]
        dense = Forward(self.net, None, 20001)
        fast = Forward(self.net, None, 20001, optimized=True)
        memory, snapshots = {}, []
        zero = torch.zeros(self.net.width)
        words = seats = 0
        for batch in batches:
            keys = [(x['i'], x['side']) for x in batch]
            inputs = batch_rows([np.frombuffer(x['row'], '<i2') for x in batch], self.net.device, SPEC)
            hidden = torch.stack([memory.get(key, zero) for key in keys])
            logits, value, _, after = self.net(*inputs, hidden=hidden)
            memory.update(zip(keys, after.unbind(), strict=True))
            expected = torch.cat((logits.float(), value[:, None]), 1).numpy()
            words += sum(x.numel() for x in inputs)
            seats += len(keys)
            for forward in (dense, fast):
                got = forward.run(batch)
                self.assertTrue(got.flags.c_contiguous)
                self.assertEqual(got.dtype, np.float32)
                np.testing.assert_array_equal(got, expected)
                self.assertEqual(forward.shape, (len(keys), inputs[1].size(1), inputs[2].size(1)))
            snapshots.append(got)
        self.assertEqual(dense.upload_bytes, 4 * words)
        self.assertEqual(fast.upload_bytes, 2 * words + 8 * seats)
        self.assertGreater(fast.pack_s, 0.)
        self.assertGreater(fast.forward_s, 0.)
        self.assertFalse(np.array_equal(snapshots[0], snapshots[-1]))
        reset = Forward(self.net, None, 20001, optimized=True)
        np.testing.assert_array_equal(reset.run(batches[0]), snapshots[0])

    def test_graph_replay_keeps_only_requested_history_and_no_label_tail(self):
        # A graph owns reusable result buffers. The next call must not
        # overwrite a dormant seat's history or include the old menu rows.
        result = torch.empty(1, self.net.width)
        observed = []

        def replay(state, board, actions, hidden):
            observed.append(hidden.clone())
            result.fill_(len(observed))
            self.assertTrue(torch.is_autocast_enabled('cpu'))
            self.assertEqual(actions[0, -1, 35].item(), -5)
            self.assertEqual(board[0, -1, 31].item(), -7)
            return actions[:, :, 1].float(), hidden[:, 0], None, result

        forward = Forward(self.net, replay, 2, optimized=True)
        first = forward.run([request(1, 'corp', 9, 7)])
        storage = forward._host
        forward.run([request(0, 'runner', 3, 1)])
        forward.run([request(1, 'runner', 3, 1)])
        last = forward.run([request(1, 'corp', 4, 2)])
        self.assertIs(forward._host, storage)
        self.assertEqual([x[0, 0].item() for x in observed], [0, 0, 0, 1])
        np.testing.assert_array_equal(first, [[1, 2, 3, 4, 5, 6, 7, 0]])
        np.testing.assert_array_equal(last, [[1, 2, 1]])

    def test_reject_ambiguous_history_before_any_write(self):
        item = request(1, 'runner', 3, 2)
        for optimized in (False, True):
            forward = Forward(self.net, None, 2, optimized=optimized)
            for bad in ([], [item, item], [dict(item, i=-1)], [dict(item, i=2)]):
                self.assertRaises(ValueError, forward.run, bad)
            self.assertEqual(forward.upload_bytes, 0)

    def test_recorded_choices_history_credit_and_recovery_are_identical(self):
        # Game 1 retires with both seats already in memory. A replacement
        # enters the vacated lane. TS later restarts game 1 as local game 0.
        primary = [
            ([(0, 'corp', 3, 1), (1, 'runner', 8, 4)], []),
            ([(1, 'corp', 3, 7), (0, 'runner', 4, 2)], []),
            ([(0, 'corp', 7, 4), (1, 'runner', 6, 5)], []),
            ([(2, 'corp', 2, 3), (0, 'runner', 6, 7)], [(1, 2, 3)]),
            ([(2, 'runner', 4, 1)], [(0, 0, 4)]),
            ([(2, 'runner', 3, 2)], []),
            ([], [(2, 1, 3)]),
        ]
        recovery = [
            ([(0, 'runner', 8, 4)], []),
            ([(0, 'corp', 3, 7)], []),
            ([(0, 'runner', 6, 5)], []),
            ([(0, 'corp', 4, 2)], []),
            ([], [(0, 1, 4)]),
        ]
        for profile in ('manual-compact-5-pass', 'manual-compact-6', 'manual-compact-7', 'manual-compact-8-pass',
                        'manual-compact-9-pass', 'manual-compact-10-pass', 'manual-compact-11-pass'):
            net = Policy(dict(SPEC, profile=profile), width=16, depth=1)
            keep_menu = profile.endswith(('7', '8-pass', '9-pass', '10-pass', '11-pass'))
            for packed, defer, pinned in ((False, False, False), (True, False, False), (True, True, False),
                                          (True, False, True), (True, True, True)):
                options = dict(record_menu=keep_menu, defer_hashes=defer, pinned_readback=pinned)
                results, kept, sim = manual(net, packed, primary, **options)
                self.assertTrue(net.training)
                self.assertEqual([t.job for t in kept], [0, 0, 2, 2])
                replay = manual(net, packed, recovery, retry=True, **options)
                self.assertEqual(sim.trace[1], replay[2].trace[0][:3])
                merged = replace_games(results, kept, sim, *replay)
                observed = []
                for seat, t in enumerate(merged):
                    result = 1 if results[seat//2]['winner'] == ('corp', 'runner')[seat%2] else -1
                    self.assertEqual([r[0][3] for r in t], [0] * (len(t)-1) + [result])
                    self.assertFalse(t[0][3].any())
                    if len(t) > 1:
                        self.assertTrue(t[1][3].any())
                    for row, logp, value, hidden, *menu in t:
                        self.assertTrue((row[-int(row[0]):] == -1).all())
                        self.assertEqual(row[4], seat % 2)
                        if keep_menu:
                            self.assertEqual(menu[0][row[2]], logp)
                        observed.append((row.tobytes(), logp, value, hidden.tobytes(),
                                         menu[0].tobytes() if menu else None))
                    seq = Sequence([r[0] for r in t], result, [r[1:] for r in t])
                    credit(seq, .8, .95)
                    observed.append((seq.returns.tobytes(), seq.advantages.tobytes()))
                current = results, sim.trace, sim.digests, observed
                if packed:
                    self.assertEqual(current, dense)
                else:
                    dense = current

    def test_readback_waits_after_drawing_and_also_on_cpu_work_failure(self):
        # Emulate a delayed copy with a poisoned destination on CPU. The
        # sampler must not read it before wait(), even on singleton menus.
        events = []

        class Delayed(_Readback):
            def start(self, scores):
                events.append('start')
                self.source = scores
                self.destination = super().start(scores)
                return self.destination.fill_(float('nan'))

            def wait(self):
                events.append('wait')
                self.destination.copy_(self.source)

        def draw(*args):
            events.append('draw')
            return _draws(*args)

        frames = [([(0, 'runner', 8, 1)], []), ([(0, 'corp', 3, 2)], []), ([], [(0, 1, 2)])]
        with patch('arena._Readback', Delayed), patch('arena._draws', side_effect=draw):
            manual(self.net, True, frames, retry=True, pinned_readback=True)
        self.assertEqual(events, ['start', 'draw', 'wait'] * 2)
        events.clear()
        with patch('arena._Readback', Delayed), patch('arena._draws', side_effect=ValueError('draw error')):
            with self.assertRaisesRegex(ValueError, 'draw error'):
                manual(self.net, True, frames, retry=True, pinned_readback=True)
        self.assertEqual(events, ['start', 'wait'])

    def test_pipelined_answers_match_alternating_on_uneven_cohort_tails(self):
        from contextlib import contextmanager
        streams = [
            [(1, 'runner', 4, 1), (0, 'corp', 5, 2)],
            [(1, 'corp', 3, 6), (0, 'runner', 7, 4)],
            [(0, 'corp', 8, 3)],
            [(0, 'runner', 2, 7)],
            [(0, 'corp', 2, 1)],
        ]
        launched = []

        class Delayed(_Readback):
            def start(self, scores):
                if hasattr(self, 'source'):
                    raise RuntimeError('Reusing a live host buffer')
                launched.append('start')
                self.source = scores.clone()
                self.destination = super().start(scores)
                return self.destination.fill_(float('nan'))

            def wait(self):
                if hasattr(self, 'source'):
                    launched.append('wait')
                    self.destination.copy_(self.source)
                    del self.source

        def trial(pipe):
            positions, trace = [0, 0], [[], []]
            driver = Mock(remaining=[1, 1], defer_hashes=True)

            def receive(w):
                i = positions[w]
                self.assertEqual(i, len(trace[w]))
                if i == (2 if w else len(streams)):
                    driver.remaining[w] = 0
                    return dict(results=[dict(i=w, winner='corp', steps=i)], batch=[])
                positions[w] += 1
                row = next(entry for entry in streams[i] if entry[0] == w)
                return dict(results=[], batch=[dict(request(*row), pilot='net')])

            driver.receive.side_effect = receive
            driver.send.side_effect = lambda w, answers: trace[w].extend(answers)

            @contextmanager
            def simulator(*args):
                yield driver

            simulator.spec = dict(captions=True, run_history=True, corp_text=True)
            config = dict(seed='two-pipes', workers=2, groups=2, parallel=2, maxSteps=POLICY_LIMIT)
            jobs = [dict(index=i, corp='net', runner='net') for i in range(2)]
            with patch('arena._Readback', Delayed):
                results, trajectories = play(config, jobs, {'net': self.net}, sample=True, record=True,
                                             record_menu=True, packed_rollout=True, pinned_readback=True,
                                             simulator=simulator, pipeline=pipe)
            self.assertEqual(driver.drain_hashes.call_count, 7)
            self.assertEqual(list(map(len, trajectories)), [3, 2, 1, 1])
            return results, trace, [[(r.tobytes(), l, v, h.tobytes(), m.tobytes())
                                    for r, l, v, h, m in t] for t in trajectories]

        control = trial(False)
        self.assertEqual(launched, ['start', 'wait'] * 7)
        launched.clear()
        self.assertEqual(control, trial(True))
        self.assertEqual(launched[:3], ['start', 'start', 'wait'])
        self.assertEqual(launched.count('wait'), 7)

    def test_packed_path_rejects_evaluation_other_pilots_and_incompatible_profiles(self):
        sim = Mock()
        sim.spec = dict(captions=True, run_history=True, corp_text=True)
        job = dict(index=0, corp='net', runner='net')
        config = dict(seed='test', parallel=1, maxSteps=POLICY_LIMIT)
        with self.assertRaisesRegex(ValueError, 'packed'):
            play(config, [job], {'net': self.net}, sample=True, record=True, simulator=sim, pinned_readback=True)
        for changes in (dict(record=False), dict(sample=False), dict(networks={'net': self.net, 'past': self.net}),
                        dict(jobs=[dict(job, runner='hard')]), dict(config=dict(config, search=1)),
                        dict(simulator=Mock(spec_set=[]))):
            args = dict(config=config, jobs=[job], networks={'net': self.net}, sample=True,
                        record=True, simulator=sim, packed_rollout=True)
            self.assertRaises(ValueError, play, **{**args, **changes})
        sim.spec['corp_text'] = False
        with self.assertRaisesRegex(ValueError, 'compact'):
            play(config, [job], {'net': self.net}, sample=True, record=True, simulator=sim, packed_rollout=True)


if __name__ == '__main__':
    unittest.main()
