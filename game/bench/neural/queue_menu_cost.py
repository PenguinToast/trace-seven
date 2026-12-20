"""E803. Paired menu costs and score readback crossover on two Scratch parents."""
from contextlib import ExitStack, contextmanager
from functools import partial
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_shared as prior
from queue_shared import EXE, LIB, LIB_SHA, ROUNDS, SIM, driver, queue, require, warm, window_worker
from readback_crossover import Crossover

SEEDS = {'cost-a': (1277, 1277), 'cost-b': (1279, 1279)}
TREATMENT = {'cost-a': 1, 'cost-b': 0}
PARENTS = {name: prior.PARENTS['shared-'+name[-1]] for name in SEEDS}
CROSSOVER = Crossover(tuple(SEEDS), baseline_credit=True)
SCRIPTS = prior.SCRIPTS | {
    'paired_actor.py': '314cdcda35d2d983f0e94909d6b079ec42061622982a0c7fda769b877494f539',
    'menu_cost_rule.py': '2fa6baf484d4224441ff6f868ac1d888e8f70af060bcf930cf0d63de89a083b1',
    'warm_rate.py': '5cfe1bb217a2f405a392256017c4e93f51bd09c62e85035ee9362cc856da1f32',
    'native.py': '348b00c84dad6bef26259754e5ed4de818203df7b1674e2356b76149da58c983',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('cost-a', '594220f91c518e3234f92b6a3a5f0c0c79df7c2850cd624bb88ca9ed461e0a00'),
    ('cost-b', 'dd98935a458ccf5071128a19bae3ad312b0e18cdfe98c309e0704ac3de1b37ff'),
) for i in (0, 1)}


def job(argv):
    with patch.object(prior, 'SEEDS', SEEDS):
        return prior.job(argv)


def verify_log(log, enabled):
    import menu_cost_rule

    timer, row = log[-1], log[-4]
    require(timer['effective_entropy'] == timer['warm_rate']['entropy'] == .003
            and timer['warm_rate']['shared'] is True and timer['shared']['enabled'] is True
            and timer['warm_rate']['regularized'] is enabled and 'cost' in row
            and timer['readback_behavior'] == row['baseline_behavior_sha256']
            and all(r['ppo'].get('mechanics_weight', .2) == .2 and 'change_loss' in r['ppo']
                    for r in log[-3:-1]), 'Wrong E803 treatment')
    receipt = row['cost']
    menu_cost_rule.check(receipt, enabled, row['games'], row['decisions'])
    changed = any(receipt[k]['changed'] or receipt[k]['returns_changed'] for k in ('corp', 'runner'))
    require((row['behavior_sha256'] != row['baseline_behavior_sha256']) == changed,
            'Incorrect saved menu cost credit')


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
        for item in (ordered_learner, shared_epoch, native_trial, sys.modules['menu_cost_rule']):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected learner module')
        stack.enter_context(patch.object(ordered_learner, 'verify', shared_epoch.verify))
        # The cost changes the PPO inputs after the raw opening has been verified.
        opening = partial(native_trial.check_prefix, standard_credit=True, baseline_control=True)
        stack.enter_context(patch.object(native_trial, 'check_prefix', opening))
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
    import early_duplex
    smoke = queue.read(folder/'run.json')['smoke']
    publish = queue.receipt

    def checked(path, row):
        # Only the training child emits ready markers here. Under the saved
        # gate, lane0's opening has already committed before lane1's check.
        verify_receipt(path, row, smoke)
        publish(path, row)

    with worker(), early_duplex.install(), patch.object(queue, 'receipt', checked):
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
