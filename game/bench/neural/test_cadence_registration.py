"""E1304. Run with --audit for physical overlap and frozen paired workload checks."""
from inspect import unwrap
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_registration
import cadence_registration as field
import fresh_registration
import reach_registration
import sequence_registration
from span_window import _bind
import stitch_registration
import summit_registration
import unroll_registration
import test_ascent_registration as ascent
import test_reach_registration as reach
import test_stitch_origins as paired
import test_sustain_registration as sustain


def history(doc):
    before = SimpleNamespace(START=reach_registration.START, ROUNDS=field.ROUNDS)
    earlier = _bind(reach.recent_history, field=before)(doc)
    tail = (reach_registration, stitch_registration, ascent_registration,
            sequence_registration, unroll_registration, summit_registration)
    later = _bind(ascent.check_suffix, field=field)(sustain.physical(doc), tail)
    return dict(early=_bind(sustain.early_history, field=field)(),
                recent=earlier['recent']+later, additional=earlier['additional'], distinct=earlier['reach'])


def expansion(raw, doc):
    import cadence_referee as verifier
    import context_registration as context
    import relay_plan as relay
    manifest, _, files = relay.read_plan(relay.TARGET)
    labels = tuple(job+'-0' for job in field.SEEDS)
    expand = _bind(context.expand, LABELS=labels, ROUNDS=field.ROUNDS)
    with TemporaryDirectory(dir=Path('.neural').resolve(), prefix='cadence-check-') as tmp:
        folder = Path(tmp)/'overlay'
        relay.members(relay.TARGET, manifest, files, overlay=folder)
        final = verifier.stage(folder, files)
        verifier.verify(final)
        for key in (verifier.NATIVE, verifier.PRIVATE+verifier.AUDIT):
            data = verifier.read(folder/key, final[key])
            if data.count(b'cadence-([ab])-0') != 1 or b'sequence-([ab])-0' in data:
                raise ValueError('Changed paired referee')
        result = expand(folder, raw, context.records(doc, field.ROUNDS))
    if result != dict(table=field.TABLE, registrations=field.REGISTRATIONS,
                      workloads={k: [field.WORKLOAD_BYTES, field.WORKLOADS[k]] for k in labels}):
        raise ValueError('Wrong workloads')
    return result


class Cadence(unittest.TestCase):
    def test_preserve_every_reserved_round(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            with patch.object(summit_registration, 'ROUNDS', 239), self.assertRaisesRegex(ValueError, 'E1290'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1304'):
                field.table(generate=True)
            sample.assert_called_once_with(3952, 40, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun')
    def test_shared_deals_with_independent_pairs(self):
        self.assertEqual(field.SEEDS, {'cadence-a': (1993, 1993), 'cadence-b': (1997, 1997)})
        self.assertEqual(field.TREATMENT, {'cadence-a': 1, 'cadence-b': 0})
        self.assertEqual((field.MID, field.ROUNDS), (16, 40))
        raw = field.table(generate=True)
        data = json.loads(raw)
        formats = ['standard']*161 + ['open']*269 + ['starter', 'boosted']
        for row in data['registrations']:
            pairs = [(data['decks'][a], data['decks'][b]) for a, b in row]
            self.assertEqual([(c['side'], r['side'], c['format'], r['format']) for c, r in pairs],
                             [('corp', 'runner', f, f) for f in formats])
        # Check the same physical list, pool and smoke workload invariants as E1259.
        check = paired.StitchOrigins.test_full_pool_and_identical_chance_stream_within_each_job
        with patch.object(field, 'table', return_value=raw):
            _bind(unwrap(check), field=field)(self)


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        raw = field.table(generate=True)
        data = json.loads(raw)
        print(json.dumps(dict(history=history(data), expanded=expansion(raw, data))))
    else:
        unittest.main()
