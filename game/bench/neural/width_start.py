"""Fresh full-v2 Scratch widths with identical first-rollout policies.

Only the final actor and critic projections start at zero. Both seats sample
uniformly and predict zero value until the first minibatch. The mechanics
and belief losses can update shared layers immediately. No inherited tensors.
"""
import hashlib
import io
import json
import math

import torch

from model import Policy
from panel import digest


class WidthStart:
    def __init__(self, spec, width, seed):
        if (width not in (192, 256) or type(width) is not int or spec['version'] != 2
                or 'profile' in spec or type(seed) is not int or not 0 < seed < 2**63):
            raise ValueError('Expected a full v2 Scratch width and a positive training seed')
        with torch.random.fork_rng(devices=[]), torch.no_grad():
            torch.random.default_generator.manual_seed(seed)
            net = self.net = Policy(spec, width=width, depth=3, mechanics=True)
            for head in (net.policy[-1], net.value[-2]):
                head.weight.zero_()
                head.bias.zero_()
        recipe = dict(recipe='neutral-v1', seed=seed)
        data = io.BytesIO()
        # A file object keeps the serialized bytes independent of the study path.
        torch.save(dict(schema=spec, config=net.config, catalog_hash=net.catalog_hash, step=0,
                        metadata=dict(teacher_free=True, games=0, width_start=recipe),
                        optimizer=torch.optim.AdamW(net.parameters(), lr=.00012).state_dict(),
                        model=net.state_dict()), data)
        self.initial = data.getvalue()
        self.pin = dict(recipe, sha256=hashlib.sha256(self.initial).hexdigest())
        self.hashes = {0: self.pin['sha256']}
        self.choices = self.updates = self.belief_updates = 0

    def install(self, path, pin):
        # Partial queue snapshots omit game zero. Regenerate only the exact
        # original bytes pinned by the experiment, never a completed marker.
        if pin != self.pin or hashlib.sha256(self.initial).hexdigest() != pin['sha256'] or path.is_symlink():
            raise ValueError('Neutral Scratch starting checkpoint pin changed')
        if not path.exists():
            temp = path.with_suffix('.partial')
            temp.write_bytes(self.initial)
            temp.replace(path)
        if not path.is_file() or digest(path) != self.pin['sha256']:
            raise ValueError('Neutral Scratch starting checkpoint changed or missing')

    def inputs(self, root, step):
        pins = {}
        for key, end in [('parent', step['start']), ('past', step['past'])]:
            if key == 'past' and not end:
                continue
            if digest(root / f'scratch-{end:06d}.pt') != self.hashes[end]:
                raise ValueError(f'Width study {key} changed')
            pins[key + '_sha256'] = self.hashes[end]
        return pins

    def verify(self, path, state, fixed, step):
        """After scale.verified_block, bind the parent chain and AdamW update clock."""
        metrics = json.loads(path.with_suffix('.json').read_bytes())
        records = [json.loads(s) for s in path.with_name(metrics['log']).read_text(encoding='utf8').splitlines()
                   if s.startswith('{')]
        net = self.net
        pins = self.inputs(path.parent, step)
        if (any(metrics.get(k) != pins.get(k) for k in ('parent_sha256', 'past_sha256'))
                or state['schema'] != net.spec or state['catalog_hash'] != net.catalog_hash
                or state['config'] != net.config or state['metadata'] != dict(
                    teacher_free=True, games=step['end'], used_past_style=False, used_past_ice_style=False,
                    belief_mode='shared', progress_schedule=dict(initial=0., fade=fixed['fade'], start=0),
                    used_progress=False, used_handicap=False)):
            raise ValueError('Width study checkpoint provenance changed')
        if any(t.dtype != net.get_parameter(name).dtype for name, t in state['model'].items()):
            raise ValueError('Width study parameter precision changed')
        net.load_state_dict(state['model'], strict=True)
        # Each epoch includes the final partial 16-step block group.
        epochs = [r['ppo'] for r in records if 'ppo' in r]
        updates = self.updates + sum(math.ceil(r['padding']['steps']['allocated'] / fixed['batch']) for r in epochs)
        labeled = sum('belief_brier' in r for r in epochs)
        belief_updates = set()
        optimizer = state['optimizer']
        expected = torch.optim.AdamW(net.parameters(), lr=step['lr'], fused=records[0]['device'] != 'cpu')
        if (optimizer['param_groups'] != expected.state_dict()['param_groups']
                or not optimizer['state'].keys() <= set(range(len(state['model'])))):
            raise ValueError('Width study AdamW group changed')
        for i, (name, param) in enumerate(net.named_parameters()):
            slot = optimizer['state'].get(i)
            # Batches without labels do not touch the belief head.
            belief = name.startswith('belief.')
            if slot is None and belief and not (self.belief_updates or labeled):
                continue
            if (not slot or set(slot) != {'step', 'exp_avg', 'exp_avg_sq'}
                    or any(slot[k].shape != param.shape or slot[k].dtype != param.dtype
                           for k in ('exp_avg', 'exp_avg_sq'))
                    or not 0 < slot['step'].item() <= updates
                    or not belief and slot['step'].item() != updates):
                raise ValueError(f'Width study AdamW history changed for {name}')
            if belief:
                belief_updates.add(slot['step'].item())
        # All belief parameters advance together. Exact per-minibatch label
        # counts aren't logged, but each labeled epoch has at least one step.
        n = next(iter(belief_updates), 0)
        advanced = n - self.belief_updates
        if (len(belief_updates) > 1 or not float(n).is_integer()
                or not labeled <= advanced <= (updates - self.updates if labeled else 0)):
            raise ValueError('Width study belief optimizer history changed')
        self.belief_updates = n
        self.updates, self.choices = updates, state['step']
        self.hashes[step['end']] = metrics['sha256']
