"""Use Traverse's sealed two-learner schedule for one isolated planning wave."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_receipt
import queue_traverse as base
from span_window import _bind
import sweep_gate


EXES = ('.neural/progress-e1366a', '.neural/progress-e1366b')
SETTINGS = ('377544a7896a6a54fa0a0c3ef24800b54d25a0dbb127aec4447e847985ba795c',
            '35b81765a65a2e33d1f094e49da4eae206655c092c96e7d57b5a3cc05b0b42d0')
SOURCES = {
    'fork_arena.py': '7b373d418e92bae803099b15e2df2d0a834c8634a4ca7ad72c42e2681dc7b409',
    'fork_batch.py': 'bc63f5add0315f21ca8748ad3384914790877222ceb87434038ee2980551d029',
    'fork_coupling.py': 'ac4497f20c1c5b97dfe3bf0c2093cefbcba4b075f230f777edd71d97cb7a7a3b',
    'fork_history.py': '1a590eb7d71facbaac90dfb5009ac4883563a96c804768c65ad4fc7af5deea6a',
    'fork_learner.py': '244a66ebcbf9147c6fa7d0db10209dd9742c52e5163919bfb4484da9f39d8cba',
    'fork_primitives.py': '77f8c0c226b778d38e77282a0a7097d03c8e33c320746fc4f911df2378fe077d',
    'fork_resume.py': '241f5a054d30351ea3dc7f533afaf186db076574de59a98e2a47c0dc51e3e2ec',
    'fork_surrogate.py': 'f7ff97640a60e0ac00242cbb78d1fc9a3614284705fd36b660983416879f2135',
    'fork_update.py': '8edcab48f567fac7c850343d86cce6f6e760715e1ed6f884ad826a81c2fd85c5',
    'fork_wire.py': '909cff485e1521965c22c952bcc2134d5582d3da310f703301b537ff2864bff6',
    'native.py': 'da9de8dd0f7f33aee5ea5f07cb0ae9adaa63fbb0e042ddf6bf5233ae7ae7baa0',
    'planning_arena.py': 'a4320cb6f57a436ff311c1be03035e8658ce67d9e8b0fc7219432c20fef73bbf',
}
SUPPLEMENT = {
    '.neural/fork-source/fork_reference.ts': '3c20a27111092c2c7872ffb83a7c46d82b1e598d85e9ba916dffa57b40479d39',
    '.neural/fork-source/fork_stop.ts': '524847ef73bfb9ec2bc96c92b915fa267bf5276812da9295226ea965c64bf330',
    '.neural/fork-source/fork_verify.ts': '102ac46d0bda74d52e4a56ba8e192180922b8def4680e26d045624b2e30b9366',
    '.neural/progress-e1366': '5459d632ede9e7a6d131e4e27803c21aabab92cb540c9047a6cc9eda72f6edcd',
}


class Gate(sweep_gate.Gate):
    def __init__(self, wave):
        super().__init__(tuple(base.SEEDS))
        self.wave = wave

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        # Only in this training child, the original duplex scheduler and
        # audit counters must wrap the very same play() that native imports.
        source = Path(queue.read(folder/'run.json')['script']).with_name('planning_arena.py')
        require(queue.digest(source) == SOURCES[source.name], 'Changed training arena')
        import planning_arena
        require(Path(planning_arena.__file__).resolve() == source.resolve(), 'Wrong training module')
        previous = sys.modules.get('arena')
        sys.modules['arena'] = planning_arena
        try:
            with super().install(folder, slot, queue, streamed=streamed):
                yield
        finally:
            if previous is None:
                del sys.modules['arena']
            else:
                sys.modules['arena'] = previous

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        require(row['identity']['worker'] == SOURCES['native.py'], 'Changed two-round learner')
        fork_receipt.check(row['log'], job, lane, self.wave, smoke=smoke)
        return tag


def build(wave):
    require(type(wave) is int and wave in (0, 1), 'Unknown treatment wave')
    exe = EXES[wave]
    gate = Gate(wave)

    def fixed():
        return base._fixed() | SOURCES | {'fork_settings.py': SETTINGS[wave]}

    job = _bind(base.job, EXE=exe)
    prefix = _bind(base.prefix, circuit_parents=SimpleNamespace(WORKER=SOURCES['native.py']), CROSSOVER=gate)
    setup = contextmanager(_bind(unwrap(base._worker), _fixed=fixed, __file__=__file__, EXE=exe, prefix=prefix))
    relay = contextmanager(_bind(unwrap(base._relay), _worker=setup))
    original = contextmanager(_bind(unwrap(base.worker), _relay=relay))

    @contextmanager
    def worker(script, smoke):
        for path, pin in SUPPLEMENT.items():
            require(base.queue.digest(Path(path)) == pin, 'Unexpected planning input '+path)
        with original(script, smoke):
            yield

    return SimpleNamespace(EXE=exe, SIM=base.SIM, job=job, CROSSOVER=gate, prefix=prefix,
                           command=base.command, verify=base.verify, _fixed=fixed,
                           child=_bind(base.child, worker=worker, CROSSOVER=gate),
                           main=_bind(base.main, worker=worker, job=job))


def dispatch(argv):
    child = len(argv) == 2 and argv[-1] in ('0', '1')
    script = Path(base.queue.read(Path(argv[0])/'run.json')['script'] if child else argv[0])
    sha = base.queue.digest(script.with_name('fork_settings.py'))
    run = build(SETTINGS.index(sha))
    if child:
        run.child(Path(argv[0]), int(argv[1]))
    else:
        run.main(argv)


if __name__ == '__main__':
    dispatch(sys.argv[1:])
