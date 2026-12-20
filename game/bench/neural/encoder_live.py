"""Stage one independently verified rollout for both passes of grouped PPO."""
from copy import copy
from hashlib import sha256
import os
from pathlib import Path

import torch

from encoder_graph import Plan
from encoder_pack import Layout
from stream_fixture import require


# The two builds of bench/rust/union_pack.rs used by the E631 replay.
LIBRARIES = {
    'nt': '0b6ad2b5dc77df45320f92ff3e16248dd8004e91ef33d95b5b4c4fe147151ce0',
    'posix': '7da3a1e44de3eb871e3d0b6355de22e240ca8d672a5db71c2ebfce64bb117a56',
}


def check(args, net, teacher_free):
    """Reject any objective or architecture the captured forward would bypass."""
    require(teacher_free is True and net.config == dict(width=192, depth=3, mechanics=True)
            and net.spec['profile'] == 'manual-compact-9-pass' and tuple(net._board_reads) == (0, 2)
            and net.linked and not net._pack_moves and args.audit_workers > 0 and not args.reference
            and args.epochs == 2 and args.length == 16 and args.batch == 1024 and args.resident
            and args.bucket and args.profile and args.belief_mode == 'none' and not args.pack_readout
            and args.mechanics_weight == .2 and args.action_attention_lr is None and not args.pump_gae
            and getattr(args, 'queued_ppo', False) and getattr(args, 'catalogue_padding', False)
            and not any(hasattr(args, k) for k in ('critic_loss', 'runner_critic', 'decision_critic',
                        'freeze_board', 'block_sample', 'paired_actor', 'uncertainty_gae', 'robust_actor'))
            and (not args.bf16 or net.device.type == 'cuda' and torch.cuda.is_bf16_supported()),
            'Shared encoder needs audited, queued, two-pass compact 9 Scratch PPO with catalogue padding')
    path = os.environ.get('TRACE7_ENCODER_LIBRARY')
    require(path and Path(path).is_absolute(), 'Set TRACE7_ENCODER_LIBRARY to the absolute layout library path')
    library = Path(path).resolve(strict=True)
    require(sha256(library.read_bytes()).hexdigest() == LIBRARIES[os.name], 'Unexpected encoder library')
    return library


def upload(host, device):
    """Share the CPU schedule and upload the tables once, with no second staging event."""
    require(host.device.type == 'cpu' and host.labels is None and host._counts is None
            and not host.share_board and not host.bound_links and not getattr(host, 'shared_registration', 0),
            'Expected ordinary host rollout without labels')
    cache = copy(host)
    cache.device = torch.device(device)
    for key, value in vars(host).items():
        if torch.is_tensor(value):
            setattr(cache, key, value.to(cache.device))
    return cache


def stage(host, device, args, library):
    cache = upload(host, device)
    return cache, Plan(Layout(host, cache, library), args, cache.device.type == 'cuda')


def finish(plan, opt, observations, decisions, passes):
    """Release captured gradient buffers before checkpointing or yielding a GPU."""
    report = plan.report()
    require(len(passes) == 2 and all(p['steps'] == observations and p['choices'] == decisions for p in passes)
            and report['eligible'] + report['dynamic'] == sum(p['batches'] for p in passes)
            and report['readout'] >= sum(p['padding']['actions']['allocated'] for p in passes)
            and (0 < report['captures'] <= min(3, report['eligible'])
                 if plan.capture and report['eligible'] else report['captures'] == 0),
            'Incomplete shared encoder training update')
    opt.zero_grad(set_to_none=True)
    plan.graphs.clear()
    return dict(**report, projected=plan.packed,
                dense=sum(p['padding'][k]['allocated'] for p in passes for k in ('board', 'actions')))
