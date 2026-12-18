"""Check protocol, attribution and shutdown with real one-line pipe workers."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from native_audit import AuditWorkers, StreamAudit, audit_games, replace_games, retire_disputes


# The subprocess knows only the order of the buttons it was told to press.
# Use the same command substitution for both reference and streaming drivers.
WORKER = """
import hashlib, json, sys
generation = checked = 0
for line in sys.stdin:
    item = json.loads(line)
    if 'open' in item:
        assert '--persistent' in sys.argv and item['open'] == generation + 1
        generation, checked = item['open'], 0
        raw = open(item['workload'], 'rb').read()
        digest = hashlib.sha256(raw).hexdigest()
        print(json.dumps(dict(opened=generation, schedule='bad' if MODE == 'wrong' else digest)), flush=True)
        continue
    if 'seal' in item:
        assert item['seal'] == generation
        sealed = True if MODE == 'bool' else generation-int(MODE=='stale')
        print(json.dumps(dict(sealed=sealed, checked=checked+int(MODE=='over'))), flush=True)
        continue
    checked += 1
    assert set(item) == {"deal", "choices", "complete"} and item["complete"] is True
    deal, choices = item["deal"], item["choices"]
    if MODE == "missing":
        sys.exit(0)
    if MODE == "blocked" and deal == 0:
        sys.stdin.read()
        sys.exit(0)
    reply = dict(deal=deal, steps=len(choices)+1, passes=1, winner="corp",
                 digest=",".join(map(str, choices)))
    if MODE == "blocked":
        reply["deal"] = 0
    if MODE == "conflict" and "--report-mismatch" in sys.argv and deal != 2:
        reply = dict(deal=deal, mismatch=1) if deal == 0 else dict(reply, digest="a"*64)
    print(json.dumps(reply), flush=True)
if MODE == "extra":
    print("{}")
if MODE == "failed":
    sys.exit(3)
"""


class StreamingTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / 'workload.json'
        self.path.write_text('{"games":3}', encoding='utf8')
        self.results = [dict(i=i, winner='corp', steps=3, forced_passes=1) for i in range(3)]
        self.choices = [[2, i] for i in range(3)]
        self.digests = ['2,0', '2,1', '2,2']
        self.inputs = self.results, self.choices, self.digests

    def worker(self, mode='ok'):
        script = f'MODE = {mode!r}\n' + WORKER
        return patch('native_audit.sim_command', return_value=[sys.executable, '-u', '-c', script, 'sim.ts'])

    def submit(self, audit):
        # A lagging original ID arrives last after a whole-game retry.
        for i in (2, 0, 1):
            audit.submit(i, self.choices[i])

    def test_out_of_order_complete_games_match_reference_in_deal_order(self):
        with self.worker():
            expected = audit_games(self.path, 'node', 2, *self.inputs)
            with StreamAudit(self.path, 'node', 2) as audit:
                self.submit(audit)
                self.assertEqual(audit.finish(*self.inputs), expected)
                self.assertRaises(RuntimeError, audit.submit, 0, [1])

    def test_persistent_workers_reload_schedule_between_independent_rounds(self):
        with self.worker(), AuditWorkers() as workers:
            for n in range(2):
                self.path.write_text(json.dumps(dict(games=3, seed=str(n))))
                with StreamAudit(self.path, 'node', 2, session=workers) as audit:
                    if not n:
                        processes = tuple(audit._processes)
                    self.assertEqual(tuple(audit._processes), processes)
                    self.submit(audit)
                    self.assertEqual([r['digest'] for r in audit.finish(*self.inputs)], self.digests)
                self.assertTrue(all(p.poll() is None for p in processes))
                self.choices[0], self.digests[0] = [1, 2], '1,2'
        self.assertTrue(all(p.returncode == 0 for p in processes))

    def test_schedule_hash_round_and_count_each_gate_the_update(self):
        for mode in ('wrong', 'stale', 'over', 'bool'):
            with self.subTest(mode=mode), self.worker(mode), self.assertRaisesRegex(ValueError, 'Wrong audit'):
                with AuditWorkers() as workers:
                    with StreamAudit(self.path, 'node', 2, session=workers) as audit:
                        self.submit(audit)
                        audit.finish(*self.inputs)
            self.assertTrue(all(p.poll() is not None for p in workers._processes))

    def test_missing_unknown_and_duplicate_deals_cannot_fill_slots(self):
        with self.worker(), self.assertRaisesRegex(ValueError, 'Missing submitted'):
            with StreamAudit(self.path, 'node', 1) as audit:
                audit.submit(0, self.choices[0])
                for deal in (0, -1, 3):
                    self.assertRaises(ValueError, audit.submit, deal, [1])
                audit.finish(*self.inputs)

    def test_never_accept_changes_to_sent_choices_workload_or_hash(self):
        for field in ('choices', 'schedule', 'digest'):
            with self.subTest(field=field), self.worker(), self.assertRaisesRegex(ValueError, field):
                with StreamAudit(self.path, 'node', 1) as audit:
                    self.submit(audit)
                    if field == 'choices':
                        self.choices[1][0] = 3
                    elif field == 'schedule':
                        self.path.write_text(json.dumps(dict(games=3, seed='other')), encoding='utf8')
                    else:
                        self.digests[0] = 'wrong'
                    audit.finish(*self.inputs)
            self.choices[1][0] = 2

    def test_incomplete_response_extra_output_and_failure_after_last_reply(self):
        for mode, failure in [('missing', ValueError), ('extra', ValueError), ('failed', subprocess.CalledProcessError)]:
            with self.subTest(mode=mode), self.worker(mode), self.assertRaises(failure):
                with StreamAudit(self.path, 'node', 1) as audit:
                    self.submit(audit)
                    audit.finish(*self.inputs)

    def test_disagreement_stops_another_worker_waiting_on_its_pipe(self):
        with self.worker('blocked'), self.assertRaisesRegex(ValueError, 'TS disagreement'):
            with StreamAudit(self.path, 'node', 2) as audit:
                for i in range(3):
                    audit.submit(i, self.choices[i])
                audit.finish(*self.inputs)
        self.assertTrue(all(proc.poll() is not None for proc in audit._processes))

    def test_disputes_require_new_strict_evidence_for_each_matching_global_deal(self):
        def replace(disputes):
            self.assertEqual(list(disputes), [0, 1])
            self.assertEqual(disputes[0]['mismatch'], 1)
            self.assertEqual(disputes[1]['digest'], 'a'*64)
            for i in disputes:
                self.choices[i] = [4, i]
                self.digests[i] = f'4,{i}'

        with self.worker('conflict'), StreamAudit(self.path, 'node', 2, report_mismatch=True) as audit:
            self.submit(audit)
            report = audit.finish(*self.inputs, repair=replace)
            self.assertEqual([r['digest'] for r in report], ['4,0', '4,1', '2,2'])

    def test_bad_replacement_or_mutation_of_other_deals_is_fatal(self):
        for index, error in [(0, 'TS disagreement'), (2, 'Unrelated choices')]:
            with self.subTest(index=index), self.worker('conflict'), self.assertRaisesRegex(ValueError, error):
                with StreamAudit(self.path, 'node', 1, report_mismatch=True) as audit:
                    self.submit(audit)
                    audit.finish(*self.inputs, repair=lambda _: self.choices[index].append(5))
            self.choices[index].pop()

    def test_joint_recovery_keeps_game_and_seat_order_across_retired_gaps(self):
        self.results[0]['winner'] = None
        self.choices[0] = [2]
        primary = SimpleNamespace(trace=self.choices, digests=self.digests)
        merged = []

        def replay(disputes):
            self.assertEqual(list(disputes), [1])
            kept = retire_disputes(self.results, ['1c', '1r', '2c', '2r'], disputes)
            retry = SimpleNamespace(retry=[0, 1], trace=[[4, 0], [4, 1]], digests=['4,0', '4,1'])
            rows = [dict(self.results[i], winner='corp') for i in retry.retry]
            merged.extend(replace_games(self.results, kept, primary, rows, ['c', 'r', 'C', 'R'], retry))

        with self.worker('conflict'), StreamAudit(self.path, 'node', 2, report_mismatch=True) as audit:
            for i in (2, 1):
                audit.submit(i, self.choices[i])
            report = audit.finish(*self.inputs, repair=replay, retired=[0])
        self.assertEqual([r['digest'] for r in report], ['4,0', '4,1', '2,2'])
        self.assertEqual(merged, ['c', 'r', 'C', 'R', '2c', '2r'])

    def test_joint_recovery_never_waives_missing_or_failed_evidence(self):
        self.results[0]['winner'] = None
        for pending, submitted, error in (([0, 0], [1, 2], 'Invalid retired'),
                                          ([0, 1], [2], 'Incomplete audit'),
                                          ([0], [0, 1, 2], 'Missing submitted'),
                                          ([0], [2], 'Missing submitted'),
                                          ([0], [1, 2], 'Incomplete audit')):
            with self.subTest(pending=pending, submitted=submitted), self.worker(), self.assertRaisesRegex(ValueError, error):
                with StreamAudit(self.path, 'node', 1, report_mismatch=True) as audit:
                    for i in submitted:
                        audit.submit(i, self.choices[i])
                    audit.finish(*self.inputs, repair=lambda _: None, retired=pending)
        with self.worker(), self.assertRaisesRegex(ValueError, 'TS disagreement'):
            with StreamAudit(self.path, 'node', 1, report_mismatch=True) as audit:
                for i in (1, 2):
                    audit.submit(i, self.choices[i])
                def bad(_):
                    self.results[0]['winner'] = 'corp'
                    self.digests[0] = 'bad'
                audit.finish(*self.inputs, repair=bad, retired=[0])

    def test_no_silent_exit_or_unbounded_process_count(self):
        with self.worker(), self.assertRaisesRegex(RuntimeError, 'without verification'):
            with StreamAudit(self.path, 'node', 1):
                pass
        self.path.write_text('{"games":65}', encoding='utf8')
        self.assertRaises(ValueError, StreamAudit, self.path, 'node', 65)
