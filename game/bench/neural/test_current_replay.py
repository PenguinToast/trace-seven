"""A new projection must consume the entire original game in both pass modes."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from current_replay import compare, sealed


class CompleteReplay(unittest.TestCase):
    def test_compare_choices_against_ordinary_links_even_from_structured_source(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp)/'0000.json'
            workload = dict(seed='game', live_ice=True, subroutines=True, captions=True,
                            run_history=True, forced_passes=True, current_links=True,
                            access_links=True, structured_runs=True)
            path.write_text(json.dumps(workload))
            path.with_suffix('.choices.json').write_text('[[1]]')
            path.with_suffix('.audit.json').write_text(json.dumps(
                dict(checked=[dict(deal=0, steps=2, passes=1, winner='runner')])))
            seen = []

            def drive(sim, choices):
                seen.append(sim.spec)
                sim.trace = choices
                sim.digests = ['a'*64 if sim.spec.get('linked_choices') else 'b'*64]
                return {0: dict(i=0, winner='runner', steps=2, forced_passes=1)}, 0.

            def audit(wire, runtime, workers, results, choices, digests):
                self.assertEqual(json.loads(wire.read_bytes()), seen[-1])
                return [dict(digest=digests[0])]

            with patch('current_replay.drive', drive), patch('current_replay.audit_games', audit), \
                    patch('current_replay.replay', return_value=dict(games=1, complete=1)):
                report = compare(path, path, 'unused', 1, 1, linked_choices=True)
            self.assertEqual(report['changed_games'], 1)
            self.assertEqual(json.loads(path.read_bytes()), workload)
            workload.pop('structured_runs')
            variant = dict(workload, linked_choices=True)
            self.assertEqual(seen, [workload, variant, variant, workload])

    def test_no_retirement_extra_pass_or_same_length_substitution(self):
        for skip in (False, True):
            sim = SimpleNamespace(spec={'forced_passes': skip}, trace=[[0, 1], [2]], digests=['a', 'b'])
            old = [dict(deal=i, winner=s, steps=len(sim.trace[i]) + int(skip), passes=int(skip))
                   for i, s in enumerate(('corp', 'runner'))]
            ends = {i: dict(i=i, steps=r['steps'], winner=r['winner']) for i, r in enumerate(old)}
            if skip:
                for row in ends.values():
                    row['forced_passes'] = 1
            choices = [[0, 1], [2]]
            self.assertEqual(sealed(sim, choices, old, ends), list(ends.values()))
            for edit in (dict(winner=None), dict(steps=1 if skip else 3),
                         dict(winner='runner'), dict(forced_passes=2)):
                with self.subTest(skip=skip, edit=edit), self.assertRaises(ValueError):
                    sealed(sim, choices, old, {**ends, 0: {**ends[0], **edit}})
            for other in ([[1, 0], [2]], [[0], [2]], [[0, 1]], [[0, 1], [2, 1]]):
                with self.assertRaises(ValueError):
                    sealed(sim, other, old, ends)
