"""E1507. Run the untouched third E1503 shuffle and audit its one cap."""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_discovery as study
from span_window import _bind
import turn_limit as limit


FAILURES = {**limit.FAILURES, ('clean',2): (69,'021a72e53af8a65960bcd0686e74bf2492897b46e725b5f77caf5a89e63d2754')}


def evidence(arm, draw, pairs):
    if draw != 2:
        return limit.evidence(arm,draw,pairs)
    deal, pin = FAILURES[arm,draw]
    raw = study.regular(Path('.neural/turn-third-clean-e1507.err')).read_bytes()
    message = 'error: Unfinished game '+pairs[deal]['seed']
    study.require(sha256(raw).hexdigest() == pin and
                  [s for s in raw.splitlines() if s.startswith(b'error:')] == [message.encode()]
                  and not (study.ROOT/arm/f'{draw}.json').exists(), 'Changed third-shuffle failure')
    return deal, pin, message


def third(arm):
    # Same turn sampler, labels and root. No new deals or replacements.
    study.require(study.DRAWS == 3 and arm in study.ARMS, 'Changed field')

    def last(n):
        study.require(n == 3, 'Wrong schedule')
        return (2,)
    _bind(study.run, range=last)(arm, False)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('arm', choices=study.ARMS)
    cli.add_argument('--prefix',action='store_true')
    args = cli.parse_args()
    if args.prefix:
        _bind(limit.run, evidence=evidence)(args.arm,2)
    else:
        third(args.arm)
