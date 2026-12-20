"""E770. Seal a fresh matched mechanics ablation with early collector handoff."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import mechanics_rule as adapter
import phase_weight_plan as paired
from queue_mechanics import EXE, LIB, LIB_SHA, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import members, read_plan
import shared_retry_plan as original
from shared_retry_plan import PREFIX, REFERENCE, REGISTRATIONS, source
from warm_plan import parent_file


TARGET = Path('.neural/cloud-mechanics-e770')
WORKERS = (*original.WORKERS[:2], 'queue_mechanics.py', 'early_duplex.py', *original.WORKERS[2:])
FIELD = ENABLED = LABEL = 'mechanics'
PLAN = '441f73a12cd122132528d9990dddf6db538177020fa69ea4d2f64fae74ceb7d1'
LAUNCH = 'b6d01506ef148cd260bfcbe0c8fdbfa1c1e4441e5b2652b7a9847c5856806b30'


def jobs():
    return paired.jobs(sys.modules[__name__])


def changed_scripts(src):
    """Pass the assigned weight only to PPO. Actor, restart and referee use unmodified arguments."""
    changes = {
        'warm_rate.py': [('from shared_rule import', 'from mechanics_rule import'),
                         ("local.entropy = record['entropy']", "local.entropy = record['entropy']\n"
                          "    require(local.mechanics_weight == .2, 'Changed mechanics baseline')\n"
                          "    local.mechanics_weight = record['mechanics']")],
        'native.py': [('        ppo_args = warm_rate.ppo_args(args, warm)\n', ''),
                      ('ordered = prepare(args, resident, teacher_free,',
                       'ppo_args = warm_rate.ppo_args(args, warm)\n'
                       '        ordered = prepare(ppo_args, resident, teacher_free,'),
                      ('shared=shared, effective_entropy=', 'shared=shared, effective_mechanics=ppo_args.mechanics_weight, effective_entropy=')],
        'encoder_graph.py': [("kwargs['mechanics_weight'] == .2",
                              "kwargs['mechanics_weight'] == self.args.mechanics_weight in (0., .2)")],
        # Keep the head connected even at zero. This advances AdamW for
        # every parameter in both arms and preserves full gradient checks.
        'learning.py': [('elif mechanics_weight:\n            loss = loss + mechanics_weight * effect_loss',
                         'elif following:\n            loss = loss + mechanics_weight * effect_loss')],
    }
    scripts = {'mechanics_rule.py': Path(adapter.__file__).read_bytes().replace(b'\r\n', b'\n')}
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
