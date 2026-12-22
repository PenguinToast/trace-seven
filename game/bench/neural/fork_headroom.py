"""E1406. Restart the interrupted paired device with more rollout headroom.

A separate launch entrypoint for the frozen worker directory. Leave the
learner, its validation, all archived sources and the total budget intact.
"""
import json
import os
from pathlib import Path
import sys

from checkpoint_window import require
import duplex_worker
import queue_fork


def run(args):
    root = Path('.neural/traverse-a')
    window = root/'window.json'
    job = json.loads(Path('jobs.json').read_bytes())['jobs'][0]
    plan = queue_fork.build(0)
    require(job['name'] == root.name and job['args'][1] == str(root)
            and job['args'][-1] == plan.EXE and window.is_file()
            and queue_fork.base.queue.digest(window) == os.environ['TRACE7_WINDOW_SHA256']
            and json.loads(window.read_bytes())['count'] == 74,
            'Expected the authenticated restart of the first paired device')
    child = len(args) == 2 and args[1] in ('0', '1')
    if child:
        details = json.loads((Path(args[0])/'run.json').read_bytes())
        require(details['starts'] == [37, 37] and details['rounds'] == 240
                and not details['smoke'] and not details['serial'], 'Changed restart schedule')
    else:
        require(args == job['args'], 'Wrong planning arguments')
    require((duplex_worker.ACTOR, duplex_worker.LEARNER) == (.26, .66), 'Changed source budgets')
    duplex_worker.ACTOR, duplex_worker.LEARNER = .34, .58
    # The queue passes its entrypoint to the two isolated children. Apply
    # the same allocation in each. Keep both normal prefix and clock checks.
    queue_fork.__file__ = __file__
    print('E1406 rollout .34 learner .58', file=sys.stderr, flush=True)
    queue_fork.dispatch(args)


if __name__ == '__main__':
    run(sys.argv[1:])
