"""E556. Two independent late Scratch forks with fixed main-phase actor weights."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
import group_plan as source
from index_replicates import fingerprint
from ordered_curve_plan import PREFIX
import phase_actor as adapter
from queue_phase import EXE, PARENTS, PAST, PAST_SHA, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import members, read_plan
from warm_plan import parent_file, REFERENCE, REGISTRATIONS


TARGET = Path('.neural/cloud-phase-e556')
WORKERS = tuple('queue_phase.py' if name == 'queue_group.py' else name for name in source.WORKERS)
PLAN = '9456d594634b2de1bd4f0954bc06f704b9f8627eacafc9ac520bb6086c6686a8'
LAUNCH = '0feac5a379d88e41ee906942f9ce1d791fb6f4b8b7b8e32381ce693c053ef8b0'


FIELD, ENABLED, LABEL = 'phase_weights', 'phase_weight', 'phase'


def hooks(native, warm, study=None, *, intervention=None):
    """Keep the sealed warm restore and insert one adjustment after adjudication."""
    require(digest(native) == source.SCRIPTS['native.py'] and digest(warm) == source.SCRIPTS['warm_rate.py'],
            'Changed E549 workers')
    study = study or sys.modules[__name__]
    module = study.adapter.__name__
    field = study.FIELD
    text = native.decode()
    if intervention is None:
        intervention = ('        # Stage only the final, credited batch after all repairs and audits.',
                        f'        from {module} import adjust\n'
                        f"        {field} = adjust(sequences, len(results), decisions, warm['{study.ENABLED}'])")
    for old, new in [
        intervention,
        ('dict(warm_rate=warm, effective_entropy=', f'dict(warm_rate=warm, {field}={field}, effective_entropy='),
    ]:
        require(text.count(old) == 1, 'Changed E549 phase hook')
        text = text.replace(old, new)
    shared = warm.decode()
    header = shared[shared.index('from copy import'):shared.index('from span_parents import')]
    body = shared[shared.index('def stage('):shared.index('def inject(')]
    content = (header + f'from {module} import SEEDS, PARENTS, TREATMENT, assignment, require, verify\n'
               + shared[shared.index('\nPROFILE ='):shared.index('SEEDS = ')] + '\n\n'
               + body.rstrip().replace(' entropy ', f' {study.LABEL} ') + '\n')
    scripts = {'native.py': text.encode(), 'warm_rate.py': content.encode(),
               module+'.py': Path(study.adapter.__file__).read_bytes().replace(b'\r\n', b'\n')}
    for name, data in scripts.items():
        compile(data, name, 'exec')
    return scripts


def jobs(study=None):
    study = study or sys.modules[__name__]
    return [study.job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', '40',
                 '--scratch', parent_file(name), '--past', PAST, '--exe', study.EXE]) for name in study.SEEDS]


def overlay(folder, study=None, *, intervention=None, binary='.neural/linux-e552/trace7-sim', extend=None):
    study = study or sys.modules[__name__]
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == source.PLAN and dual_queue.plan(source.TARGET)[1] == source.LAUNCH
            and files[source.EXE] == source.SIM and files[PAST] == PAST_SHA, 'Changed E549 package')
    members(source.TARGET, base, files, overlay=folder)
    expected = files.copy()
    for initial, name in zip(source.SEEDS, study.SEEDS, strict=True):
        old, new = parent_file(initial), parent_file(name)
        require(new not in files and files[old] == study.PARENTS[name] == study.adapter.PARENTS[name]['checkpoint'],
                'Unexpected E475 weights')
        (folder/new).parent.mkdir()
        (folder/old).rename(folder/new)
        expected[new] = expected.pop(old)
    src = folder/PREFIX
    scripts = hooks((src/'native.py').read_bytes(), (src/'warm_rate.py').read_bytes(), study,
                    intervention=intervention)
    if extend is not None:
        scripts = extend(scripts)
    for name, data in scripts.items():
        (src/name).write_bytes(data)
        expected[PREFIX+name] = digest(data)
    data = Path(binary).read_bytes()
    require(study.EXE not in expected and digest(data) == study.SIM, 'Changed paired Linux build')
    (folder/source.EXE).unlink()
    del expected[source.EXE]
    (folder/study.EXE).write_bytes(data)
    expected[study.EXE] = study.SIM
    require(all(expected[PREFIX+k] == v for k, v in study.SCRIPTS.items()), 'Changed paired actor scripts')
    return base, expected


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
