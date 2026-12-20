"""E712. Continue A0 and B1 on four independent, audited E542-style streams."""
from contextlib import contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_span as span
from queue_span import MID, PAST, PAST_SHA, ROUNDS
import span_window


SEEDS = {'range-a': (1061, 1063), 'range-b': (1069, 1087)}
PARENTS = {
    'range-a': '8533ea2967016bb57c882dcc6e0c3a7974a1107055d17a4be16efa38044d1a39',
    'range-b': 'bdf2a3042088c085bd7b4028e96f96b9c5768d740571ebb9307e592b95439e36',
}
EXE = '.neural/progress-e599'
SIM = 'a26e6fdaa47acd99048f11a357eb47feb1f12327013eef97a1bfa9a88eda4ac9'
SCRIPTS = span.warm.SCRIPTS | {
    'warm_rate.py': '45418727206f84b7387f69abdceca1ee78fb3a288c804a30cc305af58728f6bd',
    'range_parents.py': '900ca0cf4787cc2b9a740b7d2e1cda634bc48d3b5538075318331a33cb81ece6',
}
WORKLOADS = {
    'range-a-0': '48e27db7b381f5ecf4295af97a353e9d6023bd2d0df42fb090484e669c602bbf',
    'range-a-1': 'ecadd892be183976fddc8e95dcbb5d0db72a8d6c50a30c6c0e405823209f7785',
    'range-b-0': 'ef8247ba9994f65fa66987f9d2adf5f067587d0d2dc7bef6dcd2cd7e99f4fa39',
    'range-b-1': 'dba7928d931ded9528c613dfda2fb5cf5329e697a2b94a69aabc1951c56c75e4',
}


def job(argv):
    with patch.multiple(span, SEEDS=SEEDS, EXE=EXE):
        return span.job(argv)


@contextmanager
def worker():
    # E542 starts this same script for each learner child. Scope all
    # assignments and the sparse snapshot namespace in both entry points.
    with (patch.multiple(span, __file__=__file__, SEEDS=SEEDS, EXE=EXE, SIM=SIM,
                         PARENTS=PARENTS, SCRIPTS=SCRIPTS, WORKLOADS=WORKLOADS),
          patch.object(span_window, 'NAMES', tuple(SEEDS))):
        yield


def child(folder, slot):
    with worker():
        return span.child(folder, slot)


def main(argv):
    with worker():
        return span.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
