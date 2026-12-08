import json
import unittest

from check_release_notes import check


FIRST = {"id": "first", "title": "First", "changes": ["One"]}
SECOND = {"id": "second", "title": "Second", "changes": ["Two"]}


class ReleaseNotesTests(unittest.TestCase):
    def test_bad_push_does_not_reset_the_baseline_or_block_a_repair(self):
        first = json.dumps([FIRST])
        both = json.dumps([FIRST, SECOND])
        for invalid in ([SECOND], [SECOND, FIRST], [FIRST, dict(SECOND, changes=["Edited"])],
                        [FIRST, SECOND, FIRST], [FIRST, dict(SECOND, id="")]):
            with self.subTest(invalid=invalid):
                bad = json.dumps(invalid)
                history = [first, both, bad]
                with self.assertRaises(ValueError):
                    check(bad, history)
                check(both, history)

    def test_an_entry_added_after_a_repair_is_also_protected(self):
        first = json.dumps([FIRST])
        both = json.dumps([FIRST, SECOND])
        history = [first, b"broken json", first]
        check(both, history)
        with self.assertRaisesRegex(ValueError, "second"):
            check(first, history + [both])
