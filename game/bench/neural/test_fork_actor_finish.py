"""A receipt from another wave or a partial replay cannot close a comparison."""
from copy import deepcopy
import unittest

import fork_actor_finish as finish


class Finish(unittest.TestCase):
    def test_associate_only_complete_replays_with_their_published_jobs(self):
        devices = [dict(job='traverse-'+name, games=207360, replays=i, archive=name*64)
                   for i, name in enumerate(('a', 'b'))]
        source = dict(games=414720, devices=devices)
        jobs = [dict(d, recovered=d['replays'], updates=480, terminal=True, full_catalog=True)
                for d in devices]
        valid = dict(wave=0, actor=finish.actor.traverse_replay.FIXED[1], complete=True, games=414720, jobs=jobs)
        finish.compare(0, source, valid)
        self.assertRaises(ValueError, finish.compare, 1, source, valid)
        for field, wrong in [('terminal', False), ('updates', 479), ('recovered', 0),
                             ('archive', 'a'*64), ('games', 207359), ('full_catalog', False)]:
            replay = deepcopy(valid)
            replay['jobs'][1][field] = wrong
            self.assertRaises(ValueError, finish.compare, 0, source, replay)


if __name__ == '__main__':
    unittest.main()
