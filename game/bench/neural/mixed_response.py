"""A matched Corp-only control for the two fixed-Runner response trials.

Use the sealed response workload, AdamW start, two passes, audit and checkpoint
chain. Replace only the frozen Runner dispatch. Replicates 0 and 1 swap A1
and B0 on every deal, including games replayed by the independent referee.
"""
from io import BytesIO
import json
from types import FunctionType, SimpleNamespace

import torch

import mixed_forward as mix
import response_plan as plan
import response_trial as base
from response_plan import canonical, digest, require
from response_trial import trial


def _bind(fn, **changes):
    """Keep the sealed single-rival functions intact, even on the operator."""
    require(changes.keys() <= set(fn.__code__.co_names), 'Changed response interface')
    copy = FunctionType(fn.__code__, dict(fn.__globals__, **changes), fn.__name__, fn.__defaults__)
    copy.__kwdefaults__ = fn.__kwdefaults__
    return copy


def assignment(spec, parent, replicate, smoke, *, folder=plan.BASE):
    first = base.assignment(spec, parent, 'a1', smoke, folder=folder)
    second = base.assignment(spec, parent, 'b0', smoke, folder=folder)
    require(dict(first, runner=second['runner']) == second
            and len({first['parent'], first['runner'], second['runner']}) == 3,
            'Changed mixed response parents')
    schedule = mix.schedule_hash(first['seed'], replicate, games=plan.SMOKE[1] if smoke else mix.GAMES,
                                 updates=first['updates'])
    return dict(first, second_runner=second['runner'], replicate=replicate, schedule_sha256=schedule)


def _mask(binding, i):
    return mix.assignment(binding['seed'], i, binding['replicate'],
                          games=plan.SMOKE[1] if binding['smoke'] else mix.GAMES)


def _receipt(row, bound, i):
    require(canonical(row['binding']) == canonical(bound)
            and row['checkpoint'] not in (bound['runner'], bound['second_runner'], bound['parent'])
            and row['proof'].get('mask_sha256') == digest(canonical(_mask(bound, i))),
            'Changed mixed assignment or wrong response weights')


class MixedResponse(base.Response):
    def begin(self, args, net, opt, rng, graphs, boundary, rounds, teacher_free, treatment, library):
        mix.validate_rounds(rounds, games=trial.GAMES)
        super().begin(args, net, opt, rng, graphs, boundary, rounds, teacher_free, treatment, library)
        raw = self.target.with_name('b0.pt').read_bytes()
        require(digest(raw) == self.binding['second_runner'], 'Changed second Runner')
        # Loading a model first constructs CPU parameters. Leave the learner's
        # RNG stream exactly where the single-rival path left it on restart.
        with torch.random.fork_rng(devices=[]):
            peer, state = base.model.load(BytesIO(raw), net.spec, net.device)
        require(state['metadata']['teacher_free'] is True and state['step'] == 480
                and peer.spec == net.spec and peer.config == net.config, 'Wrong second Runner provenance')
        self.second = peer.eval().requires_grad_(False)
        self.second_graph = trial.native.RolloutGraphs(
            self.second, args.bf16, compact=args.compact_graphs) if graphs else None

    def play(self, settings, jobs, nets, *, simulator, graphs, **kw):
        mask = _mask(self.binding, self.index)

        def dispatch(peer, graph, roles):
            require(peer is self.peer and graph is self.graph and roles == ('runner',)*len(jobs),
                    'Expected both fixed Runners')
            if simulator.shadow and self.second_graph:
                self.second_graph.invalidate_catalog()
            return mix.use_mixed((peer, self.second), (graph, self.second_graph), jobs, mask)

        play = _bind(trial.Specialists.play, use_opponent=dispatch)
        results, tapes = play(self, settings, jobs, nets, simulator=simulator, graphs=graphs, **kw)
        require(not self.second_graph or not self.second_graph.oom, 'Second Runner graph allocation failed')
        mix.tag(jobs, tapes, mask)
        return results, tapes

    def update(self, i, prepared, results, trajectories, sim, checked, start):
        # The final pair list includes any replacements. Check it before PPO
        # and include its mask hash in the same commitment as all actions.
        def partition(prepared, results, tapes, sim, checked):
            mask_hash = mix.verify(tapes, _mask(self.binding, i))
            groups, proof = trial.partition(prepared, results, tapes, sim, checked)
            return groups, dict(proof, mask_sha256=mask_hash)

        local = SimpleNamespace(**dict(vars(trial), partition=partition))
        update = _bind(base.Response.update, trial=local)
        update(self, i, prepared, results, trajectories, sim, checked, start)


def run(root, spec, parent, replicate, output, exe, *, smoke=False, restart=None):
    """Run one isolated segment and return the final checkpoint digest."""
    bound = assignment(spec, parent, replicate, smoke, folder=root)

    def select(schedule, origin, rival, tiny, *, folder):
        require((schedule, origin, rival, tiny, folder) == (spec, parent, 'a1', smoke, root),
                'Changed mixed response launch')
        return bound

    launch = _bind(base.run, assignment=select, Response=MixedResponse)
    endpoint = launch(root, spec, parent, 'a1', output, exe, smoke=smoke, restart=restart)
    require(trial.digest(root/'b0.pt') == bound['second_runner'], 'Changed second Runner after launch')
    return endpoint


def resume(root, spec, parent, replicate, receipt, pin, *, smoke=False):
    """Use a verified nonterminal receipt. Native restore rechecks the full recipe and RNG."""
    raw = receipt.read_bytes()
    require(digest(raw) == pin, 'Changed mixed response publication')
    row = json.loads(raw)
    bound = assignment(spec, parent, replicate, smoke, folder=root)
    i = row['index']
    require(type(i) is int and 0 <= i < bound['updates']-1 and receipt.name == f'{i:04d}.response.json',
            'Wrong mixed response segment')
    _receipt(row, bound, i)
    checkpoint = receipt.with_name(f'{i:04d}.pt')
    data = checkpoint.read_bytes()
    require(digest(data) == row['checkpoint'], 'Unverified mixed response checkpoint')
    meta = torch.load(BytesIO(data), weights_only=True, map_location='cpu')['metadata']
    require(meta['specialist'] == 'corp' and meta['teacher_free'] is True
            and canonical(meta['response']) == canonical(bound) and meta['response_chain'] == row['chain']
            and meta['resume']['next_iteration'] == i+1 and meta['proof'] == row['proof'],
            'Mismatched mixed response receipt and checkpoint')
    return checkpoint, row['checkpoint']


def verify_prefix(root, schedule, origin, replicate, folder, count, *, smoke=False):
    """Operator-only verification of the exact masks, audit, update chain and AdamW age."""
    import response_results as results

    bound = assignment(schedule, origin, replicate, smoke, folder=root)

    def check(row, i, spec, actions, actual):
        _receipt(row, bound, i)
        return results.check_audit(row, i, spec, actions, actual)

    validate = _bind(results.verify_prefix, assignment=assignment, check_audit=check)
    checked = validate(root, schedule, origin, replicate, folder, count, smoke=smoke)
    checked['training'].update({k: bound[k] for k in ('second_runner', 'replicate', 'schedule_sha256')})
    return checked


def verify(root, schedule, origin, replicate, folder, *, smoke=False):
    """Admit a completed trial only at the registered horizon."""
    count = plan.SMOKE[0] if smoke else plan.ROUNDS
    return verify_prefix(root, schedule, origin, replicate, folder, count, smoke=smoke)
