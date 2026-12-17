"""The exchange arm must keep its training lineage and matched deal schedule."""
from contextlib import redirect_stdout
from copy import deepcopy
from io import StringIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from native_exchange import check, read, run


def schedules():
    def deck(side, i, pool):
        return dict(name=f'{side}-{i}', side=side, format=pool, identity=f'{side}-id-{i}',
                    cards={f'{side}-{i}': 1, f'{side}-common': 2})

    pools = ('standard', 'open', 'open', 'open', 'starter', 'boosted')
    original = [dict(seed=f'deals/{r}/0', games=len(pools), parallel=2,
                     pairs=[[deck(s, i, pool) for s in ('corp', 'runner')] for i, pool in enumerate(pools)])
                for r in range(2)]
    exchanged = deepcopy(original)
    for r, row in enumerate(exchanged):
        for seat in range(2):
            n = 2 if seat == r else 3
            for i in range(1, n + 1):
                row['pairs'][i][seat]['cards'] = original[r]['pairs'][i % n + 1][seat]['cards'].copy()
    return original, exchanged


class NativeExchangeTests(unittest.TestCase):
    def test_preserve_each_deal_and_require_a_change_for_both_seats_in_each_round(self):
        old, new = schedules()
        self.assertEqual(check(old, new), [[2, 3], [3, 2]])
        for key, value in [('seed', 'other'), ('games', 99), ('parallel', 1)]:
            self.assertRaises(ValueError, check, old, [new[0], dict(new[1], **{key: value})])
        self.assertRaises(ValueError, check, old, new[:1])
        self.assertRaises(ValueError, check, old, [new[0], dict(new[1], pairs=new[1]['pairs'][:-1])])
        for key, value in [('side', 'corp'), ('format', 'standard'), ('identity', 'other'), ('name', 'changed')]:
            bad = deepcopy(new)
            bad[0]['pairs'][1][1][key] = value
            self.assertRaises(ValueError, check, old, bad)
        for a, b in zip(old[1]['pairs'], new[1]['pairs']):
            b[0] = a[0]
        self.assertRaises(ValueError, check, old, new)

    def test_reject_balanced_edits_to_protected_lists_or_playset_sizes(self):
        old, new = schedules()
        for i in (0, 4, 5):
            bad = deepcopy(new)
            a, b = bad[0]['pairs'][i][1], bad[0]['pairs'][1][1]
            a['cards'], b['cards'] = b['cards'], a['cards']
            self.assertRaises(ValueError, check, old, bad)
        # The counts per deck still match, but the two playset sizes traded places.
        bad = deepcopy(new)
        d = bad[1]['pairs'][1][0]
        d['cards'] = dict(reversed(d['cards'].items()))
        self.assertRaisesRegex(ValueError, 'per-slot', check, old, bad)
        # Same round totals, but one copy migrated between physical slots.
        new[0]['pairs'][1][0]['cards']['corp-common'] += 1
        new[0]['pairs'][2][0]['cards']['corp-common'] -= 1
        self.assertRaises(ValueError, check, old, new)

    def test_card_counts_cannot_net_across_rounds(self):
        old, new = schedules()
        a, b = new[0]['pairs'][1][0], new[1]['pairs'][2][0]
        a['cards'], b['cards'] = b['cards'], a['cards']
        self.assertRaises(ValueError, check, old, new)

    def test_preparation_rejects_mixed_ancestry_and_pins_the_exchanged_workload(self):
        import native
        import torch
        from panel import digest

        old, new = schedules()
        spec = dict(version=2, profile='manual-compact-6-pass', cardIds=['hedge_fund'],
                    dimensions=dict(state=48, board=32, actions=36))
        model = native.Policy(spec, width=8, depth=1)
        with TemporaryDirectory() as tmp, patch.dict(os.environ), patch.object(sys, 'path', sys.path.copy()), \
                patch.object(torch, 'set_num_threads'), patch.object(native, 'manual_schema', return_value=spec), \
                patch.object(native, 'run') as train, redirect_stdout(StringIO()):
            base = Path(tmp)
            args = SimpleNamespace(driver=Path(__file__).resolve().parent, name='swap', lane='scratch',
                                   baseline=base, output=base/'exchange', prepare_only=True)
            source = base/'original.pt'
            source.write_bytes(b'untouched source')
            frozen = dict(scratch=digest(source))
            workload = base/'workload.json'
            workload.write_bytes(json.dumps(dict(rounds=old)).encode())
            settings = dict(smoke=False, packed_rollout=True, run_history=True, seed='deals', deals='dev',
                            iterations=2, slots=2, runtime='node', scratch=str(source))
            plan = dict(arm='v6-pass', arguments=settings, frozen=frozen, workload=digest(workload))
            (base/'experiment.json').write_text(json.dumps(plan))
            payload = json.dumps(dict(rounds=new)).encode()

            def save(teacher_free, parent):
                torch.save(dict(schema=spec, config=model.config, model=model.state_dict(),
                                catalog_hash=model.catalog_hash,
                                metadata=dict(teacher_free=teacher_free, transfer_from=parent)), base/'scratch.pt')

            with patch('native_exchange.subprocess.check_output', return_value=payload) as generate:
                with patch.object(args, 'driver', base):
                    self.assertRaisesRegex(ValueError, 'different experiment', run, args)
                for teacher_free, parent in [(False, frozen['scratch']), (True, 'wrong')]:
                    save(teacher_free, parent)
                    self.assertRaisesRegex(ValueError, 'ancestry', run, args)
                generate.assert_not_called()
                self.assertFalse(args.output.exists())
                save(True, frozen['scratch'])
                run(args)
                generate.assert_called_once()
            train.assert_not_called()
            pins = read(args.output/'exchange.json')
            self.assertEqual(pins['changed'], [[2, 3], [3, 2]])
            self.assertEqual(pins['checkpoint'], digest(base/'scratch.pt'))
            self.assertEqual(pins['baseline_workload'], digest(workload))
            self.assertEqual(pins['workload'], digest(args.output/'workload.json'))
            self.assertEqual(pins['generator']['exchange.ts'], digest(args.driver/'exchange.ts'))
            self.assertEqual((args.output/'workload.json').read_bytes(), payload)
