"""E428. Adapt a private E367 worker to E406's three ordered PPO reductions.

Apply inject(name, data) to each of ORIGINAL before packaging. Keep E406's
menu_pointer, catalogue_bags and link_reduce beside this module. No alternate
actor, command line, checkpoint format, optimizer or scheduling path. Only
the package builder and the two-pass learner import the device code. On the
operator, verify(marker['log']) checks coverage on new or restored updates.
"""
from contextlib import contextmanager
from hashlib import sha256
from unittest.mock import patch


ORIGINAL = {
    'native.py': 'fcf66cd07cddd34d5b120b855812967886092ae88872db5798472be05c424607',
    'model.py': 'f1b7cd568bab0377eab4bc0580fbbd912e0227cda0e05ae7dfa08d0618e1bf5a',
    'resident.py': 'a606fa0e47dd59c9bb86ec3665ae72feaf50f4d3ece66213976f65a2b43fc9d9',
}


def _require(condition, reason):
    if not condition:
        raise ValueError('Ordered PPO: ' + reason)


def inject(name, data):
    """Byte-pinned, single-use offline source changes. No learner imports."""
    _require(name in ORIGINAL and sha256(data).hexdigest() == ORIGINAL[name], 'expected E367 '+name)
    edits = {
        'model.py': (
            ('                return padded[index.masked_fill_(invalid, len(padded))]',
             """                index.masked_fill_(invalid, len(padded))
                bags = getattr(self, '_catalogue_bags', None)
                if bags is not None:
                    return bags(padded, index, table.size(-1))
                return padded[index]"""),
            ('        address = pieces.view_as(pieces) if direct else F.pad(pieces, (0, 0, 1, 0))',
             """        menu = getattr(self, '_menu_pair', None) if training else None
        if menu and (reader or mode != 'padding' or compute_belief or registered or board_layout is not None
                     or readout_layout is not None or link_bounds is not None or pack_moves):
            raise ValueError('Menu pointers require ordinary dense padded PPO')
        address = None if menu else pieces.view_as(pieces) if direct else F.pad(pieces, (0, 0, 1, 0))"""),
            ("""            source = lookup(actions[:, :, 2].long())
            target = lookup(self.destinations(board, actions))""",
             """            if menu:
                source, target = menu(pieces, actions[:, :, 2].long(), self.destinations(board, actions))
            else:
                source = lookup(actions[:, :, 2].long())
                target = lookup(self.destinations(board, actions))""")),
        'resident.py': (
            ('        self.board = transfer(board)',
             """        from ordered_learner import inspect_links
        self.ordered_peaks = inspect_links(board, info)
        self.board = transfer(board)"""),),
        'native.py': (
            ('        staged = phase_end()',
             """        from ordered_learner import Ordered
        ordered = Ordered(args, resident, teacher_free)
        staged = phase_end()"""),
            ('                    metrics = epoch(model, opt, sequences, args, rng, rl=True, resident=resident, **options)',
             '                    metrics = ordered.run(epoch, model, opt, sequences, args, rng, rl=True, resident=resident, **options)'),
            ('        del resident, population',
             """        coverage = ordered.finish()
        del ordered, resident, population"""),
            ('dict(total_s=total, decisions_s=decisions/total',
             'dict(ordered_ppo=coverage, total_s=total, decisions_s=decisions/total')),
    }
    text = data.decode()
    for old, new in edits[name]:
        _require(text.count(old) == 1, 'missing hook in '+name)
        text = text.replace(old, new)
    compile(text, name, 'exec')
    return text.encode()


def inspect_links(board, info):
    """E364 guard on the complete CPU table, before any ordered kernels.

    Count null self-sends too. A repeated tail has its own address space.
    New padding slots only self-send. Never time a silent fallback.
    """
    import numpy as np
    _require(board.ndim == 2 and board.shape[1] == 32 and board.dtype == np.int16
             and info.ndim == 2 and info.shape[1] == 6 and info.dtype == np.int64
             and board.flags.c_contiguous and info.flags.c_contiguous
             and board.flags.aligned and info.flags.aligned
             and len(info) and len(board) > 1 and not board[0].any(), 'invalid staging tables')
    starts, sizes = info[:, 0], info[:, 1]
    _require(starts[0] == 1 and sizes.min() >= 1 and sizes.max() <= 32767
             and np.array_equal(starts[1:]-starts[:-1], sizes[:-1])
             and int(starts[-1]) + int(sizes[-1]) == len(board), 'incorrect board extents')
    peaks = [0, 0]
    for start in range(0, len(info), 8192):
        first = starts[start:start+8192]
        ends = first + sizes[start:start+8192]
        base = first[0]
        for k in (0, 1):
            links = board[base:ends[-1], 20+k]
            sources = np.flatnonzero(links)
            rows = np.searchsorted(ends, base + sources, side='right')
            targets = links[sources]
            _require(not np.any((targets < 1) | (targets > ends[rows]-first[rows])),
                     'link outside its observation')
            counts = np.bincount(first[rows] + targets - 1 - base, minlength=len(links))
            counts += links == 0
            peaks[k] = max(peaks[k], int(counts.max()))
    return peaks


def _fallback(peaks, maxima):
    # E367 allows int16 widths. A 1024-step batch with more than 256 slots
    # may exceed the catalogue's 18-bit ordinal or the link kernel width.
    _require(type(maxima) is list and len(maxima) == 2
             and all(type(n) is int and 1 <= n <= 32767 for n in maxima)
             and type(peaks) is list and len(peaks) == 2
             and all(type(n) is int and 1 <= n <= maxima[0] for n in peaks), 'invalid stage bounds')
    if max(maxima) > 256:
        return 'dense'
    return 'links' if max(peaks) >= 32 else 'none'


def _pass(counts, metrics, record):
    """Count each forward/backward pair once, including the final short minibatch."""
    _require(type(counts) is dict and counts.keys() == {'forward', 'backward', 'board', 'actions'}
             and all(type(n) is int and n > 0 for n in counts.values()), 'invalid coverage')
    padding = metrics['padding']
    allocated = padding['steps']['allocated']
    observations = record['observations']
    _require(type(allocated) is int and allocated >= observations and allocated % 16 == 0
             and metrics['steps'] == padding['steps']['live'] == observations
             and counts['forward'] == counts['backward'] == (allocated+1023)//1024
             and all(counts[k] == padding[k]['allocated'] and counts[k] % 16 == 0
                     and allocated+16*(width-1) <= counts[k] <= width*allocated
                     and observations+width-1 <= padding[k]['live'] <= min(counts[k], width*observations)
                     for k, width in zip(('board', 'actions'), record['maxima'], strict=True)),
             'incomplete PPO coverage')
    return allocated, padding['board']['live'], padding['actions']['live'], metrics['choices']


def _check(record, epochs):
    _require(type(record) is dict and record.keys() == {'observations', 'peaks', 'passes', 'maxima', 'fallback'}
             and type(record['observations']) is int and record['observations'] > 0
             and record['fallback'] == _fallback(record['peaks'], record['maxima'])
             and type(record['passes']) is list and len(record['passes']) == len(epochs) == 2,
             'invalid stage or missing pass')
    first, second = (_pass(counts, metrics, record)
                     for counts, metrics in zip(record['passes'], epochs, strict=True))
    _require(first == second, 'changed live population between passes')
    return record


def verify(log):
    """Check one complete ready marker's log after ordinary queue audit checks."""
    _require(type(log) is list and len(log) in (5, 6) and all(type(row) is dict for row in log)
             and 'total_s' in log[-1] and log[-1].get('ppo_no_prefill') is True and 'ordered_ppo' in log[-1]
             and not any('ordered_ppo' in row for row in log[:-1])
             and all(row.keys() == {'ppo'} and row['ppo']['choices'] == log[-4]['decisions']
                     for row in log[-3:-1]), 'expected two ordered PPO passes and one timer')
    return _check(log[-1]['ordered_ppo'], [r['ppo'] for r in log[-3:-1]])


@contextmanager
def _links(net, fallback):
    """Use E364's staged link primitive without repeating the CPU proof on device."""
    import torch
    import link_reduce as links
    _require(links.WIDE == 32 and links.WIDTH == 48, 'changed link kernel')
    counts = dict(forward=0, backward=0, board=0, actions=0)

    class Delivery(torch.autograd.Function):
        @staticmethod
        def forward(ctx, x, dest):
            ctx.save_for_backward(dest)
            return links._cuda(x, dest, False) if x.is_cuda else links._cpu(x, dest)

        @staticmethod
        @torch.autograd.function.once_differentiable
        def backward(ctx, grad):
            dest, = ctx.saved_tensors
            counts['backward'] += 1
            return (links._cuda(grad, dest, True) if grad.is_cuda else links._pull(grad, dest)), None

    def menus(module, args):
        actions = args[2]
        _require(actions.ndim == 3 and actions.size(2) == 36
                 and (fallback == 'dense' or actions.size(0)*actions.size(1) <= 1 << 18),
                 'unexpected menu layout')
        counts['actions'] += actions.size(0)*actions.size(1)

    if fallback != 'none':
        # Leave Policy._members itself untouched. Count its actual input and
        # gradient without changing the graph's native scatter accumulation.
        def backward(grad):
            counts['backward'] += 1

        def sent(module, args, x):
            counts['forward'] += 1
            counts['board'] += x.size(0)*x.size(1)
            x.register_hook(backward)

        with net.register_forward_pre_hook(menus), net.send.register_forward_hook(sent):
            yield counts
        return

    def members(pieces, board, offsets=None, prefix=0, link_bounds=None):
        _require(offsets is None and not prefix and link_bounds is None and board.ndim == 3
                 and board.size(2) == 32 and board.shape[:2] == pieces.shape[:2]
                 and 0 < len(board) <= 1024 and 0 < board.size(1) <= 256, 'unexpected board layout')
        x = net.send(pieces)
        _require(x.dtype in (torch.bfloat16, torch.float32) and x.size(2) == links.WIDTH
                 and x.device == board.device, 'unexpected link payload')
        counts['forward'] += 1
        counts['board'] += x.size(0)*x.size(1)
        inbox = Delivery.apply(x, board[:, :, 20:22].to(torch.int32).contiguous())
        return net.local_norm(pieces + net.receive(inbox))

    with net.register_forward_pre_hook(menus), patch.object(net, '_members', members):
        yield counts


class Ordered:
    """One verified resident rollout. Install the three hooks only inside epoch_scope."""
    def __init__(self, args, resident, teacher_free):
        _require(teacher_free is True and args.stream_audit and args.audit_workers > 0
                 and args.epochs == 2 and args.length == 16 and args.batch == 1024
                 and args.profile and args.bucket and args.current_links and args.forced_passes
                 and args.belief_mode == 'none' and getattr(args, 'ppo_no_prefill', False)
                 and getattr(args, 'catalogue_padding', False) and not getattr(args, 'queued_ppo', False)
                 and resident is not None and resident.length == 16 and not resident.share_board
                 and not resident.bound_links and resident.labels is None and resident._counts is None
                 and not getattr(resident, 'shared_registration', 0), 'expected audited dense Scratch PPO')
        self.resident = resident
        peaks = resident.ordered_peaks
        maxima = [len(resident.bpos), len(resident.apos)]
        self.record = dict(observations=len(resident.info), peaks=peaks, maxima=maxima,
                           fallback=_fallback(peaks, maxima), passes=[])
        self.epochs = []

    def run(self, epoch, net, opt, sequences, args, rng, *, rl, resident):
        import torch
        import catalogue_bags
        import menu_pointer
        _require(rl and len(self.epochs) < 2 and opt is not None and resident is self.resident
                 and sequences is resident.sequences and net.spec.get('profile') == 'manual-compact-9-pass'
                 and net.linked and net.width == 192 and net._index_mode == 'padding'
                 and not hasattr(net, '_menu_pair') and not hasattr(net, '_catalogue_bags')
                 and not getattr(net, '_pointer_read', None) and net.device.type in ('cpu', 'cuda')
                 and torch.are_deterministic_algorithms_enabled()
                 and not torch.is_deterministic_algorithms_warn_only_enabled()
                 and not torch.utils.deterministic.fill_uninitialized_memory, 'unexpected epoch settings')
        net.train()  # As in learning.epoch, before checking catalogue_reads.
        fallback = self.record['fallback']
        with _links(net, fallback) as counts:
            if fallback == 'dense':
                metrics = epoch(net, opt, sequences, args, rng, rl=True, resident=resident)
            else:
                with catalogue_bags.catalogue_reads(net) as bags, menu_pointer.menu_reads(net) as menus:
                    metrics = epoch(net, opt, sequences, args, rng, rl=True, resident=resident)
                _require(counts == menus == bags, 'different link, menu and catalogue coverage')
        _pass(counts, metrics, self.record)
        self.record['passes'].append(counts)
        self.epochs.append(metrics)
        return metrics

    def finish(self):
        return _check(self.record, self.epochs)
