"""E721. Match identical two-pass PPO schedules with and without encoder reuse."""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_warm as warm
from queue_warm import driver, window_worker, queue, require, PAST, PAST_SHA, ROUNDS


SEEDS = {'shared-a': (1091, 1091), 'shared-b': (1093, 1093)}
TREATMENT = {'shared-a': 1, 'shared-b': 0}
EXE = '.neural/progress-e599'
SIM = 'a26e6fdaa47acd99048f11a357eb47feb1f12327013eef97a1bfa9a88eda4ac9'
PARENTS = {
    'shared-a': '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
    'shared-b': '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
}
SCRIPTS = warm.SCRIPTS | {
    'span_parents.py': '3e847dffeb22e49aa1b73f6a18d75019c0aaf0d448fe8b1ee0c29479ed4525fb',
    'learning.py': 'f6bb7ddffd6a66f0c6e556b50ce29022e8204d7fe9563b6a528725a0405f68aa',
    'encoder_graph.py': 'dfa4fae8c40b55e9763434f2160f041de6912a9d51c4737e49d09deb499122d5',
    'encoder_pack.py': 'f13257cc6d4bfba423305e16b9a999842d7a25d8b25fcc2ef6ed5ffc3b581454',
    'stream_fixture.py': 'dc69592b5eb95e970affc134badc8b58d3e9dacccc2282848ae55cfe38acd6f9',
    'union_reads.py': '1a4663969cfa9d687448870f8058cd72930a1a0e2cd26700e0c3042dec7e4e67',
    'union_pack.py': '3eb0287d75b48e36ea9f477e0b71afd2588404e7ab7242d6fae950acade24c4f',
    'native.py': 'c2bd026d426231d890b00043959aac596baac96100fb01f62a22b34612c31786',
    'warm_rate.py': 'b4effce898d9803dbdc2886189c4bcdece3f419b60cd2a65605a09175a2f7ae7',
    'shared_rule.py': 'e75dba57eb2f9e38e5401f777c58baf22ffdc6dc20bc52356b40d4f811227978',
    'shared_epoch.py': '331bfecfb565b609f22c84cdb47b3ae363d08a84ab15de1e52ce5ea43b95d55c',
}
LIB = Path('.neural/libunion_pack.so')
LIB_SHA = '7da3a1e44de3eb871e3d0b6355de22e240ca8d672a5db71c2ebfce64bb117a56'
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('shared-a', '38ed4d461fa43cf89f05946ced5cf2f5e3e083eb6d3c0c11014d01c0837814d8'),
    ('shared-b', '8bdfd22ed7af37ab7c0e82a73d605a021259fae4999a9a3b27e74ec760103d9f'),
) for i in (0, 1)}


def job(argv):
    with patch.object(warm, 'SEEDS', SEEDS):
        request = warm.job(argv)
    require(argv[-1] in ('--smoke', EXE), 'Wrong shared simulator')
    return request


@contextmanager
def worker():
    prefix, load = warm._prefix, warm._adapter

    def adapter(script):
        # Import from the authenticated package in both parent and child.
        # Keep the original dense verifier inside shared_epoch before routing
        # the inherited prefix and pre-panel checks through both verifiers.
        require(queue.digest(LIB) == LIB_SHA, 'Changed shared packer')
        module = load(script)
        import ordered_learner
        import shared_epoch
        for item in (ordered_learner, shared_epoch):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected learner module')
        stack.enter_context(patch.object(ordered_learner, 'verify', shared_epoch.verify))
        return module

    def verified(module, lane, count, smoke):
        steps = prefix(module, lane, count, smoke)
        enabled = lane.name == 'lane'+str(TREATMENT[lane.parent.name])
        for i in range(count):
            timer = queue.read(lane/f'{i:04d}.ready.json')['log'][-1]
            require(timer['effective_entropy'] == timer['warm_rate']['entropy'] == .003
                    and timer['warm_rate']['shared'] is enabled, 'Wrong shared settings')
        return steps

    with (ExitStack() as stack,
          patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, PARENTS=PARENTS,
                         TREATMENT=dict.fromkeys(SEEDS), WORKLOADS=WORKLOADS, _prefix=verified, _adapter=adapter),
          patch.multiple(warm.pair, EXE=EXE, SIM=SIM),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS),
          patch.object(window_worker, '__file__', __file__)):
        yield


def main(argv):
    import group_panels
    job(argv)
    with worker(), patch.object(warm.curve, 'evaluate', group_panels.evaluate):
        return warm.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        with worker():
            warm.child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
