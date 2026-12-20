"""E834. Preserve historical deal labels, independent starts and paired controls."""
from dataclasses import replace
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import late_results as late
from scorecard import Deal, FINAL
from test_duplex_evidence import fixture


def panel():
    games = []
    for i in range(144):
        winners = {(a, b): 'corp' for opp in FINAL for pilot in ('net', 'hard')
                   for a, b in ((pilot, opp), (opp, pilot))}
        games.append(Deal(('c', 'r'), ('deck1', 'deck2'), (f'c{i//12}-0', f'r{i%12}-1'), winners))
    return dict(deals='window-a-dev', controls={'hard': 'original'}), games


class LateResults(unittest.TestCase):
    def test_late_minus_early_by_seat_rival_and_age(self):
        old, new = panel(), panel()
        new[1][0].winners['hard', 'net'] = 'runner'
        new[1][1].winners['net', 'past'] = 'runner'
        archived = {'window-a': dict.fromkeys(late.base.PATHS, old)}
        panels = dict.fromkeys(late.base.PATHS, old)
        panels['lane1-40'] = new
        files = {f'lane{i}-workload.json': bytes([i]) for i in range(2)}
        with patch.object(late, 'digest', side_effect=lambda b: late.plan.WORKLOADS[f'late-a-{b[0]}']):
            result = late.comparison(files, panels, name='late-a', archived=archived)
        self.assertTrue(all(r['pp'] == 0 for r in result['direct']))
        arm = result['lanes']['lane1']
        self.assertEqual((arm['control'], arm['seed']), ('window-a-1', 631))
        self.assertTrue(all(r['paired95_pp'] is None for r in arm['contrasts']['16']))
        rows = {(r['seat'], r['opponent']): r for r in arm['contrasts']['40']}
        self.assertEqual(len(rows), 12)
        self.assertAlmostEqual(rows['runner', 'hard']['pp'], 100/144)
        self.assertEqual(rows['runner', 'hard']['gains'], 1)
        self.assertEqual(rows['corp', 'past']['losses'], 1)
        self.assertAlmostEqual(rows['corp', 'transfer']['pp'], -100/432)
        self.assertEqual(rows['corp', 'medium+guarded']['pp'], 0)
        with self.assertRaisesRegex(ValueError, 'chance stream'):
            late.comparison(files, panels, name='late-a', archived=archived)

    def test_reject_changed_settings_decks_and_non_candidate_results(self):
        old = panel()
        for changed in (dict(deals='late-a-dev'), dict(controls={'hard': 'changed'})):
            with self.assertRaisesRegex(ValueError, 'controls or settings'):
                late.paired_rows(old, (dict(old[0], **changed), old[1]))
        for change in ('deck', 'outcome'):
            new = panel()
            if change == 'deck':
                new[1][7].lists = ('deck1', 'other')
            else:
                new[1][7].winners['past', 'hard'] = 'runner'
            with self.assertRaisesRegex(ValueError, 'deal or baseline'):
                late.paired_rows(old, new)

    def test_all_panels_must_reuse_the_same_physical_cache_including_direct(self):
        old = dict(cache={k: k+'-sha' for k in FINAL}, controls={k: k+'-checksum' for k in FINAL})
        new = dict(old, hits=dict.fromkeys(late.base.PATHS, 1008))
        self.assertEqual(late.check_cache(new, old)['total_hits'], 5040)
        for bad in [dict(hits=dict(new['hits'], direct=720)), dict(cache=dict(old['cache'], past='other')),
                    dict(controls=dict(old['controls'], hard='other'))]:
            with self.assertRaisesRegex(ValueError, 'E449 controls'):
                late.check_cache(dict(new, **bad), old)

    def test_rekeyed_controls_require_every_original_row_and_an_honest_cold_count(self):
        from controls import control_checksum
        source, current, files = {}, {}, {}
        before, after = {}, {}

        def encode(rows):
            return b'\n'.join(json.dumps(r).encode() for r in rows)

        for i, rival in enumerate(FINAL):
            a, b = str(i)*64, str(i+4)*64
            pilots = [('hard', rival)] if rival == 'hard' else [('hard', rival), (rival, 'hard')]
            rows = [dict(index=j, corp=c, runner=r, outcome=dict(winner='corp', steps=23+j))
                    for j in range(144) for c, r in pilots]
            for key, controls, cache in ((a, before, source), (b, after, current)):
                controls[rival] = control_checksum(key, rows)
                raw = dict(controls=[r['outcome'] for r in rows], checksum=controls[rival])
                cache[f'dev/{key}.json'] = late.digest(json.dumps(raw, separators=(',', ':')).encode())
            files[f'direct/{rival}.jsonl'] = encode(
                [dict(r, control_key=b, control_reference=after[rival]) for r in rows])

        proof = late.equivalence(files, before, after, source)
        old = dict(cache=source, controls=before)
        hits = dict(dict.fromkeys(late.base.PATHS, 1008), direct=0)
        new = dict(cache=current, controls=after, hits=hits, detail=dict(rekeyed=proof))
        self.assertEqual(late.check_cache(new, old)['total_hits'], 4032)
        for error in (dict(direct=1008), {'lane0-16': 0}):
            with self.assertRaises(ValueError):
                late.check_cache(dict(new, hits=hits | error), old)
        key = 'direct/past.jsonl'
        changed = list(map(json.loads, files[key].splitlines()))
        changed[2]['outcome']['steps'] += 1
        other = control_checksum(changed[0]['control_key'], changed)
        files[key] = encode([dict(r, control_reference=other) for r in changed])
        with self.assertRaisesRegex(ValueError, 'differ from E449'):
            late.equivalence(files, before, dict(after, past=other), source)

    def test_only_the_original_deal_label_is_accepted_in_a_late_folder(self):
        spec = replace(late.protocol(), rounds=4)
        data = fixture()
        files, hashes, queue = (data[k] for k in ('files', 'hashes', 'queue'))
        queue['args'][0] = '.neural/late-a'
        queue['parent'] = hashes['scratch.pt'] = late.plan.PARENTS['late-a']

        def save(key, value):
            files[key] = json.dumps(value).encode()
            hashes[key] = late.digest(files[key])

        for i in range(2):
            key = f'lane{i}-workload.json'
            save(key, json.loads(files[key].replace(b'duplex-a', b'window-a')))
        workload = 'lane0-workload.json'
        labels = {f'late-a-{i}': hashes[f'lane{i}-workload.json'] for i in range(2)}
        save('experiment.json', dict(parent=queue['parent'], initial=queue['parent'], workloads=labels,
                                     seeds=[619, 631], profile='v9-pass', teacher_free=True, simultaneous=True))
        pairs = [r['pairs'] for r in json.loads(files[workload])['rounds']]
        plan = SimpleNamespace(WORKLOADS=labels,
                               REGISTRATIONS=late.digest(json.dumps(pairs, separators=(',', ':')).encode()))
        rounds = late.base.schedule(files[workload], 'late-a-0', plan, spec)
        self.assertEqual(rounds[-1]['seed'], 'window-a-0/3/0')
        identity, settings = bounded.worker(queue, hashes, 'lane0', 619, protocol=spec, workload=workload)
        save('lane0/args.json', settings)
        for i, row in enumerate(rounds):
            stem = f'lane0/{i:04d}'
            save(stem+'.json', row)
            key = stem+'.ready.json'
            marker = json.loads(files[key])
            marker['identity'] = identity
            marker['files'].update({'.json': hashes[stem+'.json'], 'args.json': hashes['lane0/args.json']})
            save(key, marker)
        data.update(rounds=rounds, seed=619, protocol=spec, seeds=late.plan.SEEDS)
        stats, _ = late.base.verify_lane(**data)
        self.assertEqual(stats['games'], 1728)
        with patch.dict(queue, parent='other'), self.assertRaisesRegex(ValueError, 'late conversion'):
            late.base.verify_lane(**data)
        raw = files[workload].replace(b'window-a', b'late-a')
        with patch.dict(labels, {'late-a-0': late.digest(raw)}), self.assertRaisesRegex(ValueError, 'training seed'):
            late.base.schedule(raw, 'late-a-0', plan, spec)


if __name__ == '__main__':
    unittest.main()
