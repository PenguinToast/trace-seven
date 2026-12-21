"""E1091. Independently qualify a within-identity Runner intervention.

No evaluation lists or model outputs. Verify all 613 printed cards,
per-identity exposure and each of the four paired training workloads.
Only dry runs, without publishing a plan or acquiring a worker.
"""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import context_registration as original
from context_exposure import exposures
from context_schedule import ROUNDS
from dual_report import require
import placement_registration as preceding
from span_window import _bind


START = preceding.START + preceding.ROUNDS
LABELS = ('identity-a-0', 'identity-b-0')
PINS = {'control': '61985f629e22c5e0e01e2cdf47745599f725e9da7352d887dbd4d0b78435cc61',
        'identity': 'e33e543fd3145b03aa5ad784f855fe0e158452657dfffa116439098dfde1641e'}


def table(arm):
    require(arm in PINS and START == 2232 and ROUNDS == 40, 'Different course')
    name = 'runner_context.ts' if arm == 'identity' else 'diverse_rotation.ts'
    script = original.HERE/'offline'/name
    command = ['bun', '--no-env-file', '--no-install', script, '--start', str(START), '--count', str(ROUNDS)]
    if arm == 'identity':
        command.append('--same-identity')
    raw = subprocess.check_output(command)
    require(raw.endswith(b'\n') and original.digest(raw[:-1]) == PINS[arm], 'Changed registrations')
    return raw


def exposure(row):
    """Preserve counts of stacks by size, including for singletons."""
    return Counter((deck['format'], deck['identity'], title, copies)
                   for _, deck in row[:430] for title, copies in deck['cards'].items())


def compare(before, after):
    for x, y in zip(before, after, strict=True):
        require(exposure(x) == exposure(y), 'Different exposure within an identity')
    a, b = ([d for row in rows for _, d in row[:430]] for rows in (before, after))
    result = {}
    for k in (1, 2, 3):
        left, right = exposures(a, k), exposures(b, k)
        require(sum(left.values()) == sum(right.values()), 'Changed combination count')
        result[k] = dict(before=len(left), after=len(right), gained=len(right.keys()-left.keys()),
                         lost=len(left.keys()-right.keys()), occurrences=sum(right.values()),
                         new_occurrences=sum(v for j,v in right.items() if j not in left))
    return result


def qualify():
    original.build('context')  # Require the default path to reproduce the original E1047 hash.
    data = {arm: table(arm) for arm in PINS}
    rows = {arm: original.records(json.loads(raw), ROUNDS) for arm, raw in data.items()}
    excluded = {original.titles(d) for row in rows['control'] for _, d in row}
    excluded.update(original.titles(d)
                    for run, pin in [('cloud-credit-e991', original.credit.TABLE),
                                     ('cloud-cache-e1027', original.cache.TABLE)]
                    for d in original.training(run, pin)['decks'] if d['side'] == 'runner')
    expansion = _bind(original.expand, LABELS=LABELS)
    with TemporaryDirectory() as temp:
        folder = Path(temp).resolve()/'overlay'
        folder.mkdir()
        original.unpack(Path('.neural/cloud-relay-e859').absolute(), folder)
        cards = {c['id']: c for c in json.loads(original.read(folder/original.BASE/'data/cards.json'))}
        require(len(cards) == 613, 'Changed print pool')
        changes = original.verify(rows['identity'], rows['control'], cards, excluded)
        coverage = compare(rows['control'], rows['identity'])
        schedules = {arm: expansion(folder, raw, rows[arm]) for arm, raw in data.items()}
        return dict(changes=changes, coverage=coverage, schedules=schedules)


if __name__ == '__main__':
    print(json.dumps(qualify(), allow_nan=False))
