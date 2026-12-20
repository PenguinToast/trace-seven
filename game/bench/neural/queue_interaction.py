"""E815. Compare diagonal interaction forks with paired collector timing on both devices."""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_shared as prior
from queue_shared import EXE, LIB, LIB_SHA, ROUNDS, SIM, driver, queue, require, warm, window_worker
from handoff_crossover import Crossover

SEEDS = {'interaction-a': (1283, 1283), 'interaction-b': (1289, 1289)}
TREATMENT = {'interaction-a': 1, 'interaction-b': 0}
PARENTS = {name: prior.PARENTS['shared-'+name[-1]] for name in SEEDS}
CROSSOVER = Crossover(tuple(SEEDS))
SCRIPTS = prior.SCRIPTS | {
    'interaction_rule.py': 'de34c65f6ac3938db3e57478c44e612723bb6f3d18ed794be86064517eb73616',
    'interaction_adam.py': 'c202449a9dc8857a1112f33934be5195676df1fbef9df8bad7b7282442b656e4',
    'model.py': '3396ea3e0f3ad1f9ef2496f38bdce248c1628f7b506f83357c5ba4a56040318c',
    'encoder_pack.py': '09b10b6142ad80fff05b89ac53342d318345be1ac389e89985faf1e5644b6316',
    'warm_rate.py': '06967a4ac1652db23215b9778132f2688fefd3b65d0f1aaf238040858525eb65',
    'native.py': '458255d8de92a38efdd2b32e89e688f6084d8aa3c07e9287e0fb73ad5263db12',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('interaction-a', 'fbf2a3eacad5f3c7a0fada266b52b56a08143c68e7b46797395aa31c68e8eba1'),
    ('interaction-b', '656132a68d7ee5a4465ca9dbaa2438ded0d4d69ce399377ed1f0a6dc324408be'),
) for i in (0, 1)}


def job(argv):
    with patch.object(prior, 'SEEDS', SEEDS):
        return prior.job(argv)


def verify_log(log, enabled):
    timer, row = log[-1], log[-4]
    info = row.get('interaction')
    require(type(enabled) is bool and type(info) is dict
            and timer['effective_entropy'] == timer['warm_rate']['entropy'] == .003
            and timer['warm_rate']['shared'] is True and timer['shared']['enabled'] is True
            and timer['warm_rate']['diagonal'] is enabled
            and info.keys() == {'enabled', 'gain'} and info['enabled'] is enabled
            and type(info['gain']) is float and info['gain'] == (1. if enabled else 0.)
            and not {'cost', 'balance', 'baseline_behavior_sha256'} & row.keys()
            and all(r['ppo'].get('mechanics_weight', .2) == .2 and 'change_loss' in r['ppo']
                    for r in log[-3:-1]), 'Wrong E815 treatment')


def verify_receipt(path, row, smoke):
    CROSSOVER.verify_receipt(path, row, smoke=smoke)
    enabled = path.parent.name == 'lane'+str(TREATMENT[path.parent.parent.name])
    verify_log(row['log'], enabled)


@contextmanager
def worker():
    prefix, load = warm._prefix, warm._adapter

    def adapter(script):
        require(queue.digest(LIB) == LIB_SHA, 'Changed shared packer')
        module = load(script)
        import ordered_learner
        import shared_epoch
        import native_trial
        for item in (ordered_learner, shared_epoch, native_trial, sys.modules['interaction_rule']):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected learner module')
        stack.enter_context(patch.object(ordered_learner, 'verify', shared_epoch.verify))
        return module

    def verified(module, lane, count, smoke):
        steps = prefix(module, lane, count, smoke)
        for i in range(count):
            path = lane/f'{i:04d}.ready.json'
            verify_receipt(path, queue.read(path), smoke)
        return steps

    with (ExitStack() as stack,
          patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, PARENTS=PARENTS,
                         TREATMENT=dict.fromkeys(SEEDS), WORKLOADS=WORKLOADS, _prefix=verified, _adapter=adapter),
          patch.multiple(warm.pair, EXE=EXE, SIM=SIM),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS),
          patch.object(window_worker, '__file__', __file__)):
        yield


def child(folder, slot):
    smoke = queue.read(folder/'run.json')['smoke']
    publish = queue.receipt

    def checked(path, row):
        # Only the training child emits ready markers here. Under the saved
        # gate, lane0's opening has already committed before lane1's check.
        verify_receipt(path, row, smoke)
        publish(path, row)

    with worker(), patch.object(queue, 'receipt', checked), CROSSOVER.install(folder, slot, queue):
        warm.child(folder, slot)


def main(argv):
    import group_panels
    job(argv)
    with worker(), patch.object(warm.curve, 'evaluate', group_panels.evaluate):
        return warm.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
