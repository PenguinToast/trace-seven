"""CPU validation before publishing a worker checkpoint.

Run from the unpacked training directory with ./bun available. STEP is the
number of completed iterations, or zero for the compact initial policy. The
controller must compare the returned digest to the bytes it downloads.
"""
import argparse
from contextlib import redirect_stderr
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import re
import sys

if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
from native_resume import Boundary


def check(plan_path, workload, checkpoint, step):
    plan = json.loads(plan_path.read_bytes())
    raw = workload.read_bytes()
    if (type(plan['version']) is not int or plan['version'] != 1
            or plan['lane'] not in ('scratch', 'imitation')
            or plan['teacher_free'] is not (plan['lane'] == 'scratch')
            or type(plan['rounds']) is not int or type(step) is not int or not 0 <= step <= plan['rounds']
            or not re.fullmatch('[0-9a-f]{64}', plan['initial'])
            or plan['workload'] != sha256(raw).hexdigest()
            or not isinstance(plan['flags'], list) or not all(isinstance(x, str) for x in plan['flags'])):
        raise ValueError('Invalid plan, workload or checkpoint step')

    # Parse the original recipe. Worker count and device are portable, and
    # no path supplied by the plan or checkpoint is executed or opened.
    with redirect_stderr(io.StringIO()):
        try:
            args = native.arguments(['workload', 'unused', *plan['flags'], '--audit-workers', '1'])
        except SystemExit:
            raise ValueError('Invalid training flags') from None
    if (args.iterations != plan['rounds'] or not getattr(args, 'resumable', False)
            or args.checkpoint or args.transfer or hasattr(args, 'resume')):
        raise ValueError('Expected a resumable recipe with fixed iteration count')
    schedule = json.loads(raw)
    if 'rounds' not in schedule:
        raise ValueError('Expected scheduled rounds')
    rounds = native.schedules(schedule, args.iterations, args.parallel)
    links = getattr(args, 'access_links', False)
    history = args.run_history or args.corp_text or links
    captions = args.captions or history
    subs = args.subroutines or captions
    spec = native.manual_schema('./bun', args.forced_passes, args.live_ice or subs,
                                subs, captions, history, args.corp_text, links, getattr(args, 'current_links', False),
                                getattr(args, 'structured_runs', False), getattr(args, 'linked_choices', False))
    args.device = 'cpu'
    if step == 0:
        data = checkpoint.read_bytes()
        digest = sha256(data).hexdigest()
        if digest != plan['initial']:
            raise ValueError('Wrong initial checkpoint')
        net, state = native.load(io.BytesIO(data), spec, 'cpu')
        if (state['metadata'].get('teacher_free') is not plan['teacher_free'] or net.config.get('route_features')
                or any(not torch.isfinite(t).all() for t in net.state_dict().values())):
            raise ValueError('Invalid initial weights or ancestry')
    else:
        digest = sha256(checkpoint.read_bytes()).hexdigest()
        args.resume, args.resume_sha256 = checkpoint, digest
        boundary = Boundary(args, raw)
        # The actual launcher rejects a completed schedule. For validation
        # only, allow its final cursor without changing the hashed recipe or
        # the number of rounds used to verify game counts and audit evidence.
        net, state = boundary.read(args, spec, rounds + [None] if step == len(rounds) else rounds)
        if (boundary.start != step or boundary.initial != plan['initial']
                or state['metadata']['teacher_free'] is not plan['teacher_free']):
            raise ValueError('Wrong checkpoint step, initial policy or lane')
        opt = native.native_optimizer(net, args.lr, args.action_attention_lr)
        boundary.restore(net, state, opt, np.random.default_rng(args.seed))
        # CPU restore deliberately leaves CUDA state untouched.
        if state['metadata']['resume']['device'] == 'cuda':
            cuda = boundary.cuda_rng
            if not (isinstance(cuda, torch.Tensor) and cuda.dtype == torch.uint8
                    and cuda.ndim == 1 and cuda.numel() >= 16 and cuda.is_contiguous()):
                raise ValueError('Missing CUDA generator state')
    native.check_mechanics_weight(args.mechanics_weight, net)
    return digest


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plan', type=Path)
    parser.add_argument('workload', type=Path)
    parser.add_argument('checkpoint', type=Path)
    parser.add_argument('step', type=int)
    paths = parser.parse_args()
    torch.set_num_threads(1)
    try:
        print(check(paths.plan, paths.workload, paths.checkpoint, paths.step))
    except Exception as exc:
        # Avoid echoing metadata, paths or pickle contents to remote logs.
        sys.exit(f'Checkpoint validation failed ({type(exc).__name__})')
