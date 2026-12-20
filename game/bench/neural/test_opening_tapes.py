"""Opening tapes for self-play updates must exclude lessons and stay bound to the receipt."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_tapes as tapes


def pair(fmt, scripted=False):
    return [dict(side=seat, format=fmt, **({'plan': 1} if scripted else {}))
            for seat in ('corp', 'runner')]


class OpeningTapes(unittest.TestCase):
    def test_exclude_both_kinds_of_lessons_by_deal_not_position(self):
        self.assertEqual(tapes.ordinary_ids([pair('starter', True), pair('standard'),
                                            pair('boosted', True), pair('open')]), (1, 3))
        for bad in (pair('open', True), pair('starter'), pair('unknown', True),
                    pair('open')[::-1], [pair('standard')[0], pair('starter', True)[1]]):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                tapes.ordinary_ids([bad])

    def test_marker_pins_ordered_inputs_actions_and_referee_evidence(self):
        name = 'span-a'
        workload = tapes.span_plan.WORKLOADS[name+'-0']
        identity = dict(initial=tapes.span_plan.PARENTS[name], workload=workload,
                        args=['--bf16', '--cuda-graphs'])
        warm = tapes.span_rate.assignment(tapes.span_plan.SEEDS[name][0], 'lane0', workload)
        parts = {'.choices.json': b'[[0]]', '.audit.json': b'{}', '.json': b'{}'}
        marker = dict(identity=identity, files={k: tapes.digest(v) for k, v in parts.items()},
                      log=[{}, {}, dict(iteration=0), dict(warm_rate=warm)])
        raw = json.dumps(marker).encode()
        parts['.ready.json'] = raw
        with patch.dict(tapes.MARKERS, {('a', 0): tapes.digest(raw)}):
            for key in marker['files']:
                with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'Changed accepted evidence'):
                    tapes.verify('a', 0, parts | {key: parts[key]+b' '})
            # Editing the marker to match the modified action tape does not repair trust.
            parts['.choices.json'] = b'[[1]]'
            marker['files']['.choices.json'] = tapes.digest(parts['.choices.json'])
            parts['.ready.json'] = json.dumps(marker).encode()
            with self.assertRaisesRegex(ValueError, 'Wrong opening receipt'):
                tapes.verify('a', 0, parts)


if __name__ == '__main__':
    unittest.main()
