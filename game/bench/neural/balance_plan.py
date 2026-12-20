"""E786. Seal a fresh matched actor balance comparison with early collector handoff."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import balance_rule as adapter
import phase_weight_plan as paired
from queue_balance import EXE, LIB, LIB_SHA, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import members, read_plan
import shared_retry_plan as original
from shared_retry_plan import PREFIX, REFERENCE, REGISTRATIONS, source
from warm_plan import parent_file


TARGET = Path('.neural/cloud-balance-e786')
WORKERS = (*original.WORKERS[:2], 'queue_balance.py', 'early_duplex.py', *original.WORKERS[2:])
FIELD = LABEL = 'balance'
ENABLED = 'balanced'
PLAN = '2e5f6ee2cf6d2c069c1307a8ff22078fbd83e1235ff8f87f079fa28711afa583'
LAUNCH = 'f537042ab98d69a493266ab6f153076af7aa31a875a48262f67caf2504d4b46c'


def jobs():
    return paired.jobs(sys.modules[__name__])


def changed_scripts(src):
    """Apply once on accepted sequences and fingerprint the actual PPO inputs.

    Use the same post-audit digest pass for the two arms. The existing
    worker still counts the full operation in credit time.
    """
    change = """        del prepared, trajectories
        from balance_rule import adjust, check
        raw_digest = behavior.hexdigest()
        receipt = adjust(sequences, warm['balanced'])
        check(receipt, warm['balanced'], len(results), decisions)
        clock_info.update(balance=receipt, baseline_behavior_sha256=raw_digest)
        behavior = hashlib.sha256()
        for seq in sequences:
            behavior.update(len(seq.rows).to_bytes(4, 'little'))
            for data in (*zip(*seq.behavior, strict=True), seq.returns, seq.advantages):
                behavior.update(np.asarray(data, dtype='<f4', order='C'))
        changed = any(receipt[k]['changed'] for k in ('corp', 'runner'))
        if (behavior.hexdigest() != raw_digest) != changed:
            raise ValueError('Unexpected PPO behavior fingerprint')"""
    changes = {
        'warm_rate.py': [('from shared_rule import', 'from balance_rule import')],
        'native.py': [('        del prepared, trajectories', change)],
    }
    scripts = {'balance_rule.py': Path(adapter.__file__).read_bytes().replace(b'\r\n', b'\n')}
    for name, replacements in changes.items():
        raw = (src/name).read_bytes()
        require(digest(raw) == original.SCRIPTS[name], 'Changed E763 source '+name)
        text = raw.decode()
        for old, new in replacements:
            require(text.count(old) == 1, 'Changed intervention in '+name)
            text = text.replace(old, new)
        scripts[name] = text.encode()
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
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed paired learner')
    return base, expected


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
