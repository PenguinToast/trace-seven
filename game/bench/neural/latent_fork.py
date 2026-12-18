"""In-memory warm starts for controlled Scratch latent and depth comparisons.

Use net, state = fork(parent, latent_tokens=16, depth=6) on an already
verified CPU checkpoint. Move net before restoring AdamW from state. Record
the parent digest, settings and seed in the driver's experiment plan.
This module has no checkpoint I/O and preserves the parent's metadata.

Uniform replication by r leaves the latent mean, normalized attention and
thus recurrent inputs unchanged in exact arithmetic. A replica receives 1/r
of its original query gradient. Scale its AdamW moments by 1/r and 1/r²
respectively. Added blocks start as identities via zero output projections
in both residual branches. Their optimizer state starts fresh. Depth growth
defaults to two board reads, with explicit alternating reads also possible.
Existing reads must stay unchanged. Use 8 tokens for depth-only comparisons.

Exact copies would stay symmetric in ideal training. Optionally arm
split_after_step once on the newly forked optimizer before its first update.
Opposite perturbations within each sibling pair leave the first rollout
untouched. Never rearm on resume. Keep a zero perturbation control.
Attention kernels and reduction precision can still change sampled games.
Measure drift on fixed observations and compare trajectory hashes separately.
Adam epsilon and the global gradient norm under clipping can also change
updates even without an explicit split.
"""
from copy import deepcopy
import math
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Block, Policy


def _seed(seed):
    if type(seed) is not int or not 0 <= seed < 2**63:
        raise ValueError('Use a nonnegative 63-bit initialization seed')
    return seed


def _validate(checkpoint, *, relation=False):
    if set(checkpoint) != {'schema', 'config', 'model', 'catalog_hash', 'optimizer', 'metadata', 'step'}:
        raise ValueError('Expected a standard policy checkpoint without additional heads')
    meta, spec, cfg = checkpoint['metadata'], checkpoint['schema'], checkpoint['config']
    if (meta.get('teacher_free') is not True or meta.get('inference_only') or 'average' in meta
            or type(meta.get('games')) is not int or meta['games'] <= 0
            or type(checkpoint['step']) is not int or checkpoint['step'] <= 0):
        raise ValueError('Expected a trained, teacher-free Scratch parent')
    if ('relation_fork' in meta) != relation or ('relation_attention' in cfg) != relation:
        raise ValueError('Unexpected relation attention checkpoint')
    allowed = {'width', 'depth', 'mechanics', 'depth_layout', 'latent_tokens'}
    if relation:
        allowed.add('relation_attention')
    if (spec.get('version') != 2 or 'profile' in spec
            or spec.get('dimensions') != dict(state=48, board=32, actions=36)
            or set(cfg) - allowed
            or cfg.get('latent_tokens', 8) != 8):
        raise ValueError('Expected a full v2 parent with eight learned latent tokens')


def _check_tensor(t, p):
    if (not isinstance(t, torch.Tensor) or t.device.type != 'cpu' or t.shape != p.shape
            or t.dtype != torch.float32 or not torch.isfinite(t).all()):
        raise ValueError('Expected matching finite, float32 CPU tensors')


def _check_model(parent, checkpoint):
    if checkpoint['catalog_hash'] != parent.catalog_hash:
        raise ValueError('Changed card catalog')
    weights = checkpoint['model']
    if list(weights) != list(parent.state_dict()):
        raise ValueError('Unexpected parent parameter order')
    for name, value in parent.state_dict().items():
        _check_tensor(weights[name], value)


def _optimizer(parent, child, state, copies):
    """AdamW IDs are positional. Inserting blocks shifts the GRU and readout."""
    names = list(dict(parent.named_parameters()))
    slots = {name: i for i, (name, _) in enumerate(child.named_parameters())}
    if (not isinstance(state, dict) or len(state.get('param_groups', ())) != 1
            or state['param_groups'][0].get('params') != list(range(len(names)))
            or set(state.get('state', {})) != set(range(len(names)))):
        raise ValueError('Expected one complete, ordered AdamW parameter group')
    group = deepcopy(state['param_groups'][0])
    if 'param_names' in group:
        if group['param_names'] != names:
            raise ValueError('Unexpected AdamW parameter names')
        group['param_names'] = list(slots)
    group['params'] = list(slots.values())
    powers = dict(exp_avg=1, exp_avg_sq=2)
    if group.get('amsgrad'):
        powers['max_exp_avg_sq'] = 2
    restored = {}
    for i, (name, p) in enumerate(parent.named_parameters()):
        slot = state['state'][i]
        step = slot.get('step')
        if (set(slot) != {'step', *powers} or not isinstance(step, torch.Tensor)
                or step.device.type != 'cpu' or step.ndim or not torch.isfinite(step)
                or step.item() <= 0 or not float(step).is_integer()):
            raise ValueError('Expected a populated AdamW history')
        new = dict(step=step.clone())
        for key, power in powers.items():
            value = slot[key]
            _check_tensor(value, p)
            if power == 2 and (value < 0).any():
                raise ValueError('Negative AdamW second moment')
            if name == 'queries' and copies != 1:
                new[key] = value.repeat_interleave(copies, 0).div_(copies ** power)
            else:
                new[key] = value.clone()
        restored[slots[name]] = new
    return dict(state=restored, param_groups=[group])


@torch.no_grad()
def fork(checkpoint, *, latent_tokens=8, depth=None, depth_layout=None, seed=17):
    """Return an independent CPU Policy and checkpoint, preserving provenance."""
    _validate(checkpoint)
    cfg = checkpoint['config']
    old_depth = cfg['depth']
    if depth is None:
        depth = old_depth
    if (type(depth) is not int or depth < old_depth
            or type(latent_tokens) is not int or latent_tokens not in (8, 16, 32)):
        raise ValueError('Choose 8, 16 or 32 latents and keep or increase the depth')
    if depth_layout is None:
        depth_layout = 'two-read' if depth > old_depth else cfg.get('depth_layout', 'alternating')
    copies = latent_tokens // 8
    spec = deepcopy(checkpoint['schema'])
    with torch.random.fork_rng(devices=[]):
        # Seed just the CPU generator. A wider bank must not change the random
        # values of the added blocks or advance the trainer's RNG.
        torch.random.default_generator.manual_seed(_seed(seed))
        parent = Policy(spec, **cfg)
        _check_model(parent, checkpoint)
        weights = checkpoint['model']
        child = Policy(spec, **dict(cfg, depth=depth, depth_layout=depth_layout, latent_tokens=latent_tokens))
        if tuple(i for i in child._board_reads if i < old_depth) != tuple(parent._board_reads):
            raise ValueError('Cannot change which parent blocks read the board')
        torch.random.default_generator.manual_seed(seed)
        for i in range(old_depth, depth):
            block = child.blocks[i] = Block(child.width)
            for projection in (block.out, block.ff[-1]):
                projection.weight.zero_()
                projection.bias.zero_()
    expanded = child.state_dict()
    expanded.update(weights)
    expanded['queries'] = weights['queries'].repeat_interleave(copies, 0)
    child.load_state_dict(expanded)
    optimizer = _optimizer(parent, child, checkpoint['optimizer'], copies)
    return child, dict(schema=spec, config=dict(child.config), catalog_hash=child.catalog_hash,
                       model=child.state_dict(), optimizer=optimizer, step=checkpoint['step'],
                       metadata=deepcopy(checkpoint['metadata']))


def split_after_step(net, optimizer, *, fraction, seed):
    """Arm one centered split of RMS fraction per original query. Zero is off."""
    if type(fraction) not in (int, float) or not 0 <= fraction <= 1:
        raise ValueError('Use a finite split fraction in [0, 1]')
    if not fraction:
        return None
    q = net.queries
    if (q.size(0) not in (16, 32) or not isinstance(optimizer, torch.optim.AdamW)
            or q not in optimizer.state or 'step' not in optimizer.state[q]):
        raise ValueError('Restore AdamW on the expanded policy before scheduling the split')
    groups = q.detach().cpu().view(8, -1, net.width)
    first = groups[:, :1]
    if not torch.equal(first.expand_as(groups), groups):
        raise ValueError('Expected exactly duplicated queries before the first update')
    rng = torch.Generator(device='cpu').manual_seed(_seed(seed))
    directions = torch.randn(8, groups.size(1) // 2, net.width, generator=rng)
    directions = torch.nn.functional.normalize(directions, dim=-1)
    directions.mul_(first.norm(dim=-1, keepdim=True) * fraction)
    noise = torch.stack((directions, -directions), 2).reshape_as(q).to(q)

    @torch.no_grad()
    def perturb(_optimizer, _args, _kwargs):
        handle.remove()
        if q.grad is None:
            raise RuntimeError('Expected a policy update before splitting queries')
        q.add_(noise)

    handle = optimizer.register_step_post_hook(perturb)
    return handle


@torch.no_grad()
def drift(parent, child, state, board, actions, hidden):
    """Report maximum absolute FP32 differences on one matched encoded batch."""
    a, b = [net(state, board, actions, hidden) for net in (parent, child)]
    legal = actions[:, :, 1] != 0
    if not legal.any(1).all() or any(not torch.equal(x[0].isneginf(), ~legal) for x in (a, b)):
        raise ValueError('Expected identical, nonempty legal menus')
    result = dict(changed_top=int((a[0].argmax(1) != b[0].argmax(1)).sum()))
    for key, x, y in zip(('logits', 'value', 'belief', 'history'), a, b, strict=True):
        diff = x[legal] - y[legal] if key == 'logits' else x - y
        result[key] = float(diff.abs().max())
        if not math.isfinite(result[key]):
            raise ValueError('Nonfinite prediction difference')
    return result
