"""E849. Use the E844 streaming worker with independent E712 starts and descriptor staging."""
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from descriptor_gate import Crossover
import queue_stream as stream
from queue_stream import EXE, ROUNDS, SIM, queue, warm


SEEDS = {'frontier-a': (1327, 1361), 'frontier-b': (1367, 1373)}
PARENTS = {
    'frontier-a': 'a609ac88d767cf95ff25d4c21cdcba2d8f3453ea2658567b8dad9334c642231b',
    'frontier-b': '58d86da19abb777b0dadcb580ad2d530ed5dbdd8ebb6ebf9cc43f74a86fcc774',
}
WORKLOADS = {
    'frontier-a-0': '0b36893efacae8065c8d72156195aca3a3b2143865932d60358543ffdfd2a92d',
    'frontier-a-1': '36fb05fa785fe579bc7a7a2968a2892c93ff7130380bb653fadbff2a741e6e7e',
    'frontier-b-0': '5b7dff044f414dd172f46155cadd1492106665cc9a3e0c30179e389ed7a4c1dd',
    'frontier-b-1': 'fae151a90aa159c161f82069ebe348144bac5bd1bc05a470a4066e1a303b6cca',
}
CROSSOVER = Crossover(tuple(SEEDS))
SCRIPTS = stream.SCRIPTS | {
    'frontier_parents.py': '71bd95c64e6dc83a6e1da6488e2366849ab87f0e62572b63e47bf0b311da1e83',
    'frontier_rule.py': '3d3c1e751d88fca48cac391e28e5d5c1895f37fef4075e4bc555b07ae64561a5',
    'stream_rule.py': 'e5846c6a41dfd03a79419e9f9f84eb25672752fe2eaa1e99b631c8aafd60fc01',
    'warm_rate.py': '9f0d80e25fc9db4f6110a2ca8f8337bff505be1fb3ab9c212cdc021315a9e8db',
    'arena.py': 'f464ee674d59440117f818514754db3c6b1be5ca8778f306a9ee2004f29d40d4',
    'descriptor_carry.py': 'f4b85eebee36fd5df5972920317dcb0b295d8e7e9ff44ea31d4e7bd7ddeae535',
}


def job(argv):
    with patch.object(stream, 'SEEDS', SEEDS):
        return stream.job(argv)


def main(argv):
    # Scope the entry point as well as the settings. Restored children
    # must re-enter this module and validate the new workload and gate.
    with patch.multiple(stream, __file__=__file__, SEEDS=SEEDS, PARENTS=PARENTS,
                        WORKLOADS=WORKLOADS, SCRIPTS=SCRIPTS, CROSSOVER=CROSSOVER):
        if len(argv) == 2 and argv[1] in ('0', '1'):
            folder, slot = Path(argv[0]), int(argv[1])
            with stream.worker(), CROSSOVER.install(folder, slot, queue, streamed=True):
                return warm.child(folder, slot)
        return stream.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
