"""Crossed seat isolation and atomic checkpoints for E842."""
from hashlib import sha256
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import specialist_trial as study
from test_paired_actor import sample


def game():
    pair, tapes, moves, stamps = sample()
    for i, tape in enumerate(tapes):
        tape.rotation = (0, study.SEATS[i], bool(i))
    prepared = pair, [], sha256(), study.native._hash_behavior(pair, {}), 5, {}
    sim = SimpleNamespace(trace=moves, digests=stamps)
    audit = dict(streamed=True, checked=[dict(deal=0, digest=stamps[0], winner='corp', steps=8, passes=2)])
    return prepared, [dict(i=0, winner='corp')], tapes, sim, audit


class SpecialistTest(unittest.TestCase):
    def test_both_seats_use_every_accepted_row_once(self):
        args = game()
        groups, proof = study.partition(*args)
        self.assertEqual(proof['rows'], dict(corp=4, runner=2))
        self.assertEqual(proof['decisions'], dict(corp=4, runner=1))
        self.assertEqual(len(set(proof['by_seat'].values())), 2)
        for i, side in enumerate(study.SEATS):
            self.assertIs(groups[side][0], args[0][0][i])

    def test_changed_pilot_or_repaired_row_invalidates_the_pair(self):
        for mode in ('pilot', 'observation', 'winner', 'unverified'):
            with self.subTest(mode=mode):
                data = game()
                if mode == 'pilot':
                    data[2][1].rotation = (0, 'runner', False)
                elif mode == 'observation':
                    data[0][0][0].rows[0][-1] += 1
                elif mode == 'winner':
                    data[4]['checked'][0]['winner'] = 'runner'
                else:
                    data[4]['streamed'] = False
                with self.assertRaises(ValueError):
                    study.partition(*data)

    def test_neither_checkpoint_alone_can_resume(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)/'a'
            folder.mkdir()
            marker = folder/'0000.pair.json'
            members = {}
            for side in study.SEATS:
                path = study.checkpoint(folder, side, 0)
                path.parent.mkdir()
                path.write_bytes(side.encode())
                members[side] = study.digest(path)
            study.publish(marker, dict(iteration=0, checkpoints=members))
            key = study.digest(marker)
            jobs, _ = study.restart(SimpleNamespace(), folder, 0, key)
            self.assertEqual(set(jobs), set(study.SEATS))
            with self.assertRaises(ValueError):
                study.restart(SimpleNamespace(), folder, 0, '0'*64)
            jobs['runner'].resume.write_bytes(b'another generation')
            with self.assertRaises(ValueError):
                study.restart(SimpleNamespace(), folder, 0, key)


if __name__ == '__main__':
    unittest.main()
