"""E1415. Use audited two-round Runner targets with expanded-catalogue CPU PPO.

Inputs are the authorized seat histories and a map from (deal, Runner row)
to (Fork, pre-action value, played forecast, alternative forecast). Row
indices include singleton observations. Alternative trajectories supply
one scalar only, never an additional training game or recurrent state.
"""
from copy import copy
from hashlib import sha256

import torch

import catalog_transfer
from checkpoint_window import require
from circuit_gate import _adapt
import fork_surrogate
import fork_update
import learning
from span_window import _bind


def stage(sequences, targets):
    require(len(sequences) > 0 and len(sequences) % 2 == 0, 'Expected alternating seats')
    selected = []
    deals = set()
    for (deal, k), (pair, before, played, extra) in targets.items():
        require(type(deal) is int and 0 <= deal < len(sequences)//2 and deal not in deals,
                'Invalid or repeated planning deal')
        deals.add(deal)
        runner = sequences[2*deal+1]
        require(type(k) is int and 0 <= k < len(runner.rows)
                and runner.behavior[k][1] == before and fork_surrogate.target(runner, k) == played,
                'Changed Runner opening or two-round forecast')
        selected.append((runner, k, pair, extra))
    # Checks choice, both legal indices, original selected logp and actor mask.
    return fork_update.stage(sequences, selected)


class PairedEpoch:
    """Reuse the GPU experiment's host objective, including its padding mask."""

    def __init__(self, targets):
        self.targets = targets
        self.passes = []
        self.max_error = 0.

    def __call__(self, net, optimizer, sequences, args, rng, *, rl):
        check = not self.passes
        require(rl and net.device.type == 'cpu' and args.length == fork_update.LENGTH
                and len(self.passes) < 3 and check == (optimizer is None), 'Unexpected PPO schedule')
        if check:
            self.data = stage(sequences, self.targets)
            self.roots = set(self.data.rows[:, 0].nonzero().flatten().tolist())
            require(len(self.roots) == len(self.targets), 'Lost target during staging')
            self.epoch = _bind(learning.epoch, update=fork_update.make_update(self.data, 'paired'))

        seen = set()
        transform = args.policy_logits

        def replay(logits, blocks, length):
            mixed = transform(logits, blocks, length)
            labels = self.data.host(blocks)
            active = labels[:, 0] > 0
            for j in active.nonzero().flatten().tolist():
                seq, start = blocks[j//length]
                pos = self.data.offsets[id(seq)] + start + j % length
                require(pos in self.roots and pos not in seen, 'Wrong or repeated target in epoch')
                seen.add(pos)
            if check and active.any():
                # The unplayed log probability is absent from ordinary PPO's
                # KL check. Check it too, after the original visit mixture.
                current = mixed[active].log_softmax(1).gather(1, labels[active, 1:3].long())
                error = float((current-labels[active, 3:5]).abs().max())
                require(error < 1e-4, 'Changed opening action probabilities')
                self.max_error = max(error, self.max_error)
            return mixed

        local = copy(args)
        local.policy_logits = replay
        metrics = self.epoch(net, optimizer, sequences, local, rng, rl=rl)
        require(seen == self.roots, 'Incomplete target coverage')
        self.passes.append(len(seen))
        return metrics

    def report(self):
        require(self.passes == [len(self.targets)]*3, 'Missing replay or PPO pass')
        return dict(roots=len(self.targets), checked=self.passes[0], passes=self.passes[1:],
                    max_logp_error=self.max_error, targets=sha256(self.data.rows.numpy()).hexdigest())


def train_sample(doc, parent, net, opt, ends, rows, *, formats, seed, entropy, visits, targets):
    require(visits is not None and net.spec.get('extended_catalog') == catalog_transfer.EXTENSION,
            'Expected expanded CPU rollout with visit tracking')
    paired = PairedEpoch(targets)
    # Keep the shared rehearsal and its update checks intact. Bind its
    # locally imported epoch in a private function, without a global patch.
    train = _adapt(catalog_transfer.train_sample, 'from learning import epoch', 'epoch = paired_epoch')
    stats = _bind(train, paired_epoch=paired)(doc, parent, net, opt, ends, rows, formats=formats,
                                             seed=seed, entropy=entropy, visits=visits)
    return dict(stats, planning=paired.report())
