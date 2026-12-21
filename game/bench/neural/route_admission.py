"""E1174. Check the isolated E1158 evidence before admitting a routing worker."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
from dual_report import require
import routed_handoff as trial


def qualify(records):
    pin = dict(payload=trial.PIN, source=trial.SHARED)
    require(set(records) == {'started', 'observed', 'summary'} and records['started'] == pin
            and set(records['observed']) == {'payload', 'source', 'results'}
            and all(records['observed'][k] == v for k, v in pin.items()), 'Unexpected comparison package')
    results = records['observed']['results']
    require(set(results) == set(trial.SCHEDULE), 'Missing one or both GPU trials')
    # Reconstruct the worker schema before accepting its summary.
    wire = json.dumps(results, allow_nan=False).encode()+b'\n'
    stats = trial.summary(trial.response(wire))
    require(records['summary'] == stats and all(s['qualified'] and s['warm'] and s['time_saved'] > 0
                                                for s in stats.values()), 'Incomplete or slower routed trial')
    return stats


def admission():
    trial.bundle()  # Recheck the actual primary, router and both deal schedules.
    folder = trial.DIR.absolute()
    require(folder.resolve(strict=True) == folder, 'Unexpected trial path')
    return qualify({name: json.loads(regular(folder/(name+'.json')).read_bytes())
                    for name in ('started', 'observed', 'summary')})


if __name__ == '__main__':
    print(json.dumps(admission(), allow_nan=False))
