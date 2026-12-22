"""E1259. Run with --audit for full history, frozen expansion and referee checks."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import stitch_parents as parents
import stitch_registration as field
import stitch_rule
import grow_registration as grow
import fresh_registration
import reach_registration as prior


class StitchOrigins(unittest.TestCase):
    def test_both_arms_use_the_same_grow_parent(self):
        self.assertEqual((field.ROUNDS, field.MID), (40, 16))
        self.assertEqual(field.SEEDS, {'stitch-a': (1823, 1823), 'stitch-b': (1831, 1831)})
        for slot, job in enumerate(('stitch-a', 'stitch-b')):
            old = 'grow-'+job[-1]
            expected = (old, slot, grow.SEEDS[old][slot], grow.WORKLOADS[f'{old}-{slot}'])
            self.assertEqual(parents.STREAMS[job], expected)
            self.assertEqual(field.TREATMENT[job], 1-slot)
            origin = '.neural/study/grow-b/lane1.pt' if slot else '.neural/grow-a/scratch.pt'
            for lane in parents.LANES:
                self.assertEqual(parents._source(old, lane), origin)
                self.assertEqual(parents._source(job, lane), f'.neural/{job}/scratch.pt')
                args = SimpleNamespace(output=Path(job)/lane, seed=field.SEEDS[job][0])
                record = dict(rate=3e-6, parent=dict(rate=3e-6))
                with patch.object(parents, '_restore') as restore:
                    parents.restore(None, None, None, args, record)
                    with patch.object(stitch_rule, 'rate', return_value=6e-6), self.assertRaises(ValueError):
                        parents.restore(None, None, None, args, record)
                    with patch.dict(record['parent'], rate=6e-6), self.assertRaises(ValueError):
                        parents.restore(None, None, None, args, record)
                    restore.assert_called_once()

    @unittest.skipUnless(Path('.neural/cloud-reach-e1239/origins.json').is_file(), 'Operator origins unavailable')
    def test_grow_origins_and_branch_assignment(self):
        import reach_parents
        manifest = Path('.neural/cloud-reach-e1239/origins.json').read_bytes()
        starts = reach_parents.decode(manifest, reach_parents.PARENTS)
        doc = json.loads(manifest)
        doc['parents'] = {'stitch-a': starts['reach-a']['lane0'], 'stitch-b': starts['reach-b']['lane1']}
        raw = parents.canonical(doc)
        course = stitch_rule.Course(raw, parents.digest(raw))
        for job, seeds in field.SEEDS.items():
            origin = doc['parents'][job]
            for slot, lane in enumerate(parents.LANES):
                record = course.assignment(seeds[slot], lane, field.WORKLOADS[f'{job}-{slot}'])
                self.assertEqual((record['parent'], record['rate']), (origin, 3e-6))
                with self.assertRaises(ValueError):
                    course.assignment(seeds[slot], lane, origin['workload'])
        doc['parents']['stitch-a']['adam_steps'] += 1
        changed = parents.canonical(doc)
        for pin in (parents.PARENTS, parents.digest(changed)):
            with self.assertRaises(ValueError):
                stitch_rule.Course(changed, pin)

    def test_changed_boundary_or_sampler_rejected(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            with patch.object(prior, 'ROUNDS', 241), self.assertRaisesRegex(ValueError, 'E1239'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1259'):
                field.table(generate=True)
            sample.assert_called_once_with(3352, 40, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun for the ordinary rotation')
    def test_full_pool_and_identical_chance_stream_within_each_job(self):
        cards = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(cards), 613)
        doc = json.loads(field.table(generate=True))
        decks = doc['decks']
        physical = [(d['identity'], tuple(sorted(d['cards'].items()))) for d in decks]
        played, rows = set(), []
        for indices in doc['registrations']:
            self.assertEqual(len(indices), 432)
            played.update((physical[c], physical[r]) for c, r in indices[:430])
            pairs = [[decks[c], decks[r]] for c, r in indices]
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, cards)
            rows.append(pairs)
        self.assertEqual((len(rows), len(played)), (40, 17_200))
        self.assertEqual(sha256(json.dumps(rows, separators=(',', ':')).encode()).hexdigest(), field.REGISTRATIONS)
        for job in field.SEEDS:
            rounds = [dict(seed=f'{job}-0/{i}/0', games=432, parallel=128, pairs=pairs)
                      for i, pairs in enumerate(rows)]
            full = json.dumps(dict(rounds=rounds), ensure_ascii=False, separators=(',', ':')).encode()+b'\n'
            self.assertEqual(len(full), field.WORKLOAD_BYTES)
            tiny = [dict(r, games=2, parallel=2, pairs=[r['pairs'][0], r['pairs'][-1]]) for r in rounds[:4]]
            smoke = json.dumps(dict(rounds=tiny)).encode()
            for slot in (0, 1):
                self.assertEqual(sha256(full).hexdigest(), field.WORKLOADS[f'{job}-{slot}'])
                self.assertEqual(sha256(smoke).hexdigest(), field.SMOKE[f'{job}-{slot}'])


def audit():
    """Recheck ordinary pairings against earlier rotations and reproduce the paired verifier."""
    import context_registration as context
    import relay_plan as relay
    import stitch_referee as verifier
    import test_reach_registration as reach
    import test_sustain_registration as sustain
    from span_window import _bind
    from tempfile import TemporaryDirectory

    raw = field.table(generate=True)
    doc = json.loads(raw)
    early = _bind(sustain.early_history, field=field)()
    # The Reach check covers the rotation before E1239 including additional
    # Context games. Check the actual E1239 pairs separately.
    before = SimpleNamespace(START=prior.START, ROUNDS=field.ROUNDS)
    history = _bind(reach.recent_history, field=before)(doc)
    played = sustain.physical(doc)
    last = sustain.physical(json.loads(prior.table()))
    if len(last) != prior.ROUNDS*430 or last & played:
        raise ValueError('Incomplete Reach history or repeated pairing')
    labels = tuple(job+'-0' for job in field.SEEDS)
    expand = _bind(context.expand, LABELS=labels, ROUNDS=field.ROUNDS)
    base, _, files = relay.read_plan(relay.TARGET)
    with TemporaryDirectory(dir=Path('.neural').resolve(), prefix='stitch-check-') as tmp:
        folder = Path(tmp)/'overlay'
        relay.members(relay.TARGET, base, files, overlay=folder)
        final = verifier.stage(folder, files)
        verifier.verify(final)
        for key in (verifier.NATIVE, verifier.PRIVATE+verifier.AUDIT):
            data = verifier.read(folder/key, final[key])
            if data.count(b'stitch-([ab])-0') != 1:
                raise ValueError('Missing paired Stitch seed check')
        expanded = expand(folder, raw, context.records(doc, field.ROUNDS))
    if expanded != dict(table=field.TABLE, registrations=field.REGISTRATIONS,
                        workloads={k: [field.WORKLOAD_BYTES, field.WORKLOADS[k]] for k in labels}):
        raise ValueError('Changed E1259 expansion')
    return dict(early=early, recent=history['recent']+len(last), context=history['additional'],
                stitch=len(played), verifier=verifier.CANDIDATE, expanded=expanded)


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
