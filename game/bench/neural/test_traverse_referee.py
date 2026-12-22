"""E1343. Use --audit in operator game/ to exercise both Traverse verifier paths."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from span_window import _bind
import test_summit_referee as prior
import traverse_referee as referee
import traverse_registration as field


# Keep the frozen reference, action generator, schedules of verifier modes,
# invalid-action probe and all open/seal checks identical across courses.
workloads = _bind(prior.workloads, field=field)
audit = _bind(prior.audit, referee=referee, workloads=workloads)


class Referee(unittest.TestCase):
    def test_foreign_verifier_or_extra_source_rejected(self):
        pins = {referee.NATIVE: referee.SCRIPTS['native_audit.py'], referee.PRIVATE+referee.AUDIT: 'a'*64}
        with patch.object(referee, 'reference'), patch.object(referee, 'CANDIDATE',
                referee.identity({referee.AUDIT: 'a'*64})):
            referee.verify(pins)
            for key in (*pins, referee.PRIVATE+'extra'):
                with self.assertRaisesRegex(ValueError, 'Unexpected verifier'):
                    referee.verify(pins | {key: 'b'*64})


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
