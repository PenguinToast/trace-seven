"""E721. Seal a live comparison of shared and ordinary PPO on two GPUs."""
import argparse
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
import encoder_graph_plan as encoder
from index_replicates import fingerprint
from ordered_curve_plan import PREFIX
import phase_weight_plan as paired
from phase_weight_plan import REFERENCE, REGISTRATIONS, source
from queue_shared import EXE, LIB, LIB_SHA, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import members, read_plan
import shared_epoch
import shared_rule as adapter


TARGET = Path('.neural/cloud-shared-e721')
WORKERS = tuple('queue_shared.py' if name == 'queue_phase.py' else name for name in paired.WORKERS)
FIELD = ENABLED = LABEL = 'shared'
PLAN = '123740193cfa4f0b24a41c7b6616f3e4ec1460bbf760b450f8867dc0a8cb58eb'
LAUNCH = '77f33cd455baddcaf3af6cd1535dc7d860a978275f1476bae1580443b8835751'


def jobs():
    return paired.jobs(sys.modules[__name__])


def encoder_inputs():
    """Recover precisely E631's learner, packer and graph, excluding the replay harness."""
    base, lanes, files = read_plan(encoder.TARGET)
    require(fingerprint([base, lanes, files]) == encoder.PLAN
            and dual_queue.plan(encoder.TARGET)[1] == encoder.LAUNCH, 'Changed E631 package')
    paths = {name: encoder.PREFIX+name for name in (
        'encoder_graph.py', 'encoder_pack.py', 'stream_fixture.py', 'union_reads.py', 'union_pack.py')}
    paths['learning.py'] = PREFIX+'learning.py'
    require(all(files[v] == SCRIPTS[k] for k, v in paths.items())
            and files[LIB.as_posix()] == LIB_SHA, 'Changed encoder sources')
    with TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        keep = {*paths.values(), LIB.as_posix()}
        members(encoder.TARGET, base, files, overlay=Path(tmp), replace=files.keys()-keep)
        return {k: (Path(tmp)/v).read_bytes() for k, v in paths.items()}, (Path(tmp)/LIB).read_bytes()


def overlay(folder):
    fixed, library = encoder_inputs()

    def extend(scripts):
        scripts.update(fixed)
        scripts['native.py'] = shared_epoch.inject(scripts['native.py'])
        scripts['shared_epoch.py'] = Path(shared_epoch.__file__).read_bytes().replace(b'\r\n', b'\n')
        for key, data in scripts.items():
            compile(data, key, 'exec')
            require(digest(data) == SCRIPTS[key], 'Changed shared PPO script '+key)
        return scripts

    # Only add the shared timer at the generic hooks stage. The dispatch
    # belongs to shared_epoch, after trajectory verification and credit.
    mark = '        # Stage only the final, credited batch after all repairs and audits.'
    base, expected = paired.overlay(folder, sys.modules[__name__], intervention=(mark, mark),
                                    binary='.neural/linux-e599/trace7-sim', extend=extend)
    with (folder/LIB).open('xb') as f:
        f.write(library)
    expected[LIB.as_posix()] = LIB_SHA
    return base, expected


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
