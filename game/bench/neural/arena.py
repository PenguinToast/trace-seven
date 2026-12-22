"""Batch independent headless matches, keeping recurrent memory private to each seat."""
import json
import random
from contextlib import ExitStack
from inspect import unwrap
from time import perf_counter

import numpy as np
import torch

from collect import sim_command
from model import state_width, COMPACT_PROFILES, TEXT_PROFILE, Policy, batch_rows, history_profile
from wire import words
from workers import WorkerPool, rollout


def _draws(seats, generators):
    # Draw in seat order, independent of the number and sizes of other menus.
    # A separate stream per seat also keeps policy randomness out of the deal.
    draws = np.fromiter((generators[key].getrandbits(24) for key in seats), dtype=np.float32)
    draws *= 2. ** -24
    return draws


def _sample(logp, seats, generators, draws=None):
    if draws is None:
        draws = _draws(seats, generators)
    cdf = np.exp(logp).cumsum(axis=1)
    total = cdf[:, -1]
    if not np.isfinite(total).all():
        raise ValueError('Invalid policy distribution')
    # The sum can differ from 1 by rounding. Never select trailing padding.
    threshold = np.minimum(total * draws, np.nextafter(total, np.float32(0)))
    return (cdf <= threshold[:, None]).sum(axis=1).tolist()


class _Readback:
    """One packed frame in flight. Synchronize before reading or reusing it."""

    def __init__(self, device):
        self.event = torch.cuda.Event() if device.type == 'cuda' else None
        self.host = None

    def start(self, scores):
        n = scores.numel()
        if self.host is None or self.host.numel() < n:
            self.host = torch.empty(1 << (n - 1).bit_length(), dtype=scores.dtype,
                                    device='cpu', pin_memory=self.event is not None)
        frame = self.host[:n].view(scores.shape)
        frame.copy_(scores, non_blocking=self.event is not None)
        if self.event is not None:
            self.event.record(torch.cuda.current_stream(scores.device))
        return frame

    def wait(self):
        if self.event is not None:
            self.event.synchronize()


def _resolve(search, values):
    # One common root decision, averaged over the same worlds. Values are
    # win minus loss, so .08 corresponds to four percentage points.
    matrix = np.asarray([[next(values) if isinstance(v, str) else v for v in world]
                         for world in search['outcomes']])
    if matrix.shape[1] != 2 or not np.isfinite(matrix).all():
        raise ValueError('Expected paired rollout results')
    gain = matrix[:, 1] - matrix[:, 0]
    change = gain.mean() > .08 and (gain > 0).mean() >= .6
    return search['moves'][int(change)]


def _search(batch, net, answers, memory):
    requests = [(i, item['search']) for i, item in enumerate(batch) if 'search' in item]
    if 'pairs' in requests[0][1]:
        _refine(batch, requests, net, answers, memory)
        return
    rows = [words(leaf)
            for _, req in requests for pair in req['outcomes'] for leaf in pair if isinstance(leaf, str)]
    # Start a fresh value block at the synthetic next turn. Branches never
    # advance the live seat's recurrent state or its sampling stream.
    estimates = []
    for i in range(0, len(rows), 256):
        chunk = rows[i:i + 256]
        hidden = torch.zeros(len(chunk), state_width(net), device=net.device)
        _, value, _, _ = net(*batch_rows(chunk, net.device, net.spec), hidden=hidden)
        estimates.extend(value.tolist())
    values = iter(estimates)
    for i, request in requests:
        answers[i] = _resolve(request, values)


def _refine(batch, requests, net, answers, memory):
    """Back up the frozen value at each next choice, keeping live memory intact."""
    leaves = [(i, leaf) for i, request in requests for pair in request['pairs']
              for leaf in pair if isinstance(leaf, dict)]
    estimates = []
    zero = torch.zeros(state_width(net), device=net.device)
    for start in range(0, len(leaves), 256):
        chunk = leaves[start:start + 256]
        hidden = torch.stack([memory[batch[i]['i'], batch[i]['side']] if leaf['same'] else zero
                              for i, leaf in chunk])
        # For each hypothetical choice, advance only the leaf seat's GRU
        # through its forced inputs. Stack allocated a private copy per leaf.
        paths = [leaf.get('forced', ()) for _, leaf in chunk]
        for depth in range(max(map(len, paths))):
            active = [j for j, path in enumerate(paths) if depth < len(path)]
            inputs = batch_rows([words(paths[j][depth]) for j in active], net.device, net.spec)
            indices = torch.tensor(active, device=net.device)
            _, _, _, updated = net(*inputs, hidden=hidden.index_select(0, indices))
            hidden.index_copy_(0, indices, updated.to(hidden.dtype))
        rows = [words(leaf['row']) for _, leaf in chunk]
        _, value, _, _ = net(*batch_rows(rows, net.device, net.spec), hidden=hidden)
        estimates.extend(v if leaf['same'] else -v for (_, leaf), v in zip(chunk, value.tolist(), strict=True))
    values = iter(estimates)
    for i, request in requests:
        pairs = [[next(values) if isinstance(v, dict) else v for v in pair] for pair in request['pairs']]
        answers[i] = _resolve(dict(outcomes=pairs, moves=request['moves']), iter(()))


def _record(pending, seats, rows, moves, output, width, record_menu):
    """Retain each sampled input and its pre-action quantities for PPO."""
    for seat, row, move, step in zip(seats, rows, moves, output, strict=True):
        row[2] = move
        if seat not in pending:
            pending[seat] = Trajectory(seat[0])
        sample = (row, float(step[move]), float(step[width]), step[width+1:])
        if record_menu:
            sample += (step[:int(row[1])].copy(),)
        pending[seat].append(sample)


def _submit(batch, memory, pending, generators, stats, bf16, record_menu, drain_hashes, readback,
            *, defer_record=False, frame_storage=False, observe=None):
    """Submit a packed self-play frame. Resolve exactly once before reusing its cohort."""
    start = perf_counter()
    logits, values, hidden, ready = memory.step(batch, bf16=bf16)
    width = logits.size(1)
    scores = torch.cat((logits.float().log_softmax(dim=-1), values[:, None], hidden), dim=1)
    frame = readback.start(scores)
    before_work = perf_counter()
    try:
        if drain_hashes is not None:
            drain_hashes()
        seats = [(item['i'], item['side']) for item in batch]
        if frame_storage:
            from frame_records import retain
            rows = retain(batch)
            stats['frame_storage_rows'] += len(rows)
        else:
            rows = [words(item['row']).copy() for item in batch]
        draws = _draws(seats, generators)
    except BaseException:
        readback.wait()
        raise
    stats['pack_s'] += ready - start
    done = perf_counter()
    stats['inference_s'] += done - ready
    stats['overlap_work_s'] += done - before_work
    stats['batches'] += 1
    stats['neural_steps'] += len(batch)
    stats['max_batch'] = max(stats['max_batch'], len(batch))

    def finish():
        before_wait = perf_counter()
        readback.wait()
        stats['readback_wait_s'] += perf_counter() - before_wait
        # The trajectory must outlive the reusable, pinned host buffer.
        output = frame.numpy().copy()
        stats['readback_bytes'] += output.nbytes
        inferred = perf_counter()
        stats['inference_s'] += inferred - before_wait
        moves = _sample(output[:, :width], seats, generators, draws)
        if observe is not None:
            observe(batch, memory, output, width, moves)
        if defer_record:
            # Both rows and output own their storage. The caller sends a
            # slice of moves, then records from these same pre-action inputs.
            stats['sample_record_s'] += perf_counter() - inferred
            return moves, (pending, seats, rows, moves, output, width, record_menu)
        _record(pending, seats, rows, moves, output, width, record_menu)
        stats['sample_record_s'] += perf_counter() - inferred
        return moves
    return finish


def _decide(batch, networks, memory, pending, generators, record, stats, bf16, temperature, graphs=None,
            refinement=False, styles=None, record_menu=False, ice_style=None, *, packed_rollout=False,
            drain_hashes=None, readback=None, past_corp_temperature=1., defer_answer=False, defer_record=False,
            frame_storage=False, observe=None):
    # The simulator interleaves opponents. Return answers in its original order.
    answers = [None] * len(batch)
    if readback is not None and (not packed_rollout or generators is None):
        raise ValueError('Pinned readback requires sampled packed training')
    if defer_record and (readback is None or defer_answer):
        raise ValueError('Delayed recording requires an immediate pinned answer')
    if packed_rollout and (not record or refinement or any(
            item['pilot'] != 'net' or 'search' in item or 'row' not in item for item in batch)):
        raise ValueError('Expected one complete manual training batch without search')
    if readback is not None:
        if temperature != 1.:
            raise ValueError('Pinned readback requires unit training temperature')
        finish = _submit(batch, memory, pending, generators, stats, bf16, record_menu, drain_hashes, readback,
                         defer_record=defer_record, frame_storage=frame_storage, observe=observe)
        return finish if defer_answer else finish()
    if defer_answer:
        raise ValueError('Delayed answers require pinned readback')
    if any('search' in item for item in batch):
        _search(batch, networks['net'], answers, memory)
    for pilot in ('net', 'past'):
        indices = [i for i, request in enumerate(batch) if request['pilot'] == pilot and 'row' in request]
        if not indices:
            continue
        start = perf_counter()
        net = networks[pilot]
        keep = record and pilot == 'net'
        seats = [(batch[i]['i'], batch[i]['side']) for i in indices]
        rows = [words(batch[i]['row']) for i in indices]
        if packed_rollout:
            logits, values, hidden, ready = memory.step(batch, bf16=bf16)
        else:
            inputs = batch_rows(rows, net.device, net.spec)
            zero = torch.zeros(state_width(net), device=net.device)
            hidden = torch.stack([memory.get(seat, zero) for seat in seats])
            ready = perf_counter()
            with torch.autocast(net.device.type, dtype=torch.bfloat16, enabled=bf16):
                call = graphs[pilot] if graphs else net
                logits, values, _, next_hidden = call(*inputs, hidden=hidden)
            memory.update(zip(seats, next_hidden.unbind()))
        scores = logits.float()
        if pilot == 'past' and styles is not None:
            scores = styles.adjust(scores, seats, inputs[2])
        if pilot == 'net' and temperature != 1.:
            scores = scores / temperature
        if generators is not None or keep:
            scores = scores.log_softmax(dim=-1)
        # One synchronization per network, including the pre-action memory
        # and likelihoods used by PPO. No per-seat GPU random launches.
        if keep:
            scores = torch.cat((scores, values[:, None], hidden), dim=1)
        if drain_hashes is not None:
            # Hash the unmodified wire bytes before the blocking copy.
            before_hash = perf_counter()
            drain_hashes()
            rows = [row.copy() for row in rows]
            stats['overlap_work_s'] += perf_counter() - before_hash
        output = scores.cpu().numpy()
        if 'readback_bytes' in stats:
            stats['readback_bytes'] += output.nbytes
        inferred = perf_counter()
        width = logits.size(1)
        menu = output[:, :width]
        if pilot == 'past' and ice_style is not None:
            menu = ice_style.adjust(menu, seats, rows)
        if pilot == 'past' and past_corp_temperature != 1.:
            # _sample normalizes each row by its total. Centering before
            # scaling keeps a unit weight even at very low temperatures.
            # This readback holds only frozen logits, never PPO likelihoods.
            corp = [j for j, (_, side) in enumerate(seats) if side == 'corp']
            if corp:
                weights = menu[corp].astype(np.float64)
                weights -= weights.max(axis=1, keepdims=True)
                with np.errstate(over='ignore'):
                    menu[corp] = weights / past_corp_temperature
        moves = (_sample(menu, seats, generators) if generators is not None
                 else menu.argmax(axis=1).tolist())
        if observe is not None:
            observe(batch, memory, output, width, moves)
        for i, move in zip(indices, moves):
            answers[i] = move
        if refinement and pilot == 'net':
            # The usual policy draw and its best distinct alternative. The
            # extra choice consumes no randomness or policy memory.
            for i, j in enumerate(indices):
                if rows[i][1] > 1:
                    menu[i, moves[i]] = -np.inf
                    answers[j] = [moves[i], int(menu[i].argmax())]
        if keep:
            retained = rows if drain_hashes is not None else (row.copy() for row in rows)
            _record(pending, seats, retained, moves, output, width, record_menu)
        stats['batches'] += 1
        stats['neural_steps'] += len(indices)
        stats['max_batch'] = max(stats['max_batch'], len(indices))
        stats['pack_s'] += ready - start
        stats['inference_s'] += inferred - ready
        stats['sample_record_s'] += perf_counter() - inferred
    if None in answers:
        raise RuntimeError('Unknown neural pilot')
    return answers


class Trajectory(list):
    """A seat's private observations, tagged only for post-game training."""

    def __init__(self, job):
        super().__init__()
        self.job = job


def _label(trajectory, targets):
    raw = words(targets)
    cursor = 0
    for row, *_ in trajectory:
        count = int(row[0])
        row[-count:] = raw[cursor:cursor+count]
        cursor += count
    if cursor != len(raw):
        raise ValueError('Unmatched end-of-game labels')


def pilot_profiles(config, jobs, networks):
    """Bind the reference encoder to the actual checkpoint for each participating seat."""
    available = {key: net.spec['profile'] for key, net in networks.items() if 'profile' in net.spec}
    if 'profiles' in config and config['profiles'] != available:
        raise ValueError('Requested pilot profiles differ from loaded policies')
    if any(key not in ('net', 'past') or policy.spec['version'] != 2
           or policy.spec['profile'] not in COMPACT_PROFILES
           for key, policy in networks.items() if key in available):
        raise ValueError('Unsupported arena policy profile')
    if not available:
        return {}
    active = {job[s] for job in jobs for s in ('corp', 'runner')}
    profiles = {key: name for key, name in available.items() if key in active}
    if profiles and config.get('refinement') and (
            profiles != {'net': 'manual-compact-9-pass'} or config.get('pool') != 'dev'
            or any((j['corp'] == 'net') == (j['runner'] == 'net') for j in jobs)):
        raise ValueError('Compact refinement requires one isolated 9-pass challenger on development deals')
    if profiles and (not config.get('manual') or any(config.get(k) for k in (
            'training', 'search', 'selective', 'supervise', 'registrationPrefix'))):
        raise ValueError('Compact reference evaluation requires manual unsupervised play without tactical search or selective breaks')
    return profiles


@torch.inference_mode()
def play(config: dict, jobs: list[dict], networks: dict[str, Policy], sample: bool,
         record: bool = False, pool: WorkerPool | None = None, graphs=None,
         schedule=None, simulator=rollout, record_menu=False, *, packed_rollout=False,
         pinned_readback=False, pipeline=False, record_order=False, early_frame=None,
         dispatch_before_record=False, frame_storage=False, sample_observer=None) -> tuple[list[dict], list[Trajectory]]:
    start = perf_counter()
    if sample_observer is not None and (not packed_rollout or pipeline or config.get('workers', 1) != 1):
        raise ValueError('Sample observer requires single-worker packed self-play')
    if early_frame is not None and (not packed_rollout or config.get('workers', 1) != 1
                                    or not getattr(simulator, 'shadow', False) or pipeline):
        raise ValueError('Early inference requires a single packed shadow simulator')
    if pinned_readback and not packed_rollout:
        raise ValueError('Pinned readback requires packed rollouts')
    if frame_storage and (not pinned_readback or not record_order or config.get('workers', 1) != 1
                          or not getattr(simulator, 'shadow', False) or pipeline):
        raise ValueError('Frame storage requires ordered single pinned shadow self-play')
    if dispatch_before_record and (not pinned_readback or config.get('workers', 1) != 1
                                   or not getattr(simulator, 'shadow', False) or pipeline):
        raise ValueError('Dispatch before recording requires a single pinned shadow simulator')
    if record_menu and not (record and sample):
        raise ValueError('Menu probabilities require sampled training trajectories')
    if record_order and (not record or not sample or set(networks) != {'net'}
                         or any(j['corp'] != 'net' or j['runner'] != 'net' for j in jobs)):
        raise ValueError('Prompt order requires sampled two-seat self-play')
    if record and (config.get('search') or config.get('refinement')):
        raise ValueError('Hybrid evaluations are off-policy and cannot produce PPO trajectories')
    if graphs and (not record or set(graphs) != set(networks) or any(
            graphs[k].net is not net or graphs[k].bf16 != config.get('bf16', False)
            for k, net in networks.items())):
        raise ValueError('Rollout graphs must match the training pilots and precision')
    temperature = config.get('temperature', 1.)
    if temperature != 1. and (record or not sample or not np.isfinite(temperature) or temperature <= 0):
        raise ValueError('Use a positive challenger temperature only in sampled evaluation')
    config = dict(config, training=record, supervise=record and config.get('supervise', False))
    styles = ice_style = None
    amount = config.pop('pastStyle', 0.)
    ice_amount = config.pop('pastIceStyle', 0.)
    past_corp_temperature = config.pop('pastCorpTemperature', 1.)
    if (type(past_corp_temperature) not in (int, float) or not np.isfinite(past_corp_temperature)
            or past_corp_temperature <= 0):
        raise ValueError('Expected a finite positive frozen Corp temperature')
    if past_corp_temperature != 1. and (not record or not sample or amount or ice_amount
            or 'past' not in networks or 'net' not in networks or networks['past'] is networks['net']):
        raise ValueError('Frozen Corp temperature requires sampled training with a separate frozen opponent and no style')
    if ice_amount:
        if (amount or not record or not sample or 'past' not in networks or 'net' not in networks
                or networks['net'] is networks['past']):
            raise ValueError('ICE styles require sampled training with a separate frozen opponent and no other style')
        from styles import IceStyles
        ice_style = IceStyles(networks['past'], jobs, config['seed'], ice_amount)
    if amount:
        if not record or not sample or 'past' not in networks:
            raise ValueError('Opponent styles require training with a frozen opponent')
        from styles import CorpStyles
        styles = CorpStyles(networks['past'], jobs, config['seed'], amount)
    command = sim_command(config.pop('runtime', 'node'))
    if config.get('search') or config.get('refinement'):
        config['binary'] = False
    if (config.get('file') or config.get('parallel', 0) < 1 or config.get('maxSteps', 0) < 1
            or config.get('workers', 1) < 1):
        raise ValueError('Expected positive parallel, workers and maxSteps')
    versions = {net.spec['version'] for net in networks.values()}
    if len(versions) > 1:
        raise ValueError('All arena pilots must use the same observation version')
    if versions:
        config = dict(config, version=versions.pop())
    # Compact manual profiles also report v2 and have the same row widths.
    # Only the full TS simulator builds the sorted registration prefix.
    if config.get('registrationPrefix') and (unwrap(simulator) is not unwrap(rollout)
            or any(net.spec.get('profile') for net in networks.values())):
        raise ValueError('Registration prefix transport requires the full v2 simulator and policies')
    if unwrap(simulator) is unwrap(rollout):
        # Controls in the same evaluation process have no candidate. Omit
        # that pilot's settings so their inputs never depend on its profile.
        profiles = pilot_profiles(config, jobs, networks)
        config.pop('profiles', None)
        if profiles:
            config['profiles'] = profiles
    parallel = min(config['parallel'], len(jobs))
    workers = min(config.get('workers', 1), parallel)
    if config.get('groups', 1) < 1:
        raise ValueError('Expected positive worker groups')
    groups = min(workers, config.get('groups', 1))
    if pipeline and (not pinned_readback or workers != 2 or groups != 2 or schedule is not None):
        raise ValueError('Pipelined training requires pinned readback and two alternating cohorts')
    if schedule is not None and (not record or not sample or groups > 1 or workers < 2):
        raise ValueError('Ready schedules require multi-worker sampled training without alternating groups')
    stats = dict(workers=workers, parallel=parallel, batches=0, neural_steps=0, max_batch=0,
                 read_s=0., pack_s=0., inference_s=0., sample_record_s=0.)
    if frame_storage:
        stats['frame_storage_rows'] = 0
    if dispatch_before_record:
        stats.update(post_dispatch_record_s=0., post_dispatch_batches=0)
    generators = {} if sample else None
    policy_seed = torch.initial_seed()
    results = {}
    memory, pending, complete = {}, {}, {}
    order = {(i, side): [] for i in range(len(jobs)) for side in ('corp', 'runner')} if record_order else None
    readback = None
    if packed_rollout:
        from native_forward import Forward
        stats['readback_bytes'] = 0
        spec = getattr(simulator, 'spec', {})
        profile = history_profile(spec.get('corp_text', False), spec.get('access_links', False),
                                  spec.get('current_links', False), spec.get('structured_runs', False),
                                  spec.get('linked_choices', False))
        if spec.get('linked_choices') and spec.get('forced_passes') is not True:
            raise ValueError('Linked choices require forced passes')
        if spec.get('structured_runs') and spec.get('forced_passes') is not True:
            raise ValueError('Structured runs require forced passes')
        if not spec.get('run_history'):
            if spec.get('corp_text') or spec.get('access_links'):
                raise ValueError('Packed profile requires run history')
            profile = TEXT_PROFILE
        if spec.get('forced_passes'):
            profile += '-pass'
        if (not record or not sample or set(networks) != {'net'} or not spec.get('captions')
                or config.get('version') != 2 or networks['net'].spec.get('profile') != profile
                or any(j['corp'] != 'net' or j['runner'] != 'net' for j in jobs)):
            raise ValueError('Packed rollouts require sampled manual self-play with one matching compact v5+ policy')
        # Driver IDs are unique within this call. A recovery call gets a
        # fresh table indexed by subset-local IDs. Its RNG keys remain global.
        if early_frame is None:
            memory = Forward(networks['net'], graphs['net'] if graphs else None, len(jobs), optimized=True)
        else:
            from early_frame import EarlyFrame
            memory = EarlyFrame(networks['net'], graphs['net'] if graphs else None, len(jobs),
                                early_frame, config.get('bf16', False))
        if pinned_readback:
            readback = _Readback(networks['net'].device)
            stats['readback_wait_s'] = 0.
    with ExitStack() as stack:
        if pipeline:
            # The simulator and both seat histories for each deal stay on
            # one cohort. Separate host buffers allow concurrent copies.
            model = networks['net']
            memories = [memory, Forward(model, graphs['net'] if graphs else None, len(jobs), optimized=True)]
            buffers = [readback, _Readback(model.device)]
            delayed = None
            for buffer in buffers:
                # Even an exception on the other pipe must drain a pending copy.
                stack.callback(buffer.wait)
        for net in networks.values():
            stack.callback(net.train, net.training)
            net.eval()
        # Prefetch while the GPU works. Fixed cohorts keep the next batch
        # independent of which OS pipe happens to finish first.
        sim = stack.enter_context(simulator(command, config, jobs, pool))
        # The observer sees the sampled legal log probabilities and post-observation
        # memories before either the driver or the learner mutates the frame.
        observe = sample_observer.bind(sim) if sample_observer is not None else None
        if early_frame is not None:
            sim.on_frame = memory.start
        drain = sim.drain_hashes if packed_rollout and getattr(sim, 'defer_hashes', False) else None
        if drain is not None or pinned_readback:
            stats['overlap_work_s'] = 0.
        turn = 0
        while len(results) < len(jobs):
            batch, routes = [], []
            if schedule is None:
                selected = range(turn, workers, groups)
            else:
                before = perf_counter()
                selected = schedule.next(sim)
                stats['read_s'] += perf_counter() - before
            for w in selected:
                if not sim.remaining[w]:
                    continue
                before = perf_counter()
                reply = sim.receive(w)
                stats['read_s'] += perf_counter() - before
                for result in reply['results']:
                    i = result['i']
                    results[i] = result
                    targets = result.pop('targets', None)
                    for side in ('corp', 'runner'):
                        seat = (i, side)
                        if not packed_rollout:
                            memory.pop(seat, None)
                        if generators is not None:
                            generators.pop(seat, None)
                        trajectory = pending.pop(seat, None)
                        if trajectory and result.get('winner'):
                            if order is not None:
                                if len(order[seat]) != len(trajectory):
                                    raise ValueError('Incomplete prompt order')
                                trajectory.prior_counts = order[seat]
                            if config['supervise'] and not (config.get('ordinaryBeliefs') and jobs[i].get('practice')):
                                _label(trajectory, targets[side])
                            trajectory[-1][0][3] = 1 if result['winner'] == side else -1
                            complete[seat] = trajectory
                if reply['batch']:
                    if order is not None:
                        # Count encoded prompts in simulator order, even when
                        # recording the sampled moves waits for a cohort readback.
                        for item in reply['batch']:
                            i, side = item['i'], item['side']
                            other = 'runner' if side == 'corp' else 'corp'
                            order[i, side].append(len(order[i, other]))
                    routes.append((w, len(batch), len(reply['batch'])))
                    batch.extend(reply['batch'])
            if generators is not None:
                for item in batch:
                    seat = i, side = item['i'], item['side']
                    if seat not in generators:
                        key = [policy_seed, config['seed'], jobs[i]['index'], side]
                        generators[seat] = random.Random(json.dumps(key))
            if pipeline:
                # Launch the other cohort before waiting for this one. Even
                # an empty or retired cohort must release the previous answer.
                current = None
                if batch:
                    if routes != [(turn, 0, len(batch))] or (delayed and delayed[0] == turn):
                        raise RuntimeError('Reused an outstanding training cohort')
                    finish = _decide(batch, networks, memories[turn], pending, generators, record, stats,
                                     config.get('bf16', False), temperature, graphs, record_menu=record_menu,
                                     packed_rollout=True, drain_hashes=drain, readback=buffers[turn], defer_answer=True)
                    current = (turn, finish)
                if delayed is not None:
                    sim.send(delayed[0], delayed[1]())
                delayed = current
            elif batch:
                answers = _decide(batch, networks, memory, pending, generators, record, stats,
                                  config.get('bf16', False), temperature, graphs, bool(config.get('refinement')), styles,
                                  record_menu, ice_style, packed_rollout=packed_rollout, drain_hashes=drain,
                                  readback=readback, past_corp_temperature=past_corp_temperature,
                                  defer_record=dispatch_before_record, frame_storage=frame_storage, observe=observe)
                if dispatch_before_record:
                    answers, retained = answers
                for w, offset, size in routes:
                    sim.send(w, answers[offset:offset+size])
                if dispatch_before_record:
                    # Driver.send has validated, hashed and flushed this move.
                    # Finish recording before receive can retire either seat.
                    before = perf_counter()
                    _record(*retained)
                    del retained
                    elapsed = perf_counter() - before
                    stats['sample_record_s'] += elapsed
                    stats['post_dispatch_record_s'] += elapsed
                    stats['post_dispatch_batches'] += 1
            turn = (turn + 1) % groups
        if early_frame is not None:
            if memory.pending is not None or memory.frames != stats['batches'] or not memory.frames:
                raise ValueError('Incomplete early inference')
            # Both durations are subsets of read_s, including launch but not the blocking readback.
            stats.update(early_frames=memory.frames, early_pack_s=memory.pack_s, early_submit_s=memory.submit_s)
        if pipeline and delayed is not None:
            raise RuntimeError('Incomplete pipelined rollout')
        if schedule is not None:
            schedule.finish()
    if config.get('profile'):
        elapsed = perf_counter() - start
        if packed_rollout:
            stats['upload_bytes'] = sum(m.upload_bytes for m in memories) if pipeline else memory.upload_bytes
        steps = sum(g['steps'] for g in results.values())
        stats.update(seconds=elapsed, games=len(results), steps=steps, games_per_second=len(results) / elapsed,
                     steps_per_second=steps / elapsed, neural_per_second=stats['neural_steps'] / elapsed,
                     mean_batch=stats['neural_steps'] / max(1, stats['batches']))
        print(json.dumps({'arena': {k: round(v, 4) for k, v in stats.items()}}), flush=True)
    return [results[i] for i in range(len(jobs))], [complete[key] for key in sorted(complete)]
