"""E1188. Rehearse the worker from an isolated, independently staged tree.

Use the CPU operator from game/. Nothing here contacts or claims a GPU.
"""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import response_plan as plan
from response_plan import ACTIVE, require, canonical, digest
import response_trial as trial
from encoder_live import LIBRARIES


MODULES = """arena benchmark_prefill collect controls encoder_graph encoder_live encoder_pack
hazard inference lagged_actors lagged_credit learning milestones model native native_audit native_forward
native_resume opportunities pack_bench paired_actor ppo_bench ppo_graph progress ready resident
response_plan response_smoke response_trial response_worker rollout_bench specialist_smoke specialist_trial
stream_fixture train union_reads wire workers""".split()


def stage(root, *, smoke):
    spec = plan.generate(root)
    require(digest(canonical(spec)) == trial.STUDY, 'Changed sealed schedule')
    source = root/'source'
    for name in MODULES:
        script = (HERE/(name+'.py')).read_bytes().replace(b'\r\n', b'\n')
        compile(script, name+'.py', 'exec')
        (source/'bench/neural'/(name+'.py')).write_bytes(script)
    inputs = [(HERE.parent/'rust/target/release/trace7-sim.exe', trial.WINDOWS),
              (Path('.neural/encoder-e627/union_pack.dll'), LIBRARIES['nt'])] if smoke else [
              (Path('.neural/linux-e1147/trace7-sim'), trial.LINUX),
              (Path('.neural/encoder-e627/libunion_pack.so'), LIBRARIES['posix'])]
    for file, pin in inputs:
        data = file.read_bytes()
        require(digest(data) == pin, 'Unexpected actor or staging library')
        (root/file.name).write_bytes(data)
    inventory = {p.relative_to(root).as_posix():digest(p.read_bytes()) for p in root.rglob('*') if p.is_file()}
    return inventory


def rehearse():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Use the CPU operator')
    with TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
        root = Path(tmp)/'response'
        files = stage(root, smoke=True)
        print('worker',len(files),sha256(canonical(files)).hexdigest(),flush=True)
        import response_results
        import json
        spec = json.loads((root/'schedule.json').read_bytes())
        for parent in ACTIVE:
            for target in ACTIVE[parent]:
                subprocess.run([sys.executable, '-IB', 'bench/neural/response_worker.py',
                                parent, target, '--smoke'], cwd=root/'source', check=True)
                checked = response_results.verify(root, spec, parent, target,
                                                  root/(parent+'-'+target+'-from-start'), smoke=True)
                if (parent, target) == ('a0','a1'):
                    # Corrupt only one temporary early action, keeping its
                    # count and the final generation unchanged.
                    file = root/'a0-a1-from-start/0000.choices.json'
                    original = file.read_bytes()
                    choices = json.loads(original)
                    choices[0][0] += 1
                    file.write_bytes(canonical(choices))
                    try:
                        response_results.verify(root, spec, parent, target, file.parent, smoke=True)
                    except ValueError as exc:
                        require('Changed response history' in str(exc), 'Wrong history rejection')
                    else:
                        raise AssertionError('Accepted an edited action')
                    finally:
                        file.write_bytes(original)
                print('checked', parent, target, checked['age'], checked['training']['receipt'], flush=True)
        require(all(digest((root/path).read_bytes()) == pin for path,pin in files.items()),
                'Worker changed an immutable input')


if __name__ == '__main__':
    rehearse()
