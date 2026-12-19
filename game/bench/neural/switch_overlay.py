"""E546. Alternate E470's combined implementation and stock across fresh E475 continuations.

The step index belongs to a learner, not a device or process. Interrupted
runs take their next mode from the authenticated prefix and cannot reset it.
"""
from copy import copy
from hashlib import sha256


SEEDS = {'switch-a': (809, 811), 'switch-b': (821, 823)}
MODES = (False, True, True, False, True, False, False, True)
SOURCE = '123b315ceaf11bf0bd807307f979503318b2f479ebc109be944bf2f5bcd92f14'


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def enabled(name, iteration):
    require(name in SEEDS and type(iteration) is int and 0 <= iteration < 40, 'Unknown switch period')
    return MODES[iteration//5] != (name == 'switch-b')


def inject(data):
    """Add E475 warm start and a per-update backend selector to the sealed E470 worker."""
    require(sha256(data).hexdigest() == SOURCE, 'Expected E470 combined learner')
    text = data.decode()
    edits = (
        ('    return model, ancestry\n', '    return model, ancestry, state\n'),
        ("    resume = getattr(args, 'resume', None)\n", """    import warm_rate
    from switch_overlay import Backend
    warm = warm_rate.admit(args, spec, raw, rounds)
    resume = getattr(args, 'resume', None)
"""),
        ('        model, teacher_free = initialize(args, spec, device)',
         '        model, teacher_free, parent_state = initialize(args, spec, device)'),
        ('    opt = native_optimizer(model, args.lr, attention_rate)',
         """    opt = native_optimizer(model, args.lr, attention_rate)
    warm_rate.restore(model, opt, parent_state, args, warm)
    treatment["warm_rate"] = warm
    del parent_state"""),
        ('    if boundary and not resume and boundary.initial != source_hash:',
         '    if source_hash != warm["parent"]["checkpoint"]:'),
        ('        timing = schedule.settings(args, i) if schedule else {}',
         '        timing = dict(schedule.settings(args, i), effective_lr=warm["rate"])'),
        ('    actor = None\n    if getattr(args, \'ordered_actor\', False):\n'
         '        from ordered_actor import attach\n        actor = attach(graphs, args, teacher_free)',
         '    backend = Backend(graphs, args, teacher_free)'),
        ('        info = dict(source, forced_passes=args.forced_passes,',
         """        graphs, actor, train_args, queued = backend.begin(i)
        info = dict(source, forced_passes=args.forced_passes,"""),
        ('        ordered = Ordered(args, resident, teacher_free)',
         '        ordered = Ordered(train_args, resident, teacher_free)'),
        ('metrics = ordered.run(epoch, model, opt, sequences, args, rng,',
         'metrics = ordered.run(epoch, model, opt, sequences, train_args, rng,'),
        ('dict(ordered_submit=submission, ordered_actor=actor_proof,',
         'dict(warm_rate=warm, ordered_submit=submission, ordered_actor=actor_proof,'),
    )
    for before, after in edits:
        require(text.count(before) == 1, 'Changed E470 hook '+before)
        text = text.replace(before, after)
    compile(text, 'native.py', 'exec')
    return text.encode()


class Backend:
    """Keep graph captures only while the same backend is in use."""
    def __init__(self, graphs, args, teacher_free):
        self.name = args.output.parent.name
        require(teacher_free is True and self.name in SEEDS and not hasattr(args, 'queued_ppo')
                and not hasattr(args, 'ordered_actor') and args.device in ('cpu', 'cuda')
                and bool(graphs) == (args.device == 'cuda'), 'Unexpected switch worker')
        self.args, self.stock, self.actor = args, graphs, None
        self.last = None
        if graphs:
            from ordered_actor import attach
            self.combined = dict(graphs)
            self.actor = attach(self.combined, args, teacher_free)
            self.fast_args = copy(args)
            self.fast_args.queued_ppo = True

    def begin(self, iteration):
        active = enabled(self.name, iteration)
        require(self.last is None or iteration == self.last+1, 'Nonconsecutive update')
        g = self.actor
        if g is not None:
            require(not g.ledger.games and not g.oom and not g.fast.fallback, 'Unfinished actor period')
            if self.last is not None and active != enabled(self.name, self.last):
                # Each backend can retain >3 GiB of graph-private pools. Both
                # together leave little space for a dynamic frame under the
                # collector's 26% limit. Keep the cumulative counters intact.
                g.fast.entries.clear()
                g.stock.entries.clear()
                from torch.cuda import empty_cache
                empty_cache()
        self.last = iteration
        if not active or g is None:
            return self.stock, None, self.args, False
        # Counts on the shared stock graph advanced while the fast graph was
        # unused. Charge those calls only to the ordinary periods.
        g.previous = [g.fast.replays, g.stock.replays, g.fallback]
        return self.combined, g, self.fast_args, True


def verify(log, name, iteration, *, smoke=False):
    import ordered_actor
    import ordered_submit
    mode = enabled(name, iteration) and not smoke
    require(log[-4]['iteration'] == iteration and log[-4]['teacher_free'] is True,
            'Changed switch iteration or ancestry')
    if not smoke:
        require(log[0]['verified'] == 432 and log[1]['oom'] == 0, 'Unverified switch batch')
    ordered_submit.verify(log, mode)
    return ordered_actor.verify(log, mode)
