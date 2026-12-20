"""E844. Independent Scratch lanes with streamed staging and crossed primary uploads."""
from contextlib import ExitStack, contextmanager
import inspect
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_shared as prior
from queue_shared import EXE, ROUNDS, SIM, driver, queue, require, warm, window_worker
from stock_gate import Crossover, LIBRARY


SEEDS = {'stream-a': (1321, 1303), 'stream-b': (1307, 1319)}
PARENTS = {name: prior.PARENTS['shared-'+name[-1]] for name in SEEDS}
CROSSOVER = Crossover(tuple(SEEDS))
SCRIPTS = prior.SCRIPTS | {
    'stream_rule.py': '9a850d6286a5d4315f7201a621565dad113348d5c219bab18e31f5a41d03672b',
    'warm_rate.py': '7640d194e860c42856f93a0086dccfe3e54d112fdb3ab205895c78aead31f0e6',
    'native.py': 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67',
    'stream_epoch.py': '44130da4e59f1458ede26c441741a6a519090b907e0c377a09880c14bd8596d5',
    'compact_resident.py': '6c23c48c2e3c0a1135746c24b0484557709e91e263353c8e811491540cc48964',
    'streaming_resident.py': '2920589cb6651c118340150a58658acda87ed8edda93c1d264ac7d360c07f95c',
    'compact_packet.py': 'f63711fc757b46a261f7acc5a73f75f57ffb038a53e723c6f753ce5511f17594',
    'stock_upload.py': '5887ca49636248380bd7dd3412f46ebf75dd5044b19c01439ebb4a7cdb8a681b',
}
WORKLOADS = {
    'stream-a-0': '6595391035209536ec6787a165d16d7a048a329e21f687e0f14785ab7eec5218',
    'stream-a-1': '45bd99df223e829bfa85aac6dab33da9a97333e26c5bde1f7dded82acf44d8b8',
    'stream-b-0': '82b5d8029b5431424bf2b3c35fe0bdd400b273a948c208a32cf85b2faa7321c2',
    'stream-b-1': 'db38f49a3f9dc3f4af48b1475447d7b49185ea71c09448f7cd2d98f4c3165dff',
}


def job(argv):
    with patch.object(prior, 'SEEDS', SEEDS):
        return prior.job(argv)


@contextmanager
def worker():
    prefix, load = warm._prefix, warm._adapter

    def adapter(script):
        module = load(script)
        import ordered_learner
        import shared_epoch
        import stream_epoch
        import stream_rule
        for item in (ordered_learner, shared_epoch, stream_epoch, stream_rule):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected learner module')
        require(queue.digest(LIBRARY) == '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
                and queue.digest(Path('.neural/libcompact_stream.so')) == stream_epoch.LIBRARIES['cuda']
                and stream_rule.SEEDS == SEEDS and stream_rule.WORKLOADS == WORKLOADS
                and module.verify is stream_epoch.verify, 'Changed streamed inputs')
        stack.enter_context(patch.object(ordered_learner, 'verify', stream_epoch.verify))
        return module

    def verified(module, lane, count, smoke):
        steps = prefix(module, lane, count, smoke)
        for i in range(count):
            path = lane/f'{i:04d}.ready.json'
            row = queue.read(path)
            CROSSOVER.verify_receipt(path, row, smoke=smoke)
            require(row['log'][-1]['shared']['device'] == ('cpu' if smoke else 'cuda'),
                    'Wrong learner device')
        return steps

    with (ExitStack() as stack,
          patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, PARENTS=PARENTS,
                         TREATMENT=dict.fromkeys(SEEDS), WORKLOADS=WORKLOADS, _prefix=verified, _adapter=adapter),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS),
          patch.object(window_worker, '__file__', __file__)):
        yield


def main(argv):
    import group_panels
    job(argv)
    # E546 retained the optimizer age checks but gave the two learners
    # different schedules. Preserve all the other E475 checks verbatim.
    source = inspect.getsource(warm.main)
    shared = "trial.check_prefix(root/'lane0', root/'lane1', 1, identical_updates=False)"
    require(source.count(shared) == 1, 'Changed warm setup')
    separate = ("require(queue.digest(root/'lane0-workload.json') != queue.digest(root/'lane1-workload.json'), "
                "'Repeated stream workload')")
    namespace = {}
    exec(compile(source.replace(shared, separate), warm.__file__, 'exec'), vars(warm), namespace)
    with (worker(), patch.object(warm.pair, 'main', driver.main),
          patch.object(warm.curve, 'evaluate', group_panels.evaluate)):
        namespace['main'](argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        folder, slot = Path(sys.argv[1]), int(sys.argv[2])
        with worker(), CROSSOVER.install(folder, slot, queue, streamed=True):
            warm.child(folder, slot)
    else:
        main(sys.argv[1:])
