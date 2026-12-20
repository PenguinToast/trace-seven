"""E786. Crossed ordinary and balanced actor gradients, two late Scratch parents."""
from contextlib import ExitStack, contextmanager
from functools import partial
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_shared as prior
from queue_shared import EXE, LIB, LIB_SHA, ROUNDS, SIM, driver, queue, require, warm, window_worker

SEEDS = {'balance-a': (1249, 1249), 'balance-b': (1259, 1259)}
TREATMENT = {'balance-a': 1, 'balance-b': 0}
PARENTS = {name: prior.PARENTS['shared-'+name[-1]] for name in SEEDS}
SCRIPTS = prior.SCRIPTS | {
    'balance_rule.py': '610216c91f95829a0d77937e9dbe90efe61be78f50133002681506dd599c5791',
    'warm_rate.py': '8eec1f8c8dc740c590718689d056c03775b31243777696599ae953000da939d9',
    'native.py': 'a4fc7c2ffce48ee3b95137fb23213c652f212411cbb3fe21abf04ec07bd8b61f',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('balance-a', 'bbf9c3881700aeaac19e29bec5a1c83a1cace5f149097b00ea599be2863f5862'),
    ('balance-b', '709d9da73b035dcef0879047b7e09c5bedd795690561aa77c631bc249e03b744'),
) for i in (0, 1)}


def job(argv):
    with patch.object(prior, 'SEEDS', SEEDS):
        return prior.job(argv)


def verify_log(log, enabled):
    import balance_rule

    timer = log[-1]
    row = log[-4]
    require(timer['effective_entropy'] == timer['warm_rate']['entropy'] == .003
            and timer['warm_rate']['shared'] is True and timer['shared']['enabled'] is True
            and timer['warm_rate']['balanced'] is enabled and 'balance' in row
            and all(r['ppo'].get('mechanics_weight', .2) == .2 and 'change_loss' in r['ppo']
                    for r in log[-3:-1]), 'Wrong E786 treatment')
    receipt = row['balance']
    balance_rule.check(receipt, enabled, row['games'], row['decisions'])
    changed = any(receipt[k]['changed'] for k in ('corp', 'runner'))
    require((row['behavior_sha256'] != row['baseline_behavior_sha256']) == changed,
            'Incorrect saved actor credit')


@contextmanager
def worker():
    prefix, load = warm._prefix, warm._adapter

    def adapter(script):
        require(queue.digest(LIB) == LIB_SHA, 'Changed shared packer')
        module = load(script)
        import ordered_learner
        import shared_epoch
        import native_trial
        for item in (ordered_learner, shared_epoch, native_trial, sys.modules['balance_rule']):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected learner module')
        stack.enter_context(patch.object(ordered_learner, 'verify', shared_epoch.verify))
        # Compare the original behavior and credit in both lanes regardless
        # of treatment order. verify_log checks each actual PPO digest.
        opening = partial(native_trial.check_prefix, standard_credit=True, baseline_control=True)
        stack.enter_context(patch.object(native_trial, 'check_prefix', opening))
        return module

    def verified(module, lane, count, smoke):
        steps = prefix(module, lane, count, smoke)
        enabled = lane.name == 'lane'+str(TREATMENT[lane.parent.name])
        for i in range(count):
            verify_log(queue.read(lane/f'{i:04d}.ready.json')['log'], enabled)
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
        import early_duplex
        with worker(), early_duplex.install():
            warm.child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
