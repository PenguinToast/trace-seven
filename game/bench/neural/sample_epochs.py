"""Receipt checks for the two sampled PPO passes in a 16-step, 1024-row study.

The selection digests commit to block order, selections and weights. These
summaries cannot regenerate those inputs or prove that a draw was unbiased.
"""
from math import gcd, isfinite
import re


_LENGTH = 16
_BATCH = 64
_RECEIPT = {'mode', 'batches', 'population_blocks', 'selected_blocks',
            'population_steps', 'population_choices', 'selection_sha256'}
_METRICS = {'policy_loss', 'value_mse', 'entropy', 'change_loss', 'behavior_kl', 'clip_fraction'}


def _count(n):
    return type(n) is int and n > 0


def _finite(x):
    return type(x) in (int, float) and isfinite(x)


def _padding(epoch, selected):
    padding = epoch['padding']
    if not isinstance(padding, dict) or padding.keys() != {'steps', 'actions', 'board'}:
        raise ValueError('Missing sampled PPO padding')
    # A full minibatch uses 32 selected blocks. The tail keeps ceil(n/2).
    # Allocated board and menu counts sum (selected rows * batch width).
    size = _BATCH // 2
    stride = _LENGTH * (selected if selected < size else gcd(size, selected))
    for key, p in padding.items():
        if (not isinstance(p, dict) or p.keys() != {'live', 'allocated', 'multiple'}
                or not _count(p['live']) or not _count(p['allocated']) or not _finite(p['multiple'])
                or p['live'] > p['allocated'] or p['allocated'] % stride
                or p['multiple'] != round(p['allocated'] / p['live'], 3)):
            raise ValueError('Invalid sampled PPO padding for ' + key)
    if (padding['steps']['live'] != epoch['steps']
            or padding['steps']['allocated'] != _LENGTH * selected
            or padding['board']['live'] < epoch['steps']
            or padding['actions']['live'] < epoch['steps'] + epoch['choices']
            or any(p['allocated'] < _LENGTH * selected for p in padding.values())):
        raise ValueError('Inconsistent sampled PPO allocation')


def validate_sample_passes(epochs, mode, *, steps, choices):
    """Bind both passes to all accepted policy rows (excluding skipped passes)
    and voluntary choices. Use the accepted tapes for steps, not arena clocks.
    """
    if (mode not in ('uniform', 'priority') or not isinstance(epochs, list) or len(epochs) != 2
            or not _count(steps) or not _count(choices) or choices > steps):
        raise ValueError('Expected two sampled PPO passes and full rollout totals')
    population, digests = None, set()
    for epoch in epochs:
        if (not isinstance(epoch, dict)
                or epoch.keys() != _METRICS | {'steps', 'choices', 'padding', 'block_sample'}
                or not all(_finite(epoch[k]) for k in _METRICS)
                or any(epoch[k] < 0 for k in _METRICS - {'policy_loss'}) or epoch['clip_fraction'] > 1):
            raise ValueError('Invalid sampled PPO metrics')
        receipt = epoch['block_sample']
        if (not isinstance(receipt, dict) or receipt.keys() != _RECEIPT or receipt['mode'] != mode
                or not all(_count(receipt[k]) for k in _RECEIPT - {'mode', 'selection_sha256'})
                or receipt['population_steps'] != steps or receipt['population_choices'] != choices):
            raise ValueError('Wrong sampled PPO population or mode')
        digest = receipt['selection_sha256']
        if (not isinstance(digest, str) or not re.fullmatch('[0-9a-f]{64}', digest)
                or digest in digests):
            raise ValueError('Missing or repeated sampled PPO selection digest')
        digests.add(digest)
        blocks, selected = receipt['population_blocks'], receipt['selected_blocks']
        # Shape bucketing shuffles complete groups. Only the last group can
        # be odd, in which case the unpaired block is selected with certainty.
        if (population is not None and population != blocks
                or receipt['batches'] != (blocks + _BATCH - 1) // _BATCH
                or selected != (blocks + 1) // 2):
            raise ValueError('Inconsistent sampled PPO block schedule')
        population = blocks
        n, c = epoch['steps'], epoch['choices']
        if (not _count(n) or not _count(c) or c > n or not 0 <= choices-c <= steps-n
                or not selected <= n <= _LENGTH * selected
                or not blocks-selected <= steps-n <= _LENGTH * (blocks-selected)):
            raise ValueError('Impossible sampled or omitted PPO counts')
        _padding(epoch, selected)


def check_sample_epochs(rows, mode):
    """Return original updates and clocks, never substituting sampled counts.

    Logs alone only record full row counts inside the receipt. At the archive
    boundary also call validate_sample_passes with independently audited steps.
    """
    updates, timers = [], []
    current, passes = None, []
    for row in rows:
        if not isinstance(row, dict) or len({'iteration', 'ppo', 'total_s'}.intersection(row)) > 1:
            raise ValueError('Ambiguous sampled PPO event')
        if 'iteration' in row:
            if (current is not None or type(row['iteration']) is not int or row['iteration'] != len(updates)
                    or not _count(row.get('games')) or not _count(row.get('decisions'))):
                raise ValueError('Invalid or missing sampled PPO round')
            current, passes = row, []
        elif 'ppo' in row:
            if current is None or len(passes) >= 2 or not isinstance(row['ppo'], dict):
                raise ValueError('Unexpected sampled PPO pass')
            passes.append(row['ppo'])
        elif 'total_s' in row:
            if (current is None or len(passes) != 2 or not _finite(row['total_s']) or row['total_s'] <= 0
                    or not isinstance(row.get('epochs_s'), list) or len(row['epochs_s']) != 2
                    or not all(_finite(t) and t > 0 for t in row['epochs_s'])):
                raise ValueError('Incomplete sampled PPO update')
            receipt = passes[0].get('block_sample')
            if not isinstance(receipt, dict):
                raise ValueError('Missing sampled PPO receipt')
            steps = receipt.get('population_steps')
            validate_sample_passes(passes, mode, steps=steps, choices=current['decisions'])
            # Each deal supplies exactly two seat histories. Only a history's
            # last block can be short, on either side of the draw.
            blocks = receipt['population_blocks']
            seats = 2 * current['games']
            for epoch in passes:
                slack = _LENGTH * blocks - steps
                used = epoch['padding']['steps']['allocated'] - epoch['steps']
                tails = sum((p + _LENGTH - 2) // (_LENGTH - 1) for p in (used, slack-used))
                if not tails <= seats <= blocks:
                    raise ValueError('Impossible sampled PPO seat tails')
            updates.append(current)
            timers.append(row)
            current = None
    if current is not None or not updates:
        raise ValueError('Unfinished sampled PPO training')
    return updates, timers
