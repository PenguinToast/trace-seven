"""E991. Only the CPU scorer and frozen Past come from E859."""
from contextlib import chdir
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
import credit_live_plan
import credit_results
import credit_rule
import relay_reference


class CreditField(unittest.TestCase):
    def test_private_field_reuses_scorer_but_never_its_controls(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(chdir(root))
        Path('.neural').mkdir()
        with patch.object(relay_reference, 'reference', return_value='frozen') as verify:
            field = panels.study(credit=True)
            self.assertEqual(field.reference(stage=True), 'frozen')
            verify.assert_called_once_with()
            self.assertEqual(field.root, Path('.neural/credit-field-e991'))
            self.assertEqual(list(field.root.iterdir()), [])
            self.assertEqual(field.source, relay_reference.FIELD)
            self.assertEqual((field.plan, field.results, field.rule, field.receipt),
                             (credit_live_plan, credit_results, credit_rule, 'credit.verified.json'))
            with self.assertRaises(FileExistsError):
                field.reference(stage=True)
            self.assertEqual(field.reference(), 'frozen')
        for name in ('credit-a', 'credit-b'):
            parent = field.root/name
            cmd = panels.command(parent/'lane0-0', Path('player.pt'), name, parent/'controls', field=field)
            self.assertEqual(cmd[cmd.index('--deals')+1], name+'-dev')
            self.assertEqual(cmd[cmd.index('--control-cache')+1], str((parent/'controls').resolve()))
            self.assertEqual(cmd[cmd.index('--past')+1], str((field.source/field.plan.PAST).resolve()))
            self.assertEqual(cmd[cmd.index('--games')+1], '144')
            cache = parent/'controls'
            cache.mkdir(parents=True)
            (cache/'stale.json').write_text('{}')
            with self.assertRaisesRegex(ValueError, 'cold development'):
                panels.grid(name, {}, 'frozen', True, field)

    def test_follow_waits_for_its_own_two_device_receipts(self):
        field = panels.study(credit=True)
        for prior in ({'relay': True}, {'stride': True}):
            with self.assertRaises(ValueError):
                panels.study(**prior, credit=True)
            old = panels.study(**prior)
            stream = [f'{name} completed 2 480 abc 5' for name in old.rule.SEEDS]
            stream.extend(['credit-a backed up 1 242 abc 6', 'credit-b backed up 1 239 def 7'])
            self.assertFalse(panels.ready(stream, 120, field.rule.SEEDS))
            stream.append('credit-b backed up 2 240 ghi 8')
            self.assertTrue(panels.ready(stream, 120, field.rule.SEEDS))
            self.assertFalse(panels.ready(stream, 240, field.rule.SEEDS))

    def test_only_pinned_parents_can_be_scored_before_launch(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(chdir(root))
        field = panels.study(credit=True)
        attempt = field.plan.TARGET/('attempt-'+'1'*32)
        attempt.mkdir(parents=True)
        field.root.mkdir()
        with (patch.object(panels, 'run', return_value={'parents': 4}) as run,
              patch('time.sleep', side_effect=TimeoutError), self.assertRaises(TimeoutError)):
            panels.follow(attempt, field)
        run.assert_called_once_with(attempt, 0, True, field)
        self.assertTrue((field.root/'through-0.json').is_file())
        self.assertFalse((field.root/'through-120.json').exists())

    def test_reject_mutated_scorer_or_wrong_deal_stream(self):
        with patch.object(credit_live_plan, 'REFERENCE', '0'*64), self.assertRaises(ValueError):
            panels.study(credit=True)
        with patch.object(credit_rule, 'SEEDS', panels.study(stride=True).rule.SEEDS), self.assertRaises(ValueError):
            panels.study(credit=True)


if __name__ == '__main__':
    unittest.main()
