"""E1078 graph routing, linked messages and whole-frame overflow checks."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_inbox as inbox


class Inbox(unittest.TestCase):
    def test_router_and_descriptor_decoder(self):
        with tempfile.TemporaryDirectory() as folder:
            exe = inbox.build(folder, tests=True)
            subprocess.run([exe, '--test-threads=1'], cwd=folder, check=True)

    def test_overflow_at_one_extra_token_falls_back_as_a_unit(self):
        # 65 actors in the compact 96x160 shape, capacity 3840.
        data = inbox.demand(65, 160, 32, 7000, 3840, 9, 20)
        self.assertEqual(data['dense'], 15360)
        self.assertEqual(data['div4_slots'], 3840)
        self.assertEqual(data['div4_reuse'], 3160)
        self.assertEqual(data['div4_uncached_slots'], 15360)
        self.assertEqual(data['div4_plan_bytes'], 3840*12)
        data = inbox.demand(65, 160, 32, 7000, 3841, 9, 20)
        self.assertEqual(data['div4_slots'], 15360)
        self.assertEqual(data['div4_reuse'], 0)
        self.assertEqual(data['div4_plan_bytes'], 0)
        self.assertEqual(data['div2_slots'], 7680)

    def test_stateless_padding_has_a_real_zero_slot(self):
        full = inbox.demand(65, 160, 32, 7000, 3840, 9, 20, within=True)
        fit = inbox.demand(65, 160, 32, 7000, 3839, 9, 20, within=True)
        self.assertEqual(full['div4_slots'], 15360)
        self.assertEqual(fit['div4_slots'], 3840)

    def test_larger_menu_routes_to_large_shape_and_no_savings_on_fallback(self):
        self.assertEqual(inbox.demand(65, 160, 33, 7000, 3500, 1, 1)['dense'], 128*192)
        for shape in ((32, 150, 32), (384, 193, 64), (384, 161, 65)):
            data = inbox.demand(*shape, 3000, 100, 1, 1)
            self.assertEqual(data['calls'], 1)
            self.assertEqual(data['eligible'], 0)
            self.assertEqual(data['dense'], 0)


if __name__ == '__main__':
    unittest.main()
