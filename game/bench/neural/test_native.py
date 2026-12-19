from io import BytesIO
from types import SimpleNamespace
from unittest.mock import patch
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import numpy as np

from native import schedules, Driver, Manual, HEADER, END, ROW, POLICY_MAGIC, PROFILE, LIVE_PROFILE, initialize
from native_audit import POLICY_LIMIT, audit_games, replace_games


def frame(rows, terminals=()):
    body = b''.join(END.pack(*result) for result in terminals)
    for i, obs in rows:
        body += ROW.pack(i, len(obs)) + obs.tobytes()
    return HEADER.pack(POLICY_MAGIC, len(body), len(rows), len(terminals)) + body


def observation(side):
    row = np.zeros(52+33+36*2, dtype='<i2')
    row[:5] = (1, 2, -1, 0, side)
    row[-1] = -1
    return row


def driver(data):
    process = SimpleNamespace(stdout=BytesIO(data), stdin=BytesIO())
    return Driver(process, [dict(corp='net', runner='past') for _ in range(3)], 2)


class ManualTests(unittest.TestCase):
    def test_structured_runs_require_version_ten_pass_on_both_ends(self):
        from contextlib import redirect_stderr
        from io import StringIO
        from native import arguments, manual_profile, run
        from model import COMPACT_PROFILES, STRUCTURED_PROFILE
        opts = arguments(['input', 'output', '--structured-runs', '--forced-passes', '--epochs', '1'])
        self.assertTrue(opts.current_links and opts.access_links)
        self.assertFalse(hasattr(arguments(['input', 'output', '--current-links']), 'structured_runs'))
        with self.assertRaisesRegex(ValueError, 'independent TypeScript verification'):
            run(opts)
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            arguments(['input', 'output', '--structured-runs'])

        flags = dict(forced_passes=True, live_ice=True, subroutines=True, captions=True, run_history=True,
                     access_links=True, current_links=True, structured_runs=True)
        self.assertEqual(manual_profile(**flags), STRUCTURED_PROFILE+'-pass')
        self.assertNotIn(STRUCTURED_PROFILE, COMPACT_PROFILES)
        self.assertIn(STRUCTURED_PROFILE+'-pass', COMPACT_PROFILES)
        for invalid in (dict(forced_passes=False), dict(current_links=False), dict(structured_runs=1),
                        dict(corp_text=True), dict(run_history=False), dict(access_links=False)):
            spec = flags | invalid
            with self.subTest(invalid=invalid):
                self.assertRaises(ValueError, Driver, None, [], 1, **spec)
                with tempfile.TemporaryDirectory() as directory:
                    path = Path(directory)/'bad.json'
                    path.write_text(json.dumps(spec))
                    self.assertRaises(ValueError, Manual, path, 'unused')

    def test_choice_links_require_forced_passes_and_ordinary_run_history(self):
        from contextlib import redirect_stderr
        from io import StringIO
        from native import arguments, manual_profile, run
        from model import COMPACT_PROFILES, CHOICE_PROFILE
        cli = ['input', 'output', '--linked-choices']
        opts = arguments([*cli, '--forced-passes', '--epochs', '1'])
        self.assertTrue(opts.current_links and opts.access_links)
        self.assertFalse(hasattr(opts, 'structured_runs'))
        with self.assertRaisesRegex(ValueError, 'independent TypeScript verification'):
            run(opts)
        for extra in ([], ['--forced-passes', '--structured-runs'], ['--forced-passes', '--corp-text']):
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                arguments(cli+extra)
        flags = dict(forced_passes=True, live_ice=True, subroutines=True, captions=True, run_history=True,
                     access_links=True, current_links=True, linked_choices=True)
        self.assertEqual(manual_profile(**flags), CHOICE_PROFILE+'-pass')
        self.assertIn(CHOICE_PROFILE+'-pass', COMPACT_PROFILES)
        self.assertNotIn(CHOICE_PROFILE, COMPACT_PROFILES)
        for invalid in (dict(forced_passes=False), dict(current_links=False), dict(linked_choices=1),
                        dict(structured_runs=True), dict(access_links=False), dict(run_history=False)):
            spec = flags | invalid
            with self.subTest(invalid=invalid):
                self.assertRaises(ValueError, Driver, None, [], 1, **spec)
                with tempfile.TemporaryDirectory() as directory:
                    path = Path(directory)/'bad.json'
                    path.write_text(json.dumps(spec))
                    self.assertRaises(ValueError, Manual, path, 'unused')

    def test_driver_cannot_swap_current_link_profiles_in_recovery_or_shadow(self):
        flags = dict(forced_passes=True, live_ice=True, subroutines=True, captions=True, run_history=True,
                     access_links=True, current_links=True)
        packet = frame([(0, observation(1))])
        for shadow in (False, True):
            for version in (9, 10, 11):
                for wire, offset in ((9, 29), (10, 33), (11, 37)):
                    magic = POLICY_MAGIC + offset + 2*shadow
                    proc = SimpleNamespace(stdout=BytesIO(magic.to_bytes(4, 'little') + packet[4:]))
                    reader = Driver(proc, [dict(runner='net')], 1, shadow=shadow, **flags,
                                    structured_runs=version == 10, linked_choices=version == 11)
                    if version == wire:
                        self.assertEqual(reader.receive(0)['batch'][0]['row'], observation(1).tobytes())
                    else:
                        self.assertRaises(ValueError, reader.receive, 0)

    def test_current_links_require_independent_verification_before_native_ppo(self):
        from native import arguments, run
        opts = arguments(['input', 'output', '--current-links', '--epochs', '1', '--device', 'cpu'])
        self.assertTrue(opts.access_links)
        with self.assertRaisesRegex(ValueError, 'independent TypeScript verification'):
            run(opts)

    def test_cloud_round_requires_trusted_deals_and_independent_reference(self):
        from cloud_train import recipe
        from native_replay import cloud_round
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            origin, out = root / 'scratch', root / 'download' / 'scratch'
            origin.mkdir()
            out.mkdir(parents=True)
            source = dict(seed='alpha', games=432, parallel=128, pairs=[['corp', 'runner']] * 432)
            (origin / 'workload.json').write_text(json.dumps(dict(rounds=[source])))
            (origin / 'initial.pt').write_bytes(b'initial')
            (root / 'source.tar.gz').write_bytes(b'code')
            (out / 'plan.json').write_text(json.dumps(recipe(root, 'scratch')))
            path = out / '0000.json'
            expected = dict(source, parallel=384, forced_passes=True, live_ice=True,
                            subroutines=True, captions=True, run_history=True, mode='policy', warmup=0)
            path.write_text(json.dumps(dict(expected, seed='different')))
            with self.assertRaisesRegex(ValueError, 'schedule'):
                cloud_round(path, root, 'bun', 1)
            path.write_text(json.dumps(expected))
            rows = [dict(deal=i, winner='corp', steps=1, passes=0, digest='a'*64) for i in range(432)]
            (out / '0000.choices.json').write_text(json.dumps([[0]] * len(rows)))
            (out / '0000.audit.json').write_text(json.dumps(dict(checked=rows, replayed=[], disputed=[])))
            with patch('native_replay.audit_games', return_value=rows) as audit:
                cloud_round(path, root, 'bun', 1)
                audit.assert_called_once()
                audit.return_value = [dict(rows[0], winner='runner'), *rows[1:]]
                with self.assertRaisesRegex(ValueError, 'local TypeScript'):
                    cloud_round(path, root, 'bun', 1)

    def test_deferred_hashes_match_eager_for_reused_slots_with_or_without_early_drain(self):
        corp, runner = observation(0), observation(1)
        wire = b''.join((POLICY_MAGIC + 2).to_bytes(4, 'little') + p[4:] for p in (
            frame([(0, corp), (1, runner)]),
            frame([(2, runner), (1, corp)], [(0, 2, 1)]),
            frame([], [(2, 1, 1), (1, 0, 2)])))
        jobs = [dict(index=i, corp='net', runner='net') for i in (9, 10, 11)]

        def replay(defer, early):
            submitted = {}
            proc = SimpleNamespace(stdout=BytesIO(wire), stdin=BytesIO())
            d = Driver(proc, jobs, 2, shadow=True, defer_hashes=defer, on_complete=submitted.__setitem__)
            for answers in ([0, 1], [1, 0]):
                before = [h.digest() for h in d.hashes]
                batch = d.receive(0)['batch']
                self.assertEqual([h.digest() for h in d.hashes] == before, defer)
                self.assertIsInstance(batch[0]['row'], bytes)
                # Replay may reindex the public batch. Evidence must remain
                # the original deal and unlabelled, pre-action observation.
                batch[0].update(i=99, row=b'changed')
                self.assertRaises(ValueError, d.send, 0, [0, 2])
                self.assertRaises(RuntimeError, d.receive, 0)
                if early:
                    d.drain_hashes()
                    self.assertNotEqual([h.digest() for h in d.hashes], before)
                    d.drain_hashes()
                d.send(0, answers)
            self.assertFalse(d.receive(0)['batch'])
            self.assertEqual(submitted, {10: [1, 0], 11: [1]})
            return [h.digest() for h in d.hashes], d.trace, proc.stdin.getvalue()

        eager = replay(False, False)
        for early in (True, False):
            self.assertEqual(replay(True, early), eager)

    def test_bad_frame_cannot_publish_a_partial_deferred_submission(self):
        self.assertRaises(ValueError, Driver, None, [], 1, defer_hashes=True)
        bad = observation(1)
        bad[-1] = 42
        proc = SimpleNamespace(stdout=BytesIO(frame([(0, observation(0)), (1, bad)])), stdin=BytesIO())
        d = Driver(proc, [dict(corp='net', runner='net')] * 2, 2, audit=True, defer_hashes=True)
        self.assertRaises(ValueError, d.receive, 0)
        d.drain_hashes()
        self.assertRaises(ValueError, d.send, 0, [0])
        self.assertEqual([h.digest() for h in d.hashes], [hashlib.sha256().digest()] * 2)
        self.assertFalse(proc.stdin.getvalue())

    def test_interrupted_shadow_preserves_prefix_but_never_publishes_it_as_a_result(self):
        config = dict(version=2, seed='failure', parallel=1, maxSteps=POLICY_LIMIT)
        jobs = [dict(index=0, corp='net', runner='net')]
        wire = (POLICY_MAGIC + 2).to_bytes(4, 'little') + frame([(0, observation(0))])[4:]
        with tempfile.TemporaryDirectory() as root, patch('native.subprocess.Popen') as popen:
            path = Path(root)/'0001.json'
            path.write_text(json.dumps(dict(seed='failure', parallel=1, games=1, forced_passes=False)))
            for save, action in ((False, 0), (True, 1), (True, 0)):
                sim = Manual(path, 'unused', shadow=True, save_failure=save)
                proc = popen.return_value.__enter__.return_value
                proc.stdout, proc.stdin = BytesIO(wire), BytesIO()
                with self.assertRaises(EOFError):
                    with sim(['bun', 'unused'], config, jobs, None) as d:
                        d.receive(0)
                        d.send(0, [action])
                        d.receive(0)
                self.assertIsNone(sim.trace)
                self.assertIsNone(sim.digests)
                if save:
                    self.assertEqual(json.loads(path.with_suffix('.failed.json').read_bytes()), [[1]])
                else:
                    self.assertFalse(path.with_suffix('.failed.json').exists())
                self.assertFalse(path.with_suffix('.choices.json').exists())

    def test_manual_retry_requires_answers_even_if_hashes_drained(self):
        row = observation(1)
        config = dict(version=2, seed='retry', parallel=1, maxSteps=POLICY_LIMIT)
        jobs = [dict(index=8, corp='net', runner='net')]
        with tempfile.TemporaryDirectory() as root, patch('native.subprocess.Popen') as popen:
            path = Path(root)/'retry.json'
            path.write_text(json.dumps(dict(seed='retry', parallel=1, games=1, forced_passes=False, ordinals=[8])))
            sim = Manual(path, 'unused', reference=True, retry=[8], defer_hashes=True)
            proc = popen.return_value.__enter__.return_value
            proc.stdout, proc.stdin = BytesIO(frame([(0, row)])), BytesIO()
            with self.assertRaisesRegex(RuntimeError, 'not fully drained'):
                with sim(['bun', 'unused'], config, jobs, None) as d:
                    d.receive(0)
                    self.assertEqual(d.hashes[0].digest(), hashlib.sha256().digest())
                    d.drain_hashes()
            self.assertIsNone(sim.trace)
            self.assertIsNone(sim.digests)

    def test_saved_replay_separates_retired_from_changed_evidence_and_old_recoveries(self):
        from native_replay import replay
        # Accept one recovered deal, reject one same-winner hash change
        # and keep the last unsupported episode out of matched totals.
        obs = observation(1)
        data = obs.tobytes()
        digest = hashlib.sha256(len(data).to_bytes(4, 'little') + data + bytes(4)).hexdigest()
        packets = []
        for rows, endings in [([(i, obs) for i in range(3)], []), ([], [(0, 1, 1), (1, 1, 1), (2, 2, 1)])]:
            packet = frame(rows, endings)
            packets.append((POLICY_MAGIC+2).to_bytes(4, 'little') + packet[4:])
        with tempfile.TemporaryDirectory() as d, patch('native.subprocess.Popen') as proc:
            p = proc.return_value.__enter__.return_value
            p.stdout, p.stdin, p.wait.return_value = BytesIO(b''.join(packets)), BytesIO(), 0
            path = Path(d)/'0000.json'
            path.write_text(json.dumps(dict(seed='test', games=3, parallel=3, forced_passes=False)))
            choices = path.with_suffix('.choices.json')
            choices.write_text(json.dumps([[0], [0], [0]]))
            evidence = [dict(deal=i, winner='runner', steps=1, passes=0,
                             digest=digest if i != 1 else '00'*32) for i in range(3)]
            path.with_suffix('.audit.json').write_text(json.dumps(
                dict(checked=evidence, replayed=[0, 2], disputed=[0])))
            result = replay(path, 'unused')
            self.assertEqual([result[k] for k in ('complete','steps','rows','recovered')], [1]*4)
            self.assertEqual(result['unsupported'], [2])
            self.assertEqual(result['mismatched'], [1])
            self.assertEqual(result['regressions'], [1])
            choices.write_text(json.dumps([[0], [0]]))
            self.assertRaises(ValueError, replay, path, 'unused')

    def test_preselect_all_registration_pairs_and_deal_seeds_before_the_first_update(self):
        a = dict(seed='league/0/0', games=2, parallel=1, pairs=[['c', 'r'], ['d', 's']])
        b = dict(a, seed='league/1/0', pairs=[['c', 's'], ['d', 'r']])
        self.assertEqual(schedules({'rounds': [a, b]}, 2, 2), [dict(a, parallel=2), dict(b, parallel=2)])
        self.assertEqual(schedules(a, 2), [a, dict(a, seed='league/0/0/epoch-1')])
        self.assertEqual(a['parallel'], 1)
        for rounds in [[a], [a, a], [a, dict(b, pairs=b['pairs'][:1])],
                       [a, dict(b, parallel=0)], [a, dict(b, ordinals=[1, 0])]]:
            self.assertRaises(ValueError, schedules, dict(rounds=rounds), 2)
        self.assertRaises(ValueError, schedules, dict(rounds=[a, b]), 2, 3)

    def test_old_live_frames_and_compact_transfer_are_rejected(self):
        rows = frame([(0, observation(0)), (1, observation(1))])
        for forced in (False, True):
            legacy = HEADER.pack(0x37545001 + forced, len(rows)-16, 2, 0) + rows[16:]
            d = driver(legacy)
            d.forced_passes = forced
            self.assertRaises(ValueError, d.receive, 0)
            suffix = '-pass' if forced else ''
            old = dict(profile='manual-compact-1' + suffix)
            current = dict(profile=PROFILE + suffix)
            with patch('native.torch.load', return_value=dict(schema=old)):
                args = SimpleNamespace(checkpoint='old.pt', transfer=True)
                self.assertRaises(ValueError, initialize, args, current, 'cpu')

    def test_live_observations_are_separated_on_the_wire_and_in_weights(self):
        rows = frame([(0, observation(0)), (1, observation(1))])
        live = HEADER.pack(POLICY_MAGIC + 4, len(rows)-16, 2, 0) + rows[16:]
        for enabled in (False, True):
            d = driver(rows if enabled else live)
            d.live_ice = enabled
            self.assertRaises(ValueError, d.receive, 0)
            src, dest = (PROFILE, LIVE_PROFILE) if enabled else (LIVE_PROFILE, PROFILE)
            with patch('native.torch.load', return_value=dict(schema=dict(profile=src))):
                args = SimpleNamespace(checkpoint='other.pt', transfer=True)
                self.assertRaises(ValueError, initialize, args, dict(profile=dest), 'cpu')
        d = driver(live)
        d.live_ice = True
        d.receive(0)
        d.send(0, [0, 0])

    def test_subroutine_profile_cannot_consume_a_live_ice_only_stream(self):
        rows = frame([(0, observation(0)), (1, observation(1))])
        for offset in (4, 8):
            d = driver(HEADER.pack(POLICY_MAGIC + offset, len(rows)-16, 2, 0) + rows[16:])
            d.live_ice = d.subroutines = True
            if offset == 4:
                self.assertRaises(ValueError, d.receive, 0)
            else:
                d.receive(0)
                d.send(0, [0, 0])

    def test_history_and_caption_only_frames_cannot_be_interchanged(self):
        packet = frame([(0, observation(0)), (1, observation(1))])
        for expected in (12, 16, 20, 24, 28):
            for sent in (12, 16, 20, 24, 28):
                magic = POLICY_MAGIC + sent
                d = driver(HEADER.pack(magic, len(packet)-16, 2, 0) + packet[16:])
                d.live_ice = d.subroutines = d.captions = True
                d.run_history = expected >= 16
                d.corp_text = expected == 20
                d.access_links = expected >= 24
                d.current_links = expected == 28
                if expected == sent:
                    self.assertEqual(len(d.receive(0)['batch']), 2)
                else:
                    self.assertRaises(ValueError, d.receive, 0)
        self.assertRaises(ValueError, Driver, None, [], 1, run_history=True)
        self.assertRaises(ValueError, Driver, None, [], 1, corp_text=True)
        self.assertRaises(ValueError, Driver, None, [], 1, access_links=True)
        self.assertRaises(ValueError, Driver, None, [], 1, live_ice=True, subroutines=True, captions=True,
                          run_history=True, current_links=True)
        self.assertRaises(ValueError, Driver, None, [], 1, live_ice=True, subroutines=True, captions=True,
                          run_history=True, corp_text=True, access_links=True)

    def test_count_only_non_bypassed_steps_in_trace(self):
        first = frame([(0, observation(0)), (1, observation(1))])
        first = HEADER.pack(POLICY_MAGIC + 1, len(first)-16, 2, 0) + first[16:]
        rows = frame([(2, observation(1)), (1, observation(0))])[16:]
        self.assertRaises(ValueError, driver(first).receive, 0)
        for steps in (7, 7597, POLICY_LIMIT, POLICY_LIMIT + 1):
            terminal = END.pack(0, 1, steps) + (steps - 1).to_bytes(4, 'little')
            second = HEADER.pack(POLICY_MAGIC + 1, len(terminal)+len(rows), 2, 1) + terminal + rows
            d = driver(first + second)
            d.forced_passes = True
            d.receive(0)
            d.send(0, [0, 0])
            if steps > POLICY_LIMIT:
                self.assertRaises(ValueError, d.receive, 0)
            else:
                self.assertEqual(d.receive(0)['results'],
                                 [dict(i=0, winner='runner', steps=steps, forced_passes=steps-1)])
                self.assertEqual(d.trace[0], [0])

    def test_route_mixed_seats_and_reused_lane_through_complete_episodes(self):
        corp, runner = observation(0), observation(1)
        d = driver(frame([(0, corp), (1, runner)]) + frame([(2, corp), (1, corp)], [(0, 1, 1)])
                   + frame([], [(1, 0, 2), (2, 1, 1)]))
        first = d.receive(0)['batch']
        self.assertEqual([x['pilot'] for x in first], ['net', 'past'])
        self.assertEqual(first[0]['row'], corp.tobytes())
        self.assertEqual(set(first[0]), {'i', 'side', 'pilot', 'row'})
        self.assertRaises(ValueError, d.send, 0, [0, 2])
        d.send(0, [0, 1])
        second = d.receive(0)
        self.assertEqual([x['i'] for x in second['batch']], [2, 1])
        self.assertEqual(second['results'], [dict(i=0, winner='runner', steps=1)])
        d.send(0, [1, 0])
        self.assertEqual(len(d.receive(0)['results']), 2)
        self.assertEqual(d.trace, [[0], [1, 0], [1]])
        self.assertEqual(d.remaining, [0])

    def test_retirement_is_not_a_terminal_and_is_provisional_only(self):
        first = frame([(0, observation(0))])
        last = frame([], [(0, 2, 1)])
        magic = (POLICY_MAGIC + 2).to_bytes(4, 'little')
        provisional = magic + first[4:] + magic + last[4:]
        self.assertRaises(ValueError, driver(provisional).receive, 0)
        for shadow in (False, True):
            proc = SimpleNamespace(stdout=BytesIO(provisional if shadow else first+last), stdin=BytesIO())
            d = Driver(proc, [dict(corp='net')], 1, shadow=shadow)
            d.receive(0)
            d.send(0, [1])
            if not shadow:
                self.assertRaises(ValueError, d.receive, 0)
                continue
            self.assertEqual(d.receive(0)['results'], [dict(i=0, steps=1, winner=None)])
            data = observation(0).tobytes()
            h = hashlib.sha256(len(data).to_bytes(4,'little') + data + (1).to_bytes(4,'little'))
            self.assertEqual(d.hashes[0].digest(), h.digest())

    def test_stream_submits_only_completed_games_using_original_ordinals(self):
        rows = frame([(0, observation(1)), (1, observation(0))])
        last = frame([], [(0, 2, 1), (1, 1, 1)])
        magic = (POLICY_MAGIC + 2).to_bytes(4, 'little')
        proc = SimpleNamespace(stdout=BytesIO(magic + rows[4:] + magic + last[4:]), stdin=BytesIO())
        submitted = {}
        jobs = [dict(index=8, runner='net'), dict(index=41, corp='net')]
        d = Driver(proc, jobs, 2, shadow=True, on_complete=submitted.__setitem__)
        d.receive(0)
        d.send(0, [0, 1])
        self.assertFalse(submitted)
        d.receive(0)
        self.assertEqual(submitted, {41: [1]})
        proc = SimpleNamespace(stdout=BytesIO(frame([(0, observation(1))]) + frame([], [(0, 0, 1)])),
                               stdin=BytesIO())
        retry = Driver(proc, jobs[:1], 1, audit=True, on_complete=submitted.__setitem__)
        retry.receive(0)
        retry.send(0, [1])
        retry.receive(0)
        self.assertEqual(submitted, {41: [1], 8: [1]})

    def test_whole_deal_recovery_in_global_seat_order(self):
        results = [dict(i=i, winner=('runner' if i == 1 else None)) for i in range(3)]
        sim = SimpleNamespace(trace=[[], [5], []], digests=['-', 'b', '-'])
        retry = SimpleNamespace(trace=[[1], [2]], digests=['a', 'c'], retry=[0, 2])
        ok = [dict(i=i, winner='corp') for i in range(2)]
        self.assertRaises(ValueError, replace_games, results, ['x', 'y'], sim, ok, ['a', 'b'], retry)
        merged = replace_games(results, ['x', 'y'], sim, ok, ['a', 'b', 'c', 'd'], retry)
        self.assertEqual(merged, ['a','b','x','y','c','d'])
        self.assertEqual(sim.trace, [[1], [5], [2]])
        self.assertEqual(sim.digests, ['a','b','c'])
        self.assertEqual([(r['i'],r['winner']) for r in results], [(0,'corp'),(1,'runner'),(2,'corp')])

    @patch('native_audit.subprocess.run')
    def test_replay_rejects_bad_labels_digest_deal_or_missing_evidence(self, call):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / 'work.json'
            path.write_text('{"games":1}')
            results = [dict(i=0, winner='corp', steps=3, forced_passes=2)]
            expected = dict(deal=0, winner='corp', steps=3, passes=2, digest='abcdef')
            args = (path, 'node', 2, results, [[1]], ['abcdef'])
            call.return_value.stdout = json.dumps(expected).encode()
            self.assertEqual(audit_games(*args), [expected])
            self.assertEqual(json.loads(call.call_args.kwargs['input']),
                             dict(deal=0, choices=[1], complete=True))
            for k,v in dict(deal=1, winner='runner', steps=4, passes=1, digest='abcdee').items():
                call.return_value.stdout = json.dumps({**expected, k:v}).encode()
                self.assertRaises(ValueError, audit_games, *args)
            call.return_value.stdout = b''
            self.assertRaises(ValueError, audit_games, *args)

    def test_reject_labels_duplicate_deals_and_truncated_episodes(self):
        corp, runner = observation(0), observation(1)
        for index in (2, 3, -1):
            bad = corp.copy()
            bad[index] += 1
            self.assertRaises(ValueError, driver(frame([(0, bad), (1, runner)])).receive, 0)
        self.assertRaises(ValueError, driver(frame([(0, corp), (0, runner)])).receive, 0)
        d = driver(frame([(0, corp), (1, runner)]) + frame([(2, corp), (1, runner)], [(0, 0, 2)]))
        d.receive(0)
        d.send(0, [0, 0])
        self.assertRaises(ValueError, d.receive, 0)
