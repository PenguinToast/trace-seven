"""E907. Match the E899 detached and shared heads on each of two Scratch parents.

E455 supplies byte-identical workloads within a device. E475 checks the first
rollout before comparing the models, restores AdamW and runs both learners
before any panels. Use the E859 actor with ordinary descriptor retention.
"""
from contextlib import contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import descriptor_gate
import forecast_parents
import forecast_registration
import forecast_rule
from forecast_rule import LANES, MID, ROUNDS, SEEDS, TREATMENT, WORKLOADS, verify
import queue_relay as prior
from queue_relay import PAST, PAST_SHA, digest, require

EXE = '.neural/progress-e905'
SIM = '90430acc6a8190a8daa22fbebfc1c2a12bcc625aa4f90762ef3c062bfbde9036'
import queue_span
import queue_warm as warm
from queue_warm import curve, driver, queue, window_worker
from span_window import _bind
import stock_gate


# Hash of the canonical E859 learner pins excluding its generated warm_rate.py.
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
# future_overlay.render applied to the signed E859 sources.
OVERLAY = {
    'encoder_pack.py': '4b8c6e9caad26784b23b688cb167ca945add2f81a8c3bfd6956a27412a916582',
    'learning.py': '4fc40939d58c9fe215b3d12b91773fa6698f1d54f1bc0a0bfc22c1b2a23a0999',
    'native.py': '86a918739f65c8a8b04513210f8fa3ed3f383af9887790ef5b3d0e4ad3fdb128',
    'ppo_graph.py': '3344e32c0c867acb801134f01adf3eb8b0c3e77785d8fdc06e79702800620694',
}
AUXILIARY = {
    'future_menu.py': 'acb9f5d943989828603394c976c0ef7d709a085d3db63b36f7d729a9f798e3a4',
    'future_objective.py': 'f39de564c8aafd0201d60d937c9f67334a49404a48d1b27848f911346cca42d8',
    'native_audit.py': 'f9be811774b9c6d4906aff593014d41278b0fdc7d1c527ad1691132d169710ff',
}


def _fixed():
    inherited = prior._fixed()
    del inherited['warm_rate.py']
    require(digest(prior.relay_parents.canonical(inherited)) == FROZEN, 'Changed E859 learner')
    modules = (forecast_parents, forecast_registration, forecast_rule)
    return inherited | OVERLAY | AUXILIARY | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in modules}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(forecast_rule.binding(manifest))}


job = _bind(queue_span.job, SEEDS=SEEDS, ROUNDS=ROUNDS, EXE=EXE)


def command(root, slot, seed, exe, smoke):
    require(root.name in SEEDS and type(slot) is int and slot in (0, 1) and type(smoke) is bool
            and SEEDS[root.name] == (seed, seed), 'Wrong paired learner')
    with patch.object(curve.driver, 'ROUNDS', ROUNDS):
        build = driver._smoke_command if smoke else curve.driver.command
        return build(root, slot, seed, exe, smoke)


def _carry(device, i):
    require(type(device) is int and device in (0, 1) and type(i) is int and 0 <= i < ROUNDS,
            'Invalid forecast cursor')
    return True


class Gate(descriptor_gate.Crossover):
    """Validate the assignment before every publication and again during recovery."""
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        with patch.object(descriptor_gate, 'enabled', stock_gate.enabled if smoke else _carry):
            tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        log, identity = row['log'], row['identity']
        timer, slot = log[-1], LANES.index(lane)
        record = timer['warm_rate']
        require(identity['worker'] == OVERLAY['native.py'] and identity['initial'] == record['parent']['checkpoint']
                and identity['workload'] == record['workload'] and record['seed'] == SEEDS[job][slot]
                and (smoke or record['workload'] == WORKLOADS[f'{job}-{slot}'])
                and record['forecast'] == ('shared' if slot == TREATMENT[job] else 'probe')
                and timer['shared']['device'] == ('cpu' if smoke else 'cuda'), 'Changed forecast assignment')
        passes = verify(log)['passes']
        return dict(tag, backwards=sum(p['backward'] for p in passes),
                    steps=log[-2]['ppo']['forecast']['steps'], labels=timer['future_labels'])

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        smoke = queue.read(folder/'run.json')['smoke']
        with (patch.object(descriptor_gate, 'enabled', stock_gate.enabled if smoke else _carry),
              super().install(folder, slot, queue, streamed=streamed)):
            yield

    def verify_archive(self, job, files):
        evidence = super().verify_archive(job, files)
        require(evidence[0]['labels'] == evidence[1]['labels'], 'Different opening forecast labels')
        for slot in (0, 1):
            age = 0
            for i in range(ROUNDS):
                tag = evidence[2*i+slot]
                age += tag['backwards']
                require(tag['steps'] == age, 'Changed forecast optimizer age')
        return evidence


CROSSOVER = Gate(tuple(SEEDS))


def prefix(adapter, lane, count, smoke):
    root = lane.parent
    name, slot = root.name, LANES.index(lane.name)
    require(type(smoke) is bool and type(count) is int and 0 <= count <= (4 if smoke else ROUNDS),
            'Invalid forecast prefix')
    workload = queue.digest(root/(lane.name+'-workload.json'))
    sibling = LANES[1-slot]
    record = adapter.assignment(SEEDS[name][slot], lane.name, workload)
    require(workload == queue.digest(root/(sibling+'-workload.json'))
            and (smoke or workload == WORKLOADS[f'{name}-{slot}'])
            and queue.digest(root/'scratch.pt') == record['parent']['checkpoint']
            and record['rate'] == 3e-6, 'Changed forecast parent or paired schedule')
    age = 0
    other = root/sibling/'0000.ready.json'
    for i in range(count):
        path = lane/f'{i:04d}.ready.json'
        row = queue.read(path)
        timer = row['log'][-1]
        require(timer['warm_rate'] == record, 'Changed forecast prefix assignment')
        tag = CROSSOVER.verify_receipt(path, row, smoke=smoke)
        age += tag['backwards']
        require(tag['steps'] == age, 'Changed forecast optimizer age')
        if i == 0 and (slot or count > 1 or other.is_file()):
            require(other.is_file() and queue.read(other)['log'][-1]['future_labels'] == tag['labels'],
                    'Different opening forecast labels')
    return record['parent']['adam_steps'] + age


@contextmanager
def worker(script):
    pins = queue.read(script.with_name('circuit_pins.json'))
    require(pins == _fixed() | {'warm_rate.py': pins['warm_rate.py']}, 'Changed forecast pins')
    with (patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=pins, WORKLOADS=WORKLOADS,
                         job=job, _prefix=prefix),
          patch.multiple(warm.pair, EXE=EXE, SIM=SIM),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS),
          patch.object(driver.prior, 'SCRIPTS', pins),
          patch.object(window_worker, '__file__', __file__)):
        module = warm._adapter(script)
        import ordered_learner
        import shared_epoch
        import stream_epoch
        for item in (ordered_learner, shared_epoch, stream_epoch):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected forecast learner module')
        require(queue.digest(stock_gate.LIBRARY) == '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
                and queue.digest(Path('.neural/libcompact_stream.so')) == stream_epoch.LIBRARIES['cuda']
                and queue.digest(prior.completed_gate.LIBRARY) == prior.completed_gate.PIN
                and module.SEEDS == SEEDS and module.WORKLOADS == WORKLOADS
                and module.TREATMENT == TREATMENT and module.verify is verify, 'Changed forecast package')
        parents = {name: value['checkpoint'] for name, value in module.course.parents.items()}
        with patch.object(warm, 'PARENTS', parents), patch.object(ordered_learner, 'verify', verify):
            yield


def main(argv):
    import group_panels
    job(argv)
    with worker(Path(argv[0])), patch.object(curve, 'evaluate', group_panels.evaluate):
        return warm.main(argv)


def child(folder, slot):
    info = queue.read(folder/'run.json')
    require(type(info['smoke']) is bool and info['rounds'] == (4 if info['smoke'] else ROUNDS),
            'Changed forecast length')
    with worker(Path(info['script'])), CROSSOVER.install(folder, slot, queue):
        return warm.child(folder, slot)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
