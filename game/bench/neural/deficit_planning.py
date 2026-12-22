"""E1444. Does extra self-play help more on historically weak registrations?

Run deficit_planning.py on the operator in the E1433 CPU environment.
Check all three historical studies. Use only matched arms for growth.
"""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import deficit_transfer as transfer
from span_window import _bind
import turn_blocks_score as blocks
import turn_parts_score as parts


E1399 = 'dc4ba2b58a0d46c25c1f632fe13b960288de9e8e088e4dcea18961141fb1305e'
E1419 = '0e2184f57d637cb2b58cbdfffc76653dc7f74af7ef173b14c7af46283acf0bd1'


def archived_parts():
    """Check the storage helper as it was at E1419, without executing Git content."""
    here = Path(__file__).resolve().parent
    obj = '54f309951fc94fd0b290d2d73dd9448e614f7e2c:game/bench/neural/peer_follow.py'
    old = subprocess.check_output(['git', 'cat-file', 'blob', obj], cwd=here).replace(b'\r\n', b'\n')
    pin = sha256(old).hexdigest()
    require(pin == 'fb041c13daa352b54d2034003abf149a9c63b731fcce2f4137f0a82e298c3470',
            'Changed E1419 storage helper')

    def identity(origin):
        spec = parts.study.identity(origin)
        spec['code']['peer_follow.py'] = pin
        return spec

    driver = SimpleNamespace(**(vars(parts.study) | dict(identity=identity)))
    return _bind(parts.collect, study=driver)


def field(reader, pin):
    """Keep the paired rows behind a reproduced publication, in E1358 order."""
    captured = []

    def save(wins, keys):
        transfer.design(sorted(keys))
        captured.append(wins[sorted(range(len(keys)), key=keys.__getitem__)])
        return reader.analyze(wins, keys)

    collect = archived_parts() if reader is parts else reader.collect
    result = _bind(collect, analyze=save)(False)
    raw = json.dumps(result, sort_keys=True, allow_nan=False).encode()
    require(len(captured) == 1 and sha256(raw).hexdigest() == pin, 'Changed attribution study')
    return captured[0]


def contrasts(first, second):
    require(first.shape == (144, 4, 3, 10) and second.shape == (144, 4, 3, 8)
            and np.isin(first, [0, 1]).all() and np.isin(second, [0, 1]).all()
            and tuple(parts.study.FIELD) == tuple(blocks.b.FIELD) == ('medium', 'guarded', 'hard')
            and tuple(parts.study.ORIGINS) == tuple(blocks.b.ORIGINS) == ('a0', 'a1', 'b0', 'b1')
            and blocks.b.ARMS[:2] == ('early', 'late'), 'Different schedules')
    result = {}
    for group, rivals in [('field', [0, 1]), ('hard', [2])]:
        a = np.take(first, rivals, axis=2).mean((1, 2))
        b = np.take(second, rivals, axis=2).mean((1, 2))
        turns, phases = blocks.effects(a), parts.effects(b)
        start, end = (a[:, 0]+b[:, 0])/2, (a[:, 1]+b[:, -1])/2
        require(np.allclose(end-start, (turns['growth']+phases['growth'])/2), 'Unpaired games')
        scores = dict(start=start, end=end, growth=end-start,
                      **{'blocks_'+k: v for k, v in turns.items()},
                      **{'parts_'+k: v for k, v in phases.items()})
        result.update({group+'_'+k: 100*v for k, v in scores.items()})
    return result


def report():
    trials = contrasts(field(blocks, E1399), field(parts, E1419))
    inputs, weights = transfer.prepare()
    scores = inputs['runner'][0]
    return dict(sources=[transfer.E1358, E1399, E1419], means={k: v.mean() for k, v in trials.items()},
                slopes={k: transfer.slopes(x, trials, weights) for k, x in scores.items()})


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
