"""E610. Pair GAE and terminal policy steps with each other and the original.

From game/ run step_compare.py .neural/choice-e570 .neural/step-e610
--terminal-stage TERMINAL_SHA --gae-stage GAE_SHA after all four panels.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from choice_temperature import matched_panels, summary
from dual_report import require
import query_panel
from scorecard import digest
import step_panel


def bindings(folder):
    """Both estimates must come from the same two ordered captures per parent."""
    inputs, captures = {}, {}
    for method, stem in [('terminal', 'fit'), ('gae', 'gae')]:
        inputs[method] = {}
        for arm in 'ab':
            path = folder/f'{stem}-{arm}.npz'
            raw = path.read_bytes()
            with np.load(BytesIO(raw), allow_pickle=False) as fit:
                require(all(fit.files.count(k) == 1 and fit[k].shape == () for k in ('method', 'report'))
                        and fit['method'].item() == method, 'Wrong credit method')
                report = json.loads(fit['report'].item())
            expected = dict(arm=arm, method=method, parent=query_panel.PARENTS['span-'+arm]['checkpoint'],
                            groups=429, budget=step_panel.BUDGET, temperatures=[1., .6])
            require(all(report[k] == v for k, v in expected.items()), 'Changed fit or parent')
            pins = report['capture_sha256']
            require(isinstance(pins, list) and len(pins) == 2 and all(map(digest, pins))
                    and captures.setdefault(arm, pins) == pins, 'Different training captures')
            inputs[method][arm] = path, sha256(raw).hexdigest()
    require(len(set(captures['a'] + captures['b'])) == 4, 'Reused capture across lanes or parents')
    return inputs, captures


def compare(base, folder, terminal_stage, gae_stage):
    require(digest(terminal_stage) and digest(gae_stage) and terminal_stage != gae_stage,
            'Provide two distinct stage digests')
    inputs, captures = bindings(folder)
    results = {}
    for method, stage in [('terminal', terminal_stage), ('gae', gae_stage)]:
        files, pins = zip(*(inputs[method][arm] for arm in 'ab'))
        info, blobs = step_panel.checkpoints(base, folder/method, files, pins, stage)
        report = query_panel.report(base, folder/method, candidate_factory=lambda base, arm: blobs[arm],
                                    note=method+' minus original on E570 development deals.')
        results[method] = dict(**info, **report, fits=dict(zip('ab', pins, strict=True)))

    # Pair the actual game outcomes again. Differences of two independent
    # intervals against the parent would lose the covariance on each opening.
    groups, previous, current = {}, [], []
    for arm in 'ab':
        change, new, old, gae, terminal = matched_panels(folder/'gae'/arm, folder/'terminal'/arm)
        require(change == 'checkpoint' and len(terminal) == len(gae) == 144
                and new['checkpoint'] == results['gae']['checkpoints'][arm]
                and old['checkpoint'] == results['terminal']['checkpoints'][arm],
                'Unexpected E610 checkpoint pair')
        groups[arm] = summary(terminal, gae)
        previous.extend(terminal)
        current.extend(gae)
    paired = dict(parents=groups, combined=summary(previous, current),
                  note='GAE (.8) minus terminal. Paired by opening, conditional on the two frozen parents.')
    return dict(captures=captures, terminal=results['terminal'], gae=results['gae'], gae_vs_terminal=paired)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--terminal-stage', required=True)
    parser.add_argument('--gae-stage', required=True)
    args = parser.parse_args()
    torch.set_num_threads(1)
    print(json.dumps(compare(args.base, args.folder, args.terminal_stage, args.gae_stage), allow_nan=False))
