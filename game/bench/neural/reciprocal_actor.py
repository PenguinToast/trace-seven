"""Use a pinned Scratch peer for one opposing seat on every deal in a crossed update.

Both seats remain on the simulation, audit and recovery tapes. The caller
selects the learner's rows after final verification and owns graph counters.
"""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

import torch

from inference import RolloutGraphs
from lagged_actors import use_opponent
from lagged_credit import identify, local_roles
from ordered_actor import Session
from stream_fixture import require


def _weights(path, expected, live):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == expected, 'Changed reciprocal peer')
    state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] is True and state['schema'] == live.spec
            and state['config'] == live.config and state['catalog_hash'] == live.catalog_hash,
            'Expected a matching Scratch policy and printed catalog')
    weights, target = state['model'], live.state_dict()
    # Strict loading would still silently convert a wrong source dtype.
    require(weights.keys() == target.keys() and all(
        torch.is_tensor(t) and t.shape == target[k].shape and t.dtype == target[k].dtype
        and torch.isfinite(t).all() for k, t in weights.items()), 'Invalid reciprocal weights')
    return weights


class CrossActor:
    def __init__(self, args, play):
        require(args.shared_encoder and args.packed_rollout and args.stream_audit
                and args.audit_workers > 0 and args.repair_mismatches and not args.reference,
                'Crossed play requires audited packed Scratch training')
        self.args, self.play = args, play
        self.live = self.stock = self.rival = self.graph = self.source = None

    def _refresh(self, model, stock, path, digest):
        weights = _weights(path, digest, model)
        if self.rival is None:
            # Copying the module avoids random initialization or a device RNG fork.
            self.live, self.stock = model, stock
            self.rival = deepcopy(model).eval().requires_grad_(False)
            if stock is not None:
                self.graph = RolloutGraphs(self.rival, stock.bf16, compact=stock.compact, lean=stock.lean)
        # Captures refer to the original parameter storage. Update in place
        # and clear both the model's and the graph's cached card projections.
        self.rival.load_state_dict(weights, strict=True, assign=False)
        self.rival.eval()
        if self.graph is not None:
            self.graph.invalidate_catalog()

    def play_cross(self, peer_path: Path, peer_sha: str, roles: tuple[str, ...],
                   settings, jobs, networks, *, simulator, graphs, **kw):
        require(type(roles) is tuple and roles and all(s in ('corp', 'runner') for s in roles)
                and set(networks) == {'net'} and kw['sample'] and kw['record'] and kw['packed_rollout']
                and not kw.get('pipeline') and kw.get('early_frame') is None
                and settings.get('workers', 1) == 1, 'Expected one peer seat per deal and one packed driver')
        model = networks['net']
        stock = None
        if graphs is None:
            require(model.device.type == 'cpu' and self.args.device == 'cpu', 'Missing live actor graphs')
        else:
            require(set(graphs) == {'net'} and isinstance(graphs['net'], Session)
                    and not graphs['net'].ledger.games, 'Expected an idle ordered actor')
            stock = graphs['net'].stock
            require(stock.net is model and stock.bf16 == self.args.bf16 == settings.get('bf16', False)
                    and stock.compact and not stock.lean, 'Changed stock graph or precision')
        require(self.rival is None or (model is self.live and stock is self.stock),
                'Changed learner or stock graph')
        seats = local_roles(jobs, roles)
        ids = [j['index'] for j in jobs]
        source = (peer_path, peer_sha, roles, settings['seed'])
        if simulator.shadow:
            require(not simulator.reference and simulator.retry is None and ids == list(range(len(roles))),
                    'Expected original cross-play deal order')
            self.source = None
            self._refresh(model, stock, peer_path, peer_sha)
        else:
            # A TS replacement reuses the loaded snapshot even if a newer
            # checkpoint was published. Only its seat histories start fresh.
            require(simulator.reference and simulator.retry == ids and source == self.source,
                    'Changed peer, roles or deal indices during recovery')
        kw['record_order'] = True
        with use_opponent(self.rival, self.graph, seats):
            results, tapes = self.play(settings, jobs, networks, simulator=simulator,
                                       graphs={'net': stock} if stock is not None else None, **kw)
        require(stock is None or not (stock.oom or self.graph.oom), 'Reciprocal actor graph allocation failed')
        identify(jobs, results, tapes, seats)
        self.source = source
        return results, tapes
