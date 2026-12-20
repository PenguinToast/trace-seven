"""E803. Compose menu cost credit and a matched readback comparison on E763."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import menu_cost_rule as adapter
import phase_weight_plan as paired
from queue_menu_cost import (CROSSOVER, EXE, LIB, LIB_SHA, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM,
                             TREATMENT, WORKLOADS, job)
from segment_plan import members, read_plan
import shared_retry_plan as original
from shared_retry_plan import PREFIX, REFERENCE, REGISTRATIONS, source
from warm_plan import parent_file


TARGET = Path('.neural/cloud-cost-e803')
WORKERS = (*original.WORKERS[:2], 'queue_menu_cost.py', 'early_duplex.py', 'readback_crossover.py',
           *original.WORKERS[2:])
FIELD = LABEL = 'cost'
ENABLED = 'regularized'
PLAN = 'eefc720791216b33abe7717cd6b1fdec5913b968a5912213e534ef780ba4323e'
LAUNCH = '1000582d598ec08bef1f5200e4674b0fe189dd5ca44597dd187f46ebc6f57abf'


def jobs():
    return paired.jobs(sys.modules[__name__])


def native_script(native, arena):
    """Credit only final accepted tapes. Fingerprint all actual PPO inputs in both arms."""
    change = """        from menu_cost_rule import adjust, check
        receipt = adjust(sequences, trajectories, sim, warm['regularized'])
        del prepared, trajectories
        check(receipt, warm['regularized'], len(results), decisions)
        clock_info.update(cost=receipt, baseline_behavior_sha256=readback_behavior)
        behavior = hashlib.sha256()
        for seq in sequences:
            behavior.update(len(seq.rows).to_bytes(4, 'little'))
            for data in (*zip(*seq.behavior, strict=True), seq.returns, seq.advantages):
                behavior.update(np.asarray(data, dtype='<f4', order='C'))
        changed = any(receipt[k]['changed'] or receipt[k]['returns_changed'] for k in ('corp', 'runner'))
        if (behavior.hexdigest() != readback_behavior) != changed:
            raise ValueError('Unexpected menu cost behavior fingerprint')"""
    worker = CROSSOVER.inject(native, arena, edits=(('        del prepared, trajectories', change),))
    # Capture cross-seat chronology for both primary and TS replacement games.
    # This only records ordered prompts. No other seat's data enters the policy.
    option = b'record_order=paired_actor is not None,'
    require(worker.count(option) == 2, 'Changed primary or repair actor')
    return worker.replace(option, b'record_order=True,')


def changed_scripts(src):
    warm = (src/'warm_rate.py').read_bytes()
    require(digest(warm) == original.SCRIPTS['warm_rate.py']
            and warm.count(b'from shared_rule import') == 1, 'Changed E763 restore')
    scripts = {
        'menu_cost_rule.py': Path(adapter.__file__).read_bytes().replace(b'\r\n', b'\n'),
        'warm_rate.py': warm.replace(b'from shared_rule import', b'from menu_cost_rule import'),
        'native.py': native_script((src/'native.py').read_bytes(), (src/'arena.py').read_bytes()),
    }
    for name, data in scripts.items():
        compile(data, name, 'exec')
    return scripts


def overlay(folder):
    base, lanes, files = read_plan(original.TARGET)
    require(fingerprint([base, lanes, files]) == original.PLAN
            and dual_queue.plan(original.TARGET)[1] == original.LAUNCH
            and files[LIB.as_posix()] == LIB_SHA and files[EXE] == SIM, 'Changed E763 package')
    members(original.TARGET, base, files, overlay=folder)
    expected = files.copy()
    for initial, name in zip(original.SEEDS, SEEDS, strict=True):
        old, new = parent_file(initial), parent_file(name)
        require(new not in files and files[old] == PARENTS[name] == adapter.PARENTS[name]['checkpoint'],
                'Unexpected E475 weights')
        (folder/new).parent.mkdir()
        (folder/old).rename(folder/new)
        expected[new] = expected.pop(old)
    for name, data in changed_scripts(folder/PREFIX).items():
        (folder/PREFIX/name).write_bytes(data)
        expected[PREFIX+name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed menu cost learner')
    return base, expected


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
