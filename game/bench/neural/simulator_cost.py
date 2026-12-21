"""E1121. Compare two actor optimizations on the signed E1112 dispatches.

From the operator game/ run the linked simulator_cost.py with Python -IB,
CUDA_VISIBLE_DEVICES=-1, TRACE7_OPERATOR_GAME and local dispatch-e1112.
Windows only. Both variants independently change the same E1054 rebuild.
First check every deal and all wire bytes. Then feed the recorded answers
as flat stdin and write frames to NUL to isolate single-thread Rust costs.
These times exclude inference, verification, IPC backpressure and learning.
"""
import argparse
import ctypes
from hashlib import sha256
from itertools import permutations
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_dispatch
import curve_replay
import linux_actor as source
from linux_actor import check
from span_window import _bind


COMMIT = '5bfefaacaadad5ad35fb0a24d6abe6c96a437493'
SOURCE = '9cf92e5baf89b6baeda1ee6369faba73e766c3bbee0cc667fb4bb36f9fd5375f'
TAPES = Path('.neural/dispatch-e1112')
ORIGINAL = Path('.neural/actor-e1054.exe')


def vocabulary(files):
    """Generate Rust matches from the original ordered tables, without a second vocabulary."""
    key = 'bench/rust/src/tensor.rs'
    text = files[key].decode()
    for table in ('PHASES', 'KINDS', 'PURPOSES'):
        start = f'const {table}: &[&str] = &'
        call = f'index({table}, '
        check(text.count(start) == text.count(call) == 1, 'Unexpected table or call site')
        entries = text.split(start)[1].split(';', 1)[0]
        labels = [json.loads(row.strip().removesuffix(',')) for row in entries.splitlines()[1:-1]]
        check(labels and len(labels) == len(set(labels)), 'Missing or ambiguous vocabulary')
        function = 'fn '+table.lower()+'(key:&str)->i16 { match key {\n'
        function += ''.join(f'"{label}" => {i},\n' for i, label in enumerate(labels))
        function += '_=> panic!("supported tensor vocabulary"),\n} }'
        text = text.replace(start+entries+';', function).replace(call, table.lower()+'(')
    return files | {key: text.encode()}


def build(tmp, files, name):
    tree = tmp/'src'
    for key, data in files.items():
        path = tree/key
        path.parent.mkdir(exist_ok=True, parents=True)
        if not path.exists() or path.read_bytes() != data:
            path.write_bytes(data)
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(('CARGO_', 'RUSTC_', 'RUSTFLAGS'))}
    env.update(CARGO_PROFILE_RELEASE_LTO='off', CARGO_PROFILE_RELEASE_CODEGEN_UNITS='12')
    if name == 'v3':
        env['CARGO_ENCODED_RUSTFLAGS'] = '-Ctarget-cpu=x86-64-v3'
    subprocess.run(['cargo', 'build', '--locked', '--offline', '--release', '--bin', 'trace7-sim',
                    '--target-dir', tmp/'target', '--jobs', '2'], cwd=tree/'bench/rust', env=env, check=True)
    exe = tmp/(name+'.exe')
    binary = (tmp/'target/release/trace7-sim.exe').read_bytes()
    exe.write_bytes(binary)
    print(json.dumps(dict(build=name, source=source.stamp(files)['source'],
                          sha256=sha256(binary).hexdigest())), flush=True)
    return exe


def collect(task):
    answers = bytearray()
    wire = sha256()

    def inspect(stream, out, *rest):
        class Reader:
            def read(self, n):
                data = stream.read(n)
                wire.update(data)
                return data

        class Writer:
            def write(self, data):
                answers.extend(data)
                out.write(data)

            def flush(self):
                out.flush()

        return curve_replay.check_frames(Reader(), Writer(), *rest)

    proof = _bind(curve_replay.replay, check_frames=inspect)(task)
    return bytes(answers), wire.hexdigest(), proof


def measure(exe, path, answers):
    env = dict(os.environ, TRACE7_POLICY_THREADS='1')
    env.pop('TRACE7_WIRE_LISTS', None)
    start = perf_counter()
    with subprocess.Popen([exe, 'shadow-policy', path], env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.DEVNULL) as child:
        try:
            child.communicate(answers, timeout=30)
        except Exception:
            child.kill()
            raise
        wall = perf_counter()-start
        check(child.returncode == 0, 'Failed fixed-answer replay')
        # Creation, exit, kernel and user time, in 100 ns units.
        stamps = (ctypes.c_uint64 * 4)()
        handle = ctypes.c_void_p(int(child._handle))
        check(ctypes.windll.kernel32.GetProcessTimes(handle, *(ctypes.byref(stamps, 8*i) for i in range(4))),
              'No actor CPU time')
        return round(wall, 6), round((stamps[2]+stamps[3])*1e-7, 6)


def compare(tmp, task, actors, rounds, shift):
    answers, wire, proof = collect(task)
    for actor in actors:
        check(collect((actor, *task[1:])) == (answers, wire, proof), 'Actor replay differs')
    path = tmp/'deals.json'
    path.write_bytes(task[2])
    print(json.dumps(dict(**proof, wire=wire, answers=sha256(answers).hexdigest())), flush=True)
    # Every arm appears twice in each position across the six orders.
    orders = list(permutations(actors))
    times = {actor.stem: [] for actor in actors}
    for i in range(rounds*len(orders)):
        for actor in orders[(i+shift) % len(orders)]:
            times[actor.stem].append(measure(actor, path, answers))
    print(json.dumps(dict(job=proof['job'], wall_cpu_s=times)), flush=True)
    for name, values in times.items():
        speed = [median(stock[i]/new[i] for stock, new in zip(times['baseline'], values))
                 for i in range(2)]
        print(json.dumps(dict(job=proof['job'], build=name, median_s=list(map(median, zip(*values))),
                              paired_speed=speed)), flush=True)


def run(rounds):
    check(os.name == 'nt' and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Windows CPU only')
    from relay_plan import operator_directory
    check(operator_directory(Path(__file__).resolve().parents[2], Path.cwd()), 'Wrong operator checkout')
    check(rounds > 0, 'Need a complete permutation')
    check(subprocess.check_output(['rustc', '--version'], text=True).strip() == source.VERSION, 'Wrong compiler')

    def cfg(cpu):
        flags = subprocess.check_output(['rustc', '--print', 'cfg', '-Ctarget-cpu='+cpu], text=True)
        return {line for line in flags.splitlines() if line.startswith('target_feature=')}

    check(cfg('x86-64-v3') <= cfg('native'), 'CPU lacks required features')
    files = source.inputs(COMMIT)
    check(source.stamp(files)['source'] == SOURCE, 'Changed E1054 source')
    tasks = [actor_dispatch.task(name, ORIGINAL, [source.regular(TAPES/f'{name}-{label}.json')
                                                for label in actor_dispatch.MEMBERS])
             for name in actor_dispatch.SCHEDULE]
    with TemporaryDirectory(prefix='simulator-e1121-') as folder:
        tmp = Path(folder)
        actors = [build(tmp, files, 'baseline'), build(tmp, vocabulary(files), 'vocabulary'),
                  build(tmp, files, 'v3')]
        for i, task in enumerate(tasks):
            compare(tmp, task, actors, rounds, i)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--rounds', type=int, default=1, help='complete sets of six balanced orders per dispatch')
    run(cli.parse_args().rounds)
