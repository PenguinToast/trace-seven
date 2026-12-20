"""Manual-window PPO workbench. Uses a separate, reduced v2 observation schema.

The subprocess sees the schedule. The player receives only its own tensors,
and sampled indices only travel back after a complete batch has been evaluated.
"""
import argparse
from contextlib import contextmanager, nullcontext
import hashlib
import json
import math
import os
from pathlib import Path
from struct import Struct
import subprocess
import sys
from time import perf_counter, process_time, thread_time

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from native_audit import POLICY_LIMIT, audit_games, replace_games, retire_disputes, staggered_offsets
from inference import RolloutGraphs
from learning import (DEFAULT_MECHANICS_WEIGHT, Sequence, check_mechanics_weight, credit, decision_critic, epoch,
                      pump_advantage, uncertainty_summary)
from model import (CORP_PROFILE, HISTORY_PROFILE, LIVE_PROFILE, SUB_PROFILE, TEXT_PROFILE, PROFILE,
                   Policy, add_layout_options, history_profile, layout_options, same_compact_inputs, schema, save, load)


SEATS = ('corp', 'runner')
HEADER, END, ROW = Struct('<4I'), Struct('<3I'), Struct('<2I')
COMPACT = Struct('<5h')  # Signed board count, action count, choice, outcome, seat.
POLICY_MAGIC = 0x37545003
SCRIPT = Path(__file__).resolve().parents[1] / 'rust' / 'policy.ts'


def manual_features(spec):
    """Preserve the same feature flags for primary, recovery and sharded streams."""
    return {k: spec.get(k, False) for k in ('live_ice', 'subroutines', 'captions', 'run_history',
                                           'corp_text', 'access_links', 'current_links', 'structured_runs',
                                           'linked_choices')}


def read(pipe, size):
    data = pipe.read(size)
    if len(data) != size:
        raise EOFError('Incomplete manual policy frame')
    return data


class Driver:
    def __init__(self, process, jobs, width, forced_passes=False, *, shadow=False, audit=False, live_ice=False, subroutines=False, captions=False,
                 run_history=False, corp_text=False, access_links=False, current_links=False, structured_runs=False,
                 linked_choices=False, on_complete=None, chunks=None, defer_hashes=False, keep_frame=False, lists_wire=False):
        self.registrations = None
        self.wire_offset = 0
        if lists_wire:
            if not shadow or audit or keep_frame:
                raise ValueError('Compressed lists require an ordinary shadow stream')
            from lists_wire import MAGIC_OFFSET, Registrations
            self.registrations = Registrations()
            self.wire_offset = MAGIC_OFFSET
        self.keep_frame = keep_frame
        self.on_frame = None
        self.frame = None
        self.on_complete = on_complete
        self.chunks = chunks
        self.offsets = ([staggered_offsets(job['index']) for job in jobs]
                        if getattr(chunks, 'staggered', False) is True else None)
        self.live_ice = live_ice
        self.subroutines = subroutines
        self.captions = captions
        self.run_history = run_history
        self.corp_text = corp_text
        self.structured_runs = structured_runs
        self.linked_choices = linked_choices
        self.current_links = current_links
        self.access_links = access_links
        manual_profile(forced_passes, live_ice, subroutines, captions, run_history,
                       corp_text, access_links, current_links, structured_runs, linked_choices)
        self.shadow = shadow
        self.hashes = [hashlib.sha256() for _ in jobs] if shadow or audit else None
        if defer_hashes and self.hashes is None:
            raise ValueError('Deferred hashing requires a shadow or audit stream')
        self.defer_hashes = defer_hashes
        self._unhashed = []
        self.process, self.jobs, self.width = process, jobs, width
        self.forced_passes = forced_passes
        self.started, self.remaining = 0, [len(jobs)]
        self.active, self.pending = set(), []
        self.trace = [[] for _ in jobs]

    def receive(self, w):
        self.frame = None
        if w or self.pending or not self.remaining[0]:
            raise RuntimeError('Out-of-order policy frame')
        source = self.process.stdout
        header = read(source, HEADER.size)
        magic, size, n, done = HEADER.unpack(header)
        offset = (36 if self.linked_choices else 32 if self.structured_runs else 28 if self.current_links
                  else 24 if self.access_links else 4 * (
                      self.live_ice + self.subroutines + self.captions + self.run_history + self.corp_text))
        if (magic != POLICY_MAGIC + offset + 2*self.shadow + self.forced_passes + self.wire_offset
                or size > 2**29 or done > len(self.active)
                or n != min(self.width, self.remaining[0] - done)):
            raise ValueError('Invalid manual policy header')
        buf = bytes(read(source, size))
        offset, results = 0, []
        if done * (END.size + 4*self.forced_passes) > size:
            raise ValueError('Incomplete manual frame')
        for _ in range(done):
            deal, side, steps = END.unpack_from(buf, offset)
            offset += END.size
            passes = 0
            if self.forced_passes:
                passes = int.from_bytes(buf[offset:offset+4], 'little')
                offset += 4
            if (deal not in self.active or side > (2 if self.shadow else 1)
                    or len(self.trace[deal]) + passes != steps or not 0 < steps <= POLICY_LIMIT):
                raise ValueError('Invalid terminal or incomplete episode')
            if side < 2 and self.on_complete is not None:
                self.on_complete(self.jobs[deal]['index'], self.trace[deal])
            self.active.remove(deal)
            if self.registrations is not None:
                self.registrations.retire(deal)
            self.remaining[0] -= 1
            # None discards both provisional seats inside arena.play.
            results.append(dict(i=deal, winner=SEATS[side] if side < 2 else None, steps=steps))
            if self.forced_passes:
                results[-1]['forced_passes'] = passes
        if n and self.on_frame is not None:
            if not self.shadow or self.registrations is not None:
                raise ValueError('Early inference needs a complete primary shadow frame')
            self.on_frame(bytes(header), buf)
        batch = self._requests(header, buf, offset, n)
        # Optional bulk staging needs the exact wire layout only until send.
        if self.keep_frame and batch:
            self.frame = (bytes(header), buf)
        return dict(batch=batch, results=results)

    def _requests(self, header, buf, offset, n):
        """Decode requests only after validating and dispatching all terminals."""
        size, batch = len(buf), []
        seen, pending, deferred = set(), [], []
        for _ in range(n):
            if offset + ROW.size > size:
                raise ValueError('Incomplete manual frame')
            deal, count = ROW.unpack_from(buf, offset)
            offset += ROW.size
            if deal == self.started and self.started < len(self.jobs):
                self.started += 1
                self.active.add(deal)
            if deal not in self.active or deal in seen:
                raise ValueError('Duplicate or unknown manual seat')
            seen.add(deal)
            # Materialize only this player's bytes. Trajectories retain no
            # references to the enclosing frame or the opponent's observations.
            if self.registrations is None:
                data = buf[offset:offset + count*2]
                offset += count*2
            else:
                data, offset = self.registrations.read(buf, offset, deal, count)
            if count < 52 or len(data) != count*2:
                raise ValueError('Invalid compact observation or privileged label')
            board, actions, picked, reward, seat = COMPACT.unpack_from(data)
            if (board < 1 or actions < 1 or seat not in (0, 1)
                    or count != 52 + board*33 + actions*36 or picked != -1 or reward != 0
                    or not data.endswith(b'\xff\xff' * board)):
                raise ValueError('Invalid compact observation or privileged label')
            side = SEATS[seat]
            batch.append(dict(i=deal, side=side, pilot=self.jobs[deal][side], row=data))
            if self.defer_hashes:
                # The public batch may be reindexed or labelled by a caller.
                # Keep only the original deal and its immutable wire bytes.
                deferred.append((deal, data))
            elif self.hashes is not None:
                self.hashes[deal].update(len(data).to_bytes(4, 'little'))
                self.hashes[deal].update(data)
            pending.append((deal, actions))
        if seen != self.active or offset != len(buf):
            raise ValueError('Incomplete manual frame')
        self.pending, self._unhashed = pending, deferred
        return batch

    def drain_hashes(self):
        """Hash at most one validated frame, optionally while inference runs."""
        for deal, data in self._unhashed:
            digest = self.hashes[deal]
            digest.update(len(data).to_bytes(4, 'little'))
            digest.update(data)
        self._unhashed.clear()

    def send(self, w, answers):
        self.frame = None
        if w or not answers or len(answers) != len(self.pending):
            raise ValueError('Misaligned manual answers')
        for (_, n), answer in zip(self.pending, answers, strict=True):
            if not isinstance(answer, (int, np.integer)) or not 0 <= answer < n:
                raise ValueError('Illegal menu index')
        # A caller may skip the early drain. Every digest must still contain
        # the complete observation immediately before its corresponding move.
        if self._unhashed:
            self.drain_hashes()
        for (deal, _), answer in zip(self.pending, answers, strict=True):
            self.trace[deal].append(int(answer))
            if self.hashes is not None:
                self.hashes[deal].update(int(answer).to_bytes(4, 'little'))
        self.process.stdin.write(np.asarray(answers, dtype='<u4').tobytes())
        self.process.stdin.flush()
        if self.chunks is not None:
            for deal, _ in self.pending:
                trace = self.trace[deal]
                due = (len(trace) in self.offsets[deal] if self.offsets is not None
                       else len(trace) % self.chunks.chunk_size == 0)
                if due:
                    self.chunks.progress(self.jobs[deal]['index'], trace)
        self.pending.clear()


class Manual:
    def __init__(self, workload, exe, reference=False, *, shadow=False, retry=None, audit=None, defer_hashes=False,
                 save_failure=False):
        self.save_failure = save_failure
        self.audit = audit
        if defer_hashes and not (shadow or retry is not None):
            raise ValueError('Deferred hashing requires a shadow or retry stream')
        self.defer_hashes = defer_hashes
        if (shadow and reference) or (retry is not None and not reference):
            raise ValueError('Only TypeScript can replay a retired deal')
        self.shadow, self.retry = shadow, retry
        self.digests = None
        self.workload = workload
        self.spec = json.loads(workload.read_bytes())
        manual_profile(self.spec.get('forced_passes', False), **manual_features(self.spec))
        self.exe, self.reference = exe, reference
        self.trace = None
        if self.spec.get('ordinals') != retry:
            raise ValueError('Unexpected retry ordinals')

    @contextmanager
    def __call__(self, command, config, jobs, pool):
        ids = self.retry if self.retry is not None else range(len(jobs))
        if (pool or len(ids) != len(jobs) or config['version'] != 2 or config.get('workers', 1) != 1 or config.get('supervise')
                or any(config.get(k) for k in ('selective', 'search', 'refinement', 'pastStyle'))
                or len(jobs) != self.spec['games'] or self.spec['seed'] != config['seed']
                or self.spec['parallel'] != config['parallel'] or config['maxSteps'] != POLICY_LIMIT
                or any(j['index'] != ids[i] or j.get('practice') or
                       any(j[s] not in ('net', 'past') for s in SEATS) for i, j in enumerate(jobs))):
            raise ValueError('Incompatible manual schedule or simulator settings')
        cmd = ([*command[:-1], SCRIPT, self.workload] if self.reference else
               [self.exe, 'shadow-policy' if self.shadow else 'policy', self.workload])
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
            driver = Driver(proc, jobs, self.spec['parallel'], self.spec['forced_passes'],
                            shadow=self.shadow, audit=self.retry is not None, **manual_features(self.spec),
                            lists_wire=self.shadow and os.environ.get('TRACE7_WIRE_LISTS') == '1',
                            chunks=self.audit if getattr(self.audit, 'chunk_size', None) else None,
                            on_complete=self.audit.submit if self.audit else None, defer_hashes=self.defer_hashes)
            try:
                yield driver
                if driver.remaining[0] or driver.pending:
                    raise RuntimeError('Manual rollout not fully drained')
                proc.stdin.close()
                if proc.stdout.read(1) or proc.wait() != 0:
                    raise RuntimeError('Manual simulator failed to close cleanly')
                self.trace = driver.trace
                if driver.hashes is not None:
                    self.digests = [h.hexdigest() for h in driver.hashes]
            except Exception as error:
                # A failed shadow is never an accepted rollout. Save only
                # the sampled menu indices so the TS oracle can isolate a
                # bad transition without rerunning the entire CUDA batch.
                if self.shadow and self.save_failure:
                    path = self.workload.with_suffix('.failed.json')
                    try:
                        with path.open('x', encoding='utf8') as f:
                            json.dump(driver.trace, f)
                        error.add_note(f'Unverified choice prefixes saved in {path}')
                    except OSError as secondary:
                        error.add_note(f'Could not save choice prefixes in {path}: {secondary}')
                raise
            finally:
                if proc.poll() is None:
                    proc.kill()


def manual_profile(forced_passes, live_ice=False, subroutines=False, captions=False, run_history=False,
                   corp_text=False, access_links=False, current_links=False, structured_runs=False, linked_choices=False):
    if any(type(f) is not bool for f in (forced_passes, live_ice, subroutines, captions, run_history,
                                         corp_text, access_links, current_links, structured_runs, linked_choices)):
        raise ValueError('Expected boolean manual profile flags')
    linked = history_profile(corp_text, access_links, current_links, structured_runs, linked_choices)
    if linked_choices and not forced_passes:
        raise ValueError('Linked choices require forced passes')
    if structured_runs and not forced_passes:
        raise ValueError('Structured runs require forced passes')
    if access_links and not run_history:
        raise ValueError('Access links require history')
    if corp_text and not run_history:
        raise ValueError('Corp text requires history')
    if run_history and not captions:
        raise ValueError('Run history requires captions')
    if captions and not subroutines:
        raise ValueError('Caption observations require subroutine rows')
    if subroutines and not live_ice:
        raise ValueError('Subroutine observations require live ice')
    profile = (linked if run_history else TEXT_PROFILE if captions else SUB_PROFILE if subroutines
               else LIVE_PROFILE if live_ice else PROFILE)
    return profile + ('-pass' if forced_passes else '')


def manual_schema(runtime, forced_passes, live_ice=False, subroutines=False, captions=False, run_history=False,
                  corp_text=False, access_links=False, current_links=False, structured_runs=False, linked_choices=False):
    profile = manual_profile(forced_passes, live_ice, subroutines, captions, run_history,
                             corp_text, access_links, current_links, structured_runs, linked_choices)
    return dict(schema(2, runtime), profile=profile)


def initialize(args, spec, device):
    if not args.checkpoint:
        return Policy(spec, width=args.width, depth=args.depth, mechanics=True, **layout_options(args)).to(device), True
    version = torch.load(args.checkpoint, map_location='cpu', weights_only=True, mmap=True)['schema']
    # An explicit full-v2 transfer already changes observation profiles.
    # Validate its source as full, then initialize the compact policy only.
    source = dict(version, profile=spec['profile']) if args.transfer and 'profile' not in version else version
    if source != spec and not same_compact_inputs(source, spec):
        raise ValueError('Use --transfer for initialization from a full v2 policy')
    model, state = load(args.checkpoint, version, device)
    layout_options(args, model.config)
    ancestry = state['metadata'].get('teacher_free')
    if type(ancestry) is not bool:
        raise ValueError('Unknown policy ancestry')
    if state['config'].get('relation_attention'):
        raise ValueError('Use an ordinary compact parent or --resume for a native Recent checkpoint')
    if state['config'].get('route_features'):
        raise ValueError('Visible ICE features currently require the full observation profile')
    model.spec = spec
    if getattr(args, 'freeze_board', False) and (
            version != spec or state['metadata'].get('profile') != spec['profile']):
        raise ValueError('Freeze the board only after transfer to the requested profile')
    if hasattr(args, 'recent_seed'):
        if not ancestry or version != spec or state['metadata'].get('profile') != spec['profile']:
            raise ValueError('Recent requires a teacher-free parent already on the requested compact profile')
        # Keep the ordinary parent load and every following sampling draw
        # identical to the control. Both arms start with fresh native AdamW.
        with torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(args.recent_seed)
            model.enable_relation_attention('recent')
        if model.runner_projection is not None:
            # Policy(**config) registers Recent before the seat projection.
            # Keep the learned module, but reproduce that order for AdamW on resume.
            projection = model.runner_projection
            del model.runner_projection
            model.runner_projection = projection
    return model, ancestry


def schedules(source, iterations, parallel=None):
    """Resolve a fixed workload or an entire preselected sequence before PPO."""
    if not isinstance(source, dict) or type(iterations) is not int or iterations < 1:
        raise ValueError('Expected a positive number of scheduled iterations')
    if 'rounds' not in source:
        # Keep the original deal IDs for existing single-workload experiments.
        rounds = [dict(source, seed=source['seed'] if i == 0 else f"{source['seed']}/epoch-{i}")
                  for i in range(iterations)]
    else:
        rounds = source['rounds']
        if (set(source) != {'rounds'} or not isinstance(rounds, list) or len(rounds) != iterations
                or any(not isinstance(r, dict) or set(r) != {'seed', 'games', 'parallel', 'pairs'}
                       or type(r['games']) is not int or r['games'] < 1 or r['games'] != rounds[0]['games']
                       or not isinstance(r['pairs'], list) or r['games'] != len(r['pairs'])
                       or any(not isinstance(pair, list) or len(pair) != 2 for pair in r['pairs'])
                       or not isinstance(r['seed'], str) or not r['seed']
                       or type(r['parallel']) is not int or not 1 <= r['parallel'] <= r['games']
                       for r in rounds)
                or len({r['seed'] for r in rounds}) != iterations):
            raise ValueError('Require one distinct complete registration round per iteration')
    if parallel is not None:
        if type(parallel) is not int or parallel < 1 or any(r['games'] < parallel for r in rounds):
            raise ValueError('Invalid number of simultaneous games')
        rounds = [dict(r, parallel=parallel) for r in rounds]
    return rounds


# The catalogue and input norm are shared with moves. The phase and
# previous-action transformations, attention and recurrent state still train.
BOARD_ENCODER = ('design', 'text', 'zone', 'piece', 'input_norm', 'send', 'receive', 'local_norm')


def freeze_board_encoder(model):
    if not model.linked:
        raise ValueError('Expected a linked board encoder')
    for name in BOARD_ENCODER:
        getattr(model, name).requires_grad_(False)


def native_optimizer(model, rate, attention_rate=None):
    """A newly inserted residual can learn faster without raising the base policy rate."""
    groups = [p for p in model.parameters() if p.requires_grad]
    if attention_rate is not None:
        if not math.isfinite(attention_rate) or attention_rate <= 0:
            raise ValueError('Action attention requires a positive finite learning rate')
        model.enable_action_attention()
        extra = list(model.action_attention.parameters())
        ids = {id(p) for p in extra}
        groups = [dict(params=[p for p in groups if id(p) not in ids]),
                  dict(params=extra, lr=attention_rate)]
    return torch.optim.AdamW(groups, lr=rate, fused=model.device.type == 'cuda')


def check_queued_state(model, opt):
    # A finite gradient norm cannot rule out overflow in the final AdamW
    # step. Abort the worker before emitting a result or publishing weights.
    tensors = [p.detach() for p in model.parameters()]
    tensors.extend(t for slot in opt.state.values() for t in slot.values() if torch.is_tensor(t))
    if not torch.stack([torch.isfinite(t).all() for t in tensors]).all():
        raise RuntimeError('Nonfinite queued PPO model or optimizer state')


def _runner_targets(sequences, games, options):
    """Keep identical action credit and measure the old critic target before swapping it."""
    horizon, weight = options
    old = []
    counts = [0, 0]
    changed = decisions = rows = 0
    for seq in sequences:
        side = int(seq.rows[0][4])
        if side not in (0, 1) or any(r[4] != side for r in seq.rows) or seq.value_weights is not None:
            raise ValueError('Expected one unweighted history per seat')
        old.append(seq.returns)
        counts[side] += 1
        # Use the same weighted loss code path even for the .95 / 1 control.
        seq.value_weights = np.full(len(seq.rows), weight if side else 1., dtype=np.float32)
        if side == 1:
            advantages = seq.advantages
            credit(seq, .8, horizon)
            if not np.array_equal(seq.advantages, advantages):
                raise RuntimeError('Runner critic changed actor credit')
            rows += len(seq.rows)
            decisions += sum(int(r[1] > 1) for r in seq.rows)
            changed += int(np.count_nonzero(seq.returns != old[-1]))
    if counts != [games, games]:
        raise ValueError('Missing seat history for critic horizon')
    return old, dict(value_lambda=horizon, weight=weight, rows=rows, decisions=decisions, changed=changed)


def _prepare_credit(results, trajectories, games, uncertainty, pump_spec, *, robust=False, gru_width=None,
                    focus=False, paired_actor=None, traces=None, digests=None, runner_critic=None, two_step=False,
                    anchor_menus=False):
    """Pure CPU work. Do not modify rollout data, stage tensors or publish evidence here."""
    if two_step and (robust or uncertainty or focus or paired_actor is not None or runner_critic is not None
                     or gru_width is not None or pump_spec is not None):
        raise ValueError('Two-step actor requires ordinary actor and critic credit')
    if runner_critic is not None and (robust or uncertainty or focus or paired_actor is not None
                                      or gru_width is not None or pump_spec is not None):
        raise ValueError('Runner horizon requires ordinary actor and critic credit')
    if robust and (uncertainty or pump_spec is not None):
        raise ValueError('Robust actor requires standard GAE')
    if focus and (robust or uncertainty or pump_spec is not None or gru_width is not None):
        raise ValueError('Decision critic requires ordinary actor credit and history')
    if paired_actor is not None and (paired_actor not in ('control', 'joint') or traces is None or digests is None
                                     or robust or focus or uncertainty or pump_spec is not None or gru_width is not None):
        raise ValueError('Paired actor requires verified traces and ordinary credit')
    sequences, masks = [], []
    digest = hashlib.sha256(json.dumps(results, sort_keys=True).encode())
    clocks, standard = [], []
    decisions = 0
    for t in trajectories:
        saved = [item[1:4] if uncertainty or focus or anchor_menus else item[1:] for item in t]
        seq = Sequence([item[0] for item in t], int(t[-1][0][3]), saved)
        for row in seq.rows:
            digest.update(row)
            decisions += int(row[1] > 1)
        windows = credit(seq, .8, .95, pump_spec=pump_spec)
        if uncertainty:
            standard.append(seq.advantages)
            ticks = credit(seq, .8, .95, log_menus=[item[4] for item in t])
            clocks.append((seq, ticks, standard[-1]))
        if windows is not None:
            masks.append((seq, windows))
        sequences.append(seq)
    if len(sequences) != 2 * games:
        raise RuntimeError('Missing one or more seat trajectories')
    clock_info = {}
    prior_returns = None
    if runner_critic is not None:
        prior_returns, clock_info['runner_critic'] = _runner_targets(sequences, games, runner_critic)
    elif two_step:
        from two_step_credit import adjust
        if two_step is not True and two_step != 'runner':
            raise ValueError('Unknown two-step actor scope')
        standard, clock_info['two_step_credit'] = adjust(sequences, games, results=results,
                                                         runner_only=two_step == 'runner')
    elif robust:
        from robust_actor import bound_actor
        standard = [seq.advantages.copy() for seq in sequences]
        clock_info['robust_actor'] = bound_actor(sequences)
    elif uncertainty:
        clock_info['uncertainty_gae'] = uncertainty_summary(clocks)
    elif focus:
        menus = ([item[4] for item in t] for t in trajectories)
        clock_info['decision_critic'] = decision_critic(sequences, menus)
    elif paired_actor is not None:
        from paired_actor import adjust
        if paired_actor == 'joint':
            standard = [seq.advantages.copy() for seq in sequences]
        clock_info['paired_actor'] = adjust(sequences, trajectories, traces, digests, paired_actor)

    behavior = _hash_behavior(sequences, clock_info, standard, gru_width, focus, prior_returns)
    return sequences, masks, digest, behavior, decisions, clock_info


def _hash_behavior(sequences, clock_info, standard=None, gru_width=None, focus=False, prior_returns=None):
    # Preserve the original PPO input digest and separately hash the actual
    # transformed inputs, after any rollout-wide treatment has run.
    behavior = hashlib.sha256()
    baseline = hashlib.sha256() if standard or gru_width is not None or focus or prior_returns else None
    for i, seq in enumerate(sequences):
        logp, values, history = zip(*seq.behavior, strict=True)
        header = len(seq.rows).to_bytes(4, 'little')
        behavior.update(header)
        if baseline is not None:
            baseline.update(header)
        for array in (logp, values, history, seq.returns):
            payload = np.asarray(array, dtype='<f4', order='C')
            behavior.update(payload)
            if baseline is not None:
                if array is history and gru_width is not None:
                    # Compare shared inputs to the ordinary parent, excluding
                    # only the appended raw observations from the comparison.
                    # The real PPO digest above still binds every byte.
                    if payload.ndim != 2 or not 0 < gru_width < payload.shape[1]:
                        raise ValueError('Expected a GRU state followed by a Recent window')
                    payload = np.ascontiguousarray(payload[:, :gru_width])
                if array is seq.returns and prior_returns is not None:
                    payload = np.asarray(prior_returns[i], dtype='<f4')
                baseline.update(payload)
        if baseline is not None:
            baseline.update(np.asarray(standard[i] if standard else seq.advantages, dtype='<f4'))
        behavior.update(np.asarray(seq.advantages, dtype='<f4'))
        if focus or prior_returns is not None:
            behavior.update(np.asarray(seq.value_weights, dtype='<f4'))
    if baseline is not None:
        clock_info['baseline_behavior_sha256'] = baseline.hexdigest()
    return behavior


def _terminal_credit(prepared, games):
    """Keep the audited controller inputs, returns and original credit independently checkable."""
    from terminal_mix import adjust
    sequences, masks, digest, ordinary, decisions, info = prepared
    if masks or info:
        raise ValueError('Expected ordinary actor and critic targets')
    standard = [seq.advantages.copy() for seq in sequences]
    info['terminal_mix'] = adjust(sequences, games, decisions)
    actual = _hash_behavior(sequences, info, standard=standard)
    if info['baseline_behavior_sha256'] != ordinary.hexdigest() or actual.digest() == ordinary.digest():
        raise ValueError('Changed ordinary PPO inputs or missing terminal credit')
    return sequences, masks, digest, actual, decisions, info


def _history_credit(prepared, trajectories, sim, critic, iteration):
    """Consume only an accepted rollout. Never train on speculative rows."""
    from history_targets import adjust
    sequences, masks, digest, ordinary, decisions, info = prepared
    if masks or info or critic.updates != iteration:
        raise ValueError('Expected ordinary credit and an aligned history critic')
    begin = perf_counter()
    standard, metrics = adjust(sequences, trajectories, sim.trace, sim.digests, critic)
    info['history_critic'] = metrics
    info['baseline_behavior_sha256'] = ordinary.hexdigest()
    actual = _hash_behavior(sequences, info)
    if (critic.updates != iteration+1 or sum(metrics[s]['voluntary'] for s in ('corp', 'runner')) != decisions
            or (actual.digest() == ordinary.digest()) != (iteration == 0)
            or any(len(seq.rows) != len(prev) for seq, prev in zip(sequences, standard, strict=True))):
        raise ValueError('Unaligned history targets or first update')
    info['history_s'] = perf_counter()-begin
    return sequences, masks, digest, actual, decisions, info


def _check_robust_actor(args):
    if hasattr(args, 'paired_actor') and (
            args.paired_actor not in ('control', 'joint') or args.epochs != 2 or args.audit_workers <= 0
            or args.reference or not getattr(args, 'current_links', False) or not args.forced_passes
            or getattr(args, 'overlap_credit', False) or args.pump_gae or getattr(args, 'uncertainty_gae', False)
            or getattr(args, 'robust_actor', False) or getattr(args, 'decision_critic', False)
            or hasattr(args, 'recent_seed') or getattr(args, 'action_attention_lr', None) is not None):
        raise ValueError('--paired-actor requires compact 9-pass, two audited epochs and ordinary post-audit credit')
    if getattr(args, 'decision_critic', False) and (
            args.epochs != 2 or args.audit_workers <= 0 or args.reference or args.pump_gae
            or getattr(args, 'uncertainty_gae', False) or getattr(args, 'robust_actor', False)
            or hasattr(args, 'recent_seed')):
        raise ValueError('--decision-critic requires two audited epochs and ordinary credit and history')
    if getattr(args, 'robust_actor', False) and (
            args.epochs <= 0 or args.audit_workers <= 0 or args.reference
            or args.pump_gae or getattr(args, 'uncertainty_gae', False)):
        raise ValueError('--robust-actor requires audited positive epochs and standard GAE')


def _check_recent(args):
    if not hasattr(args, 'recent_seed'):
        return
    if (type(args.recent_seed) is not int or not 0 <= args.recent_seed < 2**63 or args.transfer
            or not (getattr(args, 'resume', None) or (args.checkpoint and getattr(args, 'resumable', False)))
            or args.audit_workers <= 0 or args.reference or args.epochs <= 0):
        raise ValueError('--recent-seed requires a nonnegative 63-bit seed, audited updates and '
                         '--checkpoint with --resumable or an existing --resume')


def _check_critic_loss(args):
    if not hasattr(args, 'critic_loss'):
        return
    if (args.critic_loss != 'soft' or not getattr(args, 'current_links', False) or not args.forced_passes
            or args.epochs != 2 or not args.stream_audit or args.audit_workers <= 0 or args.reference
            or not args.resident or not getattr(args, 'ppo_no_prefill', False) or args.pump_gae
            or args.action_attention_lr is not None or any(hasattr(args, k) for k in (
                'structured_runs', 'linked_choices', 'recent_seed', 'paired_actor', 'decision_critic',
                'uncertainty_gae', 'robust_actor', 'queued_ppo', 'conversion_rounds', 'block_sample',
                'runner_critic', 'freeze_board'))):
        raise ValueError('Soft critic loss requires two audited compact 9 PPO passes with ordinary credit')


def _check_runner_critic(args):
    if not hasattr(args, 'runner_critic'):
        return
    decay, weight = args.runner_critic
    if (decay not in (.95, .98) or not .1 <= weight <= 1. or (decay == .95 and weight != 1.)
            or not getattr(args, 'current_links', False) or not args.forced_passes or not args.stream_audit
            or args.epochs != 2 or args.audit_workers <= 0 or args.reference or not args.resident
            or not getattr(args, 'ppo_no_prefill', False) or args.pump_gae or args.action_attention_lr is not None
            or any(hasattr(args, k) for k in ('recent_seed', 'paired_actor', 'decision_critic',
                                              'uncertainty_gae', 'robust_actor', 'queued_ppo',
                                              'conversion_rounds', 'block_sample'))):
        raise ValueError('Runner critic requires a two-pass compact 9 study, .95/1 or .98 with weight in [.1,1]')


def _check_block_sample(args):
    if not hasattr(args, 'block_sample'):
        return
    if (args.block_sample not in ('priority', 'uniform') or not getattr(args, 'current_links', False)
            or not getattr(args, 'forced_passes', False)
            or args.epochs != 2 or not args.resident or args.audit_workers <= 0 or args.reference
            or not args.stream_audit or args.seed < 0 or args.batch < 2 * args.length or args.pump_gae
            or args.action_attention_lr is not None or any(hasattr(args, k) for k in (
                'queued_ppo', 'conversion_rounds', 'recent_seed', 'uncertainty_gae',
                'robust_actor', 'decision_critic', 'paired_actor'))):
        raise ValueError('Block sampling requires two streamed, audited compact 9 PPO epochs with ordinary credit')


def _schedule(args):
    if hasattr(args, 'conversion_rounds') or hasattr(args, 'ppo_no_prefill'):
        import native_schedule
        native_schedule.validate(args)
        return native_schedule


def _check_structured(args):
    structured = getattr(args, 'structured_runs', False)
    choices = getattr(args, 'linked_choices', False)
    if structured and choices:
        raise ValueError('Choose either --structured-runs or --linked-choices')
    if structured or choices:
        flag = '--structured-runs' if structured else '--linked-choices'
        if not args.forced_passes or not getattr(args, 'current_links', False):
            raise ValueError(f'{flag} requires --forced-passes and current links')
        if any(hasattr(args, k) for k in ('paired_actor', 'block_sample', 'runner_critic')):
            raise ValueError(f'Compact 9 treatments cannot use {flag}')


def run(args, *, league=None, staging=None, stop_after=None, pool=None, profile_release=False,
        curriculum=None, specialists=None):
    if specialists is not None and (league or pool or staging or curriculum or stop_after or profile_release
            or not all(getattr(args, k, False) for k in ('persistent_audit', 'stream_audit', 'audit_workers',
                'repair_mismatches', 'joint_recovery', 'carry_adam', 'shared_encoder'))):
        raise ValueError('Seat specialists need standalone audited two-pass training')
    if hasattr(args, 'natural_starts') != (curriculum is not None):
        raise ValueError('Expected the matching natural-start schedule')
    if curriculum is not None and (league or pool or staging or stop_after or getattr(args, 'overlap_credit', False)
            or not all(getattr(args, k, False) for k in ('persistent_audit', 'stream_audit', 'audit_workers',
                'repair_mismatches', 'joint_recovery', 'carry_adam', 'resumable', 'shared_encoder'))):
        raise ValueError('Natural starts require verified standalone training without speculative credit')
    if pool is not None and (league is not None or staging is not None or stop_after is not None
                             or not getattr(args, 'resume', None) or not getattr(args, 'persistent_audit', False)):
        raise ValueError('Pooled updates require a separate, resumed experiment')
    if stop_after is not None and (league is None or type(stop_after) is not int or stop_after != 2):
        raise ValueError('Only the first crossed update may run as a timing pilot')
    if staging is not None and (league is not None or not all(getattr(args, k, False) for k in
            ('persistent_audit', 'stream_audit', 'overlap_credit', 'repair_mismatches',
             'shared_encoder', 'joint_recovery', 'resumable'))):
        raise ValueError('CPU preparation requires ordinary shared training with persistent verification')
    _check_structured(args)
    if getattr(args, 'freeze_board', False) and (
            not (args.checkpoint or getattr(args, 'resume', None)) or args.transfer
            or not getattr(args, 'current_links', False) or not args.forced_passes
            or not args.audit_workers or args.reference or args.epochs != 2):
        raise ValueError('Board freezing requires a compact parent, independent audits and two PPO passes')
    _check_critic_loss(args)
    _check_runner_critic(args)
    _check_block_sample(args)
    _check_robust_actor(args)
    _check_recent(args)
    if getattr(args, 'current_links', False) and args.epochs and not (args.reference or args.audit_workers):
        raise ValueError('Current-link native updates require independent TypeScript verification')
    if getattr(args, 'overlap_credit', False) and not (args.stream_audit and args.audit_workers):
        raise ValueError('Overlapping credit requires a streaming audit')
    if getattr(args, 'staggered_audit', False) and getattr(args, 'audit_chunk', None) != 128:
        raise ValueError('Staggered replay requires --audit-chunk 128')
    if hasattr(args, 'audit_chunk') and not (
            getattr(args, 'persistent_audit', False) and getattr(args, 'joint_recovery', False)
            and args.repair_mismatches and 1 <= args.audit_chunk <= POLICY_LIMIT):
        raise ValueError('Chunked replay requires persistent workers and joint mismatch recovery')
    if getattr(args, 'persistent_audit', False):
        if not (args.stream_audit and args.audit_workers):
            raise ValueError('Persistent workers require a streaming audit')
        from native_audit import AuditWorkers
        with AuditWorkers() as workers:
            return _train(args, workers, league=league, staging=staging, stop_after=stop_after, pool=pool,
                          profile_release=profile_release, curriculum=curriculum, specialists=specialists)
    if league is not None:
        raise ValueError('Reciprocal learners require persistent audit')
    return _train(args, None, profile_release=profile_release)


def _align_temperature(net):
    """Train at the development policy's .6 temperature on both sides.

    Apply once before log_softmax in both collection and PPO, including
    the CUDA captures. Only the native training instance owns this hook.
    The checkpoint stores ordinary logits for the standard evaluator.
    """
    def scale(_module, _inputs, output):
        return (output[0] / .6, *output[1:])

    return net.register_forward_hook(scale)


def _train(args, audit_session, *, league=None, staging=None, stop_after=None, pool=None, profile_release=False,
           curriculum=None, specialists=None):
    schedule = _schedule(args)
    torch.set_num_threads(2)
    torch.manual_seed(args.seed)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    device = torch.device(args.device)
    if args.bf16 and device.type != 'cuda':
        raise ValueError('Use CUDA for bfloat16')
    rng = np.random.default_rng(args.seed)
    corp_text = getattr(args, 'corp_text', False)
    current_links = getattr(args, 'current_links', False)
    structured_runs = getattr(args, 'structured_runs', False)
    linked_choices = getattr(args, 'linked_choices', False)
    access_links = getattr(args, 'access_links', False)
    run_history = args.run_history or corp_text or access_links
    captions = args.captions or run_history
    packed_rollout = getattr(args, 'packed_rollout', False)
    pinned_readback = getattr(args, 'pinned_readback', False)
    split = getattr(args, 'split_cohorts', False)
    pipeline = getattr(args, 'pipeline', False)
    early = getattr(args, 'early_frame', None)
    dispatch = getattr(args, 'dispatch_before_record', False)
    if dispatch and (not packed_rollout or not pinned_readback or not args.audit_workers
                     or not args.stream_audit or split or pipeline or args.reference or early is not None):
        raise ValueError('Dispatch before recording needs one packed, pinned and audited shadow rollout')
    if early is not None and (split or not packed_rollout or args.reference or not args.audit_workers
                              or not args.stream_audit or not args.forced_passes or not captions
                              or os.environ.get('TRACE7_WIRE_LISTS') == '1'):
        raise ValueError('Early inference requires a packed single shadow driver with streaming verification')
    if split and not (packed_rollout and not args.reference and args.audit_workers and args.stream_audit):
        raise ValueError('Split cohorts require packed native self-play and the live referee')
    if pipeline and not (split and pinned_readback):
        raise ValueError('Pipelining requires two cohorts with pinned score readback')
    if pinned_readback and not packed_rollout:
        raise ValueError('Asynchronous readback requires packed self-play')
    defer_hashes = getattr(args, 'defer_hashes', False)
    if defer_hashes and not (packed_rollout and args.audit_workers and not args.reference):
        raise ValueError('Deferred hashing requires packed and audited native self-play')
    if packed_rollout and not captions:
        raise ValueError('Packed rollouts require compact v5 or later')
    subroutines = args.subroutines or captions
    live_ice = args.live_ice or subroutines
    spec = manual_schema(args.runtime, args.forced_passes, live_ice, subroutines, captions, run_history,
                         corp_text, access_links, current_links, structured_runs, linked_choices)
    raw = args.workload.read_bytes()
    rounds = schedules(json.loads(raw), args.iterations, args.parallel)
    for source in rounds:
        if (type(source.get('linked_choices', False)) is not bool or source.get('linked_choices')
                and (not linked_choices or source.get('current_links') is not True
                     or source.get('forced_passes') is not True)):
            raise ValueError('Choice workload requires --linked-choices, current links and forced passes')
        if (type(source.get('structured_runs', False)) is not bool or source.get('structured_runs')
                and (not structured_runs or source.get('current_links') is not True
                     or source.get('forced_passes') is not True)):
            raise ValueError('Structured workload requires --structured-runs, current links and forced passes')
    resume = getattr(args, 'resume', None)
    boundary = None
    if resume or getattr(args, 'resumable', False):
        from native_resume import Boundary
        boundary = Boundary(args, raw)
    if resume:
        model, state = boundary.read(args, spec, rounds)
        if ('specialist' in state['metadata']) != (specialists is not None):
            raise ValueError('A specialist restart needs both policies from a single verified pair')
        if 'reciprocal' in state['metadata']:
            raise ValueError('A coupled checkpoint requires both policies and their transfer receipts')
        if state['metadata'].get('paired_actor') != getattr(args, 'paired_actor', None):
            raise ValueError('Changed paired actor mode')
        for key in ('conversion_rounds', 'ppo_no_prefill', 'block_sample', 'critic_loss', 'runner_critic',
                    'freeze_board', 'shared_encoder', 'pair_gradients', 'carry_adam', 'seat_critic', 'two_step_credit', 'self_clone',
                    'seat_projection', 'align_temperature', 'play_prior', 'history_critic', 'runner_effects', 'terminal_mix',
                    'bounded_hedge', 'anchor_credit', 'reference_kl', 'streaming_encoder', 'interaction_gain'):
            if (key in state['metadata']) != hasattr(args, key) or (
                    hasattr(args, key) and (type(state['metadata'][key]) is not type(getattr(args, key))
                                            or state['metadata'][key] != getattr(args, key))):
                raise ValueError('Changed PPO schedule metadata')
        layout_options(args, model.config)
        teacher_free = state['metadata']['teacher_free']
    else:
        model, teacher_free = initialize(args, spec, device)
    mechanics_weight = getattr(args, 'mechanics_weight', DEFAULT_MECHANICS_WEIGHT)
    check_mechanics_weight(mechanics_weight, model)
    treatment = {} if mechanics_weight == DEFAULT_MECHANICS_WEIGHT else dict(mechanics_weight=mechanics_weight)
    if getattr(args, 'align_temperature', False):
        if not teacher_free or args.reference or not args.audit_workers or args.epochs != 2:
            raise ValueError('Temperature comparison requires audited two-pass Scratch training')
        _align_temperature(model)
        treatment['align_temperature'] = True
    if getattr(args, 'seat_projection', False):
        if teacher_free is not True or (resume and model.runner_projection is None):
            raise ValueError('Seat projection requires Scratch and a matching architecture on resume')
        model.enable_seat_projection()
        treatment['seat_projection'] = True
    elif model.runner_projection is not None:
        raise ValueError('Use --seat-projection to continue a seat-specific checkpoint')
    if schedule:
        if not teacher_free or model.config.get('action_attention') or model.config.get('relation_attention'):
            raise ValueError('PPO schedule requires ordinary teacher-free Scratch')
        treatment.update({k: vars(args)[k] for k in ('conversion_rounds', 'ppo_no_prefill') if hasattr(args, k)})
    if hasattr(args, 'critic_loss'):
        if teacher_free is not True:
            raise ValueError('Soft critic loss requires teacher-free Scratch')
        treatment['critic_loss'] = args.critic_loss
    runner_critic = getattr(args, 'runner_critic', None)
    if runner_critic is not None:
        if teacher_free is not True:
            raise ValueError('Runner critic requires teacher-free Scratch')
        treatment['runner_critic'] = runner_critic
    if hasattr(args, 'block_sample'):
        if not teacher_free or model.config.get('action_attention') or model.config.get('relation_attention'):
            raise ValueError('Block sampling requires ordinary teacher-free Scratch')
        treatment['block_sample'] = args.block_sample
    if hasattr(args, 'recent_seed'):
        if model.config.get('relation_attention') != 'recent' or not teacher_free:
            raise ValueError('Missing teacher-free Recent architecture')
        treatment['recent_seed'] = args.recent_seed
    attention_rate = getattr(args, 'action_attention_lr', None)
    if getattr(args, 'freeze_board', False):
        if (teacher_free is not True or model.config.get('relation_attention')
                or model.config.get('action_attention') or attention_rate is not None):
            raise ValueError('Board freezing requires ordinary teacher-free Scratch')
        # requires_grad is absent from the state dict. Reapply before AdamW
        # is constructed so resume checks the exact trainable parameter order.
        freeze_board_encoder(model)
        treatment['freeze_board'] = True
    opt = native_optimizer(model, args.lr, attention_rate)
    if attention_rate is not None:
        treatment['action_attention_lr'] = attention_rate
    uncertainty = getattr(args, 'uncertainty_gae', False)
    if uncertainty:
        treatment['uncertainty_gae'] = True
    robust = getattr(args, 'robust_actor', False)
    if robust:
        treatment['robust_actor'] = True
    focus = getattr(args, 'decision_critic', False)
    if focus:
        if not teacher_free:
            raise ValueError('Decision critic requires teacher-free Scratch')
        treatment['decision_critic'] = True
    paired_actor = getattr(args, 'paired_actor', None)
    if paired_actor is not None:
        if teacher_free is not True:
            raise ValueError('Paired actor requires teacher-free Scratch')
        treatment['paired_actor'] = paired_actor
    queued = getattr(args, 'queued_ppo', False)
    if queued:
        treatment['queued_ppo'] = True
    encoder_library = None
    if getattr(args, 'shared_encoder', False):
        import encoder_live
        encoder_library = encoder_live.check(args, model, teacher_free)
        treatment['shared_encoder'] = True
    two_step = getattr(args, 'two_step_credit', False)
    if two_step:
        if not (teacher_free and encoder_library and boundary and getattr(args, 'carry_adam', False)
                and not hasattr(args, 'seat_critic') and not getattr(args, 'pair_gradients', False)):
            raise ValueError('Two-step credit requires audited shared-encoder Scratch with inherited AdamW')
        treatment['two_step_credit'] = two_step
    if hasattr(args, 'bounded_hedge'):
        if not (teacher_free and encoder_library and boundary and getattr(args, 'carry_adam', False)
                and not two_step and not any(hasattr(args, k) for k in
                    ('self_clone', 'seat_critic', 'play_prior', 'runner_effects', 'history_critic'))
                and not getattr(args, 'pair_gradients', False)):
            raise ValueError('Bounded Hedge requires audited shared-encoder Scratch with inherited AdamW')
        treatment['bounded_hedge'] = True
    if hasattr(args, 'self_clone'):
        if not (teacher_free and encoder_library and boundary and getattr(args, 'carry_adam', False)
                and not two_step and not hasattr(args, 'seat_critic') and not getattr(args, 'pair_gradients', False)):
            raise ValueError('Self-cloning requires ordinary audited shared-encoder Scratch with inherited AdamW')
        treatment['self_clone'] = args.self_clone
    if hasattr(args, 'seat_critic'):
        if not (encoder_library and teacher_free and boundary and len(args.seat_critic) == 2
                and all(0 <= value <= 1 for value in args.seat_critic)
                and getattr(args, 'critic_share', 1.) == 1.
                and not any(getattr(args, k, False) for k in ('carry_adam', 'pair_gradients'))):
            raise ValueError('Seat critic requires two valid shares and resumable shared-encoder Scratch')
        treatment['seat_critic'] = list(args.seat_critic)
    if getattr(args, 'pair_gradients', False):
        if not encoder_library:
            raise ValueError('Pairing requires audited shared-encoder training')
        treatment['pair_gradients'] = True
    lookup = 'dense'
    if getattr(args, 'catalogue_embedding', False):
        lookup = 'embedding'
        treatment['catalogue_embedding'] = True
    elif getattr(args, 'catalogue_padding', False):
        lookup = 'padding'
        treatment['catalogue_padding'] = True
    if getattr(args, 'carry_adam', False):
        if not (boundary and encoder_library and teacher_free and not args.transfer
                and not getattr(args, 'pair_gradients', False)):
            raise ValueError('Carry AdamW only for verified Scratch shared-encoder forks')
        treatment['carry_adam'] = True
        if not resume:
            from native_resume import start_with_moments
            start_with_moments(model, opt, args.checkpoint, boundary.initial)
    streaming = getattr(args, 'streaming_encoder', None)
    if streaming is not None:
        import streaming_resident
        if not (encoder_library and boundary and teacher_free and staging is None and pool is None
                and league is None and args.stream_audit and args.repair_mismatches and args.bf16
                and treatment == dict(queued_ppo=True, shared_encoder=True, catalogue_padding=True,
                                      carry_adam=True, ppo_no_prefill=True)
                and not any(hasattr(args, k) for k in ('play_prior', 'runner_effects', 'terminal_mix',
                                                        'history_critic', 'anchor_credit', 'reference_kl'))
                and hashlib.sha256(streaming_resident.LIBRARY.read_bytes()).hexdigest() == streaming):
            raise ValueError('Expected ordinary audited Scratch training and the pinned streaming library')
        treatment['streaming_encoder'] = streaming
    if hasattr(args, 'interaction_gain'):
        from interaction_adam import append_interaction
        gain = args.interaction_gain
        ordinary = dict(queued_ppo=True, shared_encoder=True, catalogue_padding=True,
                        carry_adam=True, ppo_no_prefill=True)
        if streaming is not None:
            ordinary['streaming_encoder'] = streaming
        if (not (teacher_free and encoder_library and boundary and args.stream_audit and args.repair_mismatches)
                or treatment != ordinary or staging is not None or pool is not None or league is not None
                or any(hasattr(args, k) for k in ('play_prior', 'runner_effects', 'terminal_mix',
                                                  'history_critic', 'anchor_credit', 'reference_kl'))):
            raise ValueError('Interaction fork requires ordinary shared-encoder Scratch and audited AdamW')
        if resume:
            if model.interaction is None or model.interaction.gain != gain:
                raise ValueError('Different interaction on resume')
        else:
            append_interaction(model, opt, gain)
        treatment['interaction_gain'] = gain
    elif model.interaction is not None:
        raise ValueError('Use --interaction-gain to resume the interaction fork')
    history = anchor = None
    direct = hasattr(args, 'reference_kl')
    if direct or any(hasattr(args, k) for k in ('play_prior', 'history_critic', 'runner_effects', 'terminal_mix', 'anchor_credit')):
        ordinary = dict(queued_ppo=True, shared_encoder=True, catalogue_padding=True,
                        carry_adam=True, ppo_no_prefill=True)
        if (teacher_free is not True or not boundary or not encoder_library or pool is not None
                or league is not None or staging is not None or args.epochs != 2 or treatment != ordinary
                or not args.stream_audit or not args.repair_mismatches or not args.audit_workers):
            raise ValueError('Expected ordinary audited two-pass shared-encoder Scratch')
    if direct or hasattr(args, 'anchor_credit'):
        objective = 'reference_kl' if direct else 'anchor_credit'
        if (getattr(args, objective) is not True or args.parallel != 384 or not packed_rollout
                or not args.bf16 or not args.cuda_graphs or not pinned_readback or split or pipeline
                or (direct and (hasattr(args, 'anchor_credit') or curriculum is not None or specialists is not None))
                or any(hasattr(args, k) for k in ('play_prior', 'runner_effects', 'history_critic', 'terminal_mix'))):
            raise ValueError('Expected single-actor frozen reference comparison')
        if direct:
            import reference_kl
            saved = state['metadata']['resume'].get('reference_state') if resume else None
            anchor = reference_kl.Reference(model, boundary.initial, boundary.start, saved)
            del saved
        else:
            from anchor_learner import Anchor
            anchor = Anchor.restore(model, boundary) if resume else Anchor(model, boundary.initial)
        treatment[objective] = True
    if hasattr(args, 'terminal_mix'):
        if args.terminal_mix is not True or any(hasattr(args, key) for key in (
                'play_prior', 'history_critic', 'runner_effects')):
            raise ValueError('Isolate terminal actor credit from other interventions')
        treatment['terminal_mix'] = True
    if hasattr(args, 'runner_effects'):
        if model.effects is None or not args.resident:
            raise ValueError('Runner effects require the resident mechanics loss')
        treatment['runner_effects'] = args.runner_effects
    if hasattr(args, 'history_critic'):
        from history_critic import Critic
        history = Critic(args.history_critic)
        treatment['history_critic'] = args.history_critic
        if resume:
            history.load_state_dict(state['metadata']['resume']['history_state'])
            if history.updates != boundary.start:
                raise ValueError('Mismatched history critic age')
    if hasattr(args, 'play_prior'):
        from play_prior import install
        expected = state['metadata']['prior_sha256'] if resume else None
        if resume and not isinstance(expected, str):
            raise ValueError('Missing play offsets digest')
        treatment.update(play_prior=args.play_prior, prior_sha256=install(model, args.play_prior, expected=expected))
    if resume:
        boundary.restore(model, state, opt, rng)
        del state
        if pool is not None:
            pool.begin(model, opt, boundary, args)
    graphs = {'net': RolloutGraphs(model, args.bf16, compact=args.compact_graphs)} if args.cuda_graphs else None
    simulate = play if curriculum is None else curriculum.play
    if specialists is not None:
        specialists.begin(args, model, opt, rng, graphs, boundary, rounds, teacher_free, treatment, encoder_library)
        simulate = specialists.play
    source_hash = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest() if args.checkpoint else None
    if boundary and not resume and boundary.initial != source_hash:
        raise ValueError('Initial weights changed during loading')
    record = dict(vars(args), checkpoint_sha256=source_hash, profile=spec['profile'],
                  workload_sha256=hashlib.sha256(raw).hexdigest())
    if boundary:
        record.update(initial_sha256=boundary.initial, start_iteration=boundary.start)
    for k in ('mechanics_weight', 'action_attention_lr'):
        if k not in treatment:
            record.pop(k, None)
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / 'args.json').write_text(json.dumps(record, default=str), encoding='utf8')
    # Retain the full authenticated schedule and optimizer configuration
    # when stopping a parity pilot after the first resumed update.
    if stop_after is not None and (not boundary or boundary.start != 1 or stop_after >= len(rounds)):
        raise ValueError('Expected a complete schedule resumed at the first visit')
    for i, source in enumerate(rounds):
        if i == stop_after:
            break
        if boundary and i < boundary.start:
            continue
        info = dict(source, forced_passes=args.forced_passes, live_ice=live_ice,
                    subroutines=subroutines, captions=captions)
        if corp_text:
            info['corp_text'] = True
        elif info.get('corp_text'):
            raise ValueError('Corp caption workload requires --corp-text')
        if access_links:
            info['access_links'] = True
        elif info.get('access_links'):
            raise ValueError('Access link workload requires --access-links')
        if current_links:
            info['current_links'] = True
        elif info.get('current_links'):
            raise ValueError('Current link workload requires --current-links')
        if structured_runs:
            info['structured_runs'] = True
        if linked_choices:
            info['linked_choices'] = True
        if run_history:
            info['run_history'] = True
        elif info.get('run_history'):
            raise ValueError('History workload requires --run-history')
        info.pop('result', None)
        if args.audit_workers:
            info.setdefault('mode', 'policy')
            info.setdefault('warmup', 0)
        file = args.output / f'{i:04d}.json'
        file.write_text(json.dumps(info), encoding='utf8')
        if device.type == 'cuda':
            torch.cuda.reset_peak_memory_stats(device)
        cpu_start = process_time()
        start = perf_counter()
        if pool is not None:
            treatment['pool'] = pool.prepare(model, opt, i)
        if args.stream_audit:
            from native_audit import ChunkAudit, StreamAudit
            if hasattr(args, 'audit_chunk'):
                verifier = ChunkAudit(file, args.runtime, args.audit_workers, chunk_size=args.audit_chunk,
                                      staggered=getattr(args, 'staggered_audit', False),
                                      report_mismatch=True, session=audit_session)
            else:
                verifier = StreamAudit(file, args.runtime, args.audit_workers,
                                       report_mismatch=args.repair_mismatches, session=audit_session)
        else:
            verifier = nullcontext()
        prepared = None
        gru_width = model.width if hasattr(args, 'recent_seed') else None
        provisional = None
        early_stage_s = early_credit_s = 0.
        stage_requested = staging is not None and staging.enabled(i)
        overlap = getattr(args, 'overlap_credit', False)
        pump_spec = spec if args.pump_gae else None
        with verifier as audit:
            if split:
                from native_cohorts import Cohorts
                sim = Cohorts(file, args.exe, audit=audit, defer_hashes=defer_hashes)
            else:
                sim = Manual(file, args.exe, args.reference, shadow=bool(args.audit_workers),
                             audit=audit, defer_hashes=defer_hashes, save_failure=True)
            settings = dict(runtime=args.runtime, parallel=info['parallel'], seed=info['seed'], maxSteps=POLICY_LIMIT,
                            profile=True, bf16=args.bf16)
            jobs = [dict(index=j, corp='net', runner='net') for j in range(info['games'])]
            # Recovery replays the original indices in one TS subset. Only
            # the primary provisional rollout may use independent Rust shards.
            primary = dict(settings, workers=2, groups=2) if split else settings
            results, trajectories = simulate(primary, jobs, {'net': model}, sample=True, record=True,
                                         simulator=sim, graphs=graphs, packed_rollout=packed_rollout,
                                         record_menu=uncertainty or focus or anchor is not None,
                                         record_order=paired_actor is not None or history is not None or anchor is not None,
                                         pinned_readback=pinned_readback, pipeline=pipeline,
                                         **({'dispatch_before_record': True} if dispatch else {}),
                                         **({'early_frame': early} if early is not None else {}))
            choices = file.with_suffix('.choices.json')
            choices.write_text(json.dumps(sim.trace), encoding='utf8')
            if args.audit_workers:
                native_seconds = perf_counter() - start
                retired = [j for j, result in enumerate(results) if result['winner'] is None]
                def subset_file(ids, tag):
                    # Re-run both seats before updating weights. The subset's
                    # local indices address buffers, its ordinals seed games.
                    subset = file.with_suffix(f'.{tag}.json')
                    width = min(len(ids), info['parallel'])
                    retry_spec = dict(info, games=len(ids), parallel=width, ordinals=ids,
                                      pairs=[info['pairs'][j % len(info['pairs'])] for j in ids])
                    subset.write_text(json.dumps(retry_spec), encoding='utf8')
                    return subset, width

                def replay(ids, tag, stream):
                    subset, width = subset_file(ids, tag)
                    retry = Manual(subset, args.exe, True, retry=ids, audit=stream, defer_hashes=defer_hashes)
                    recovered, fresh = simulate(dict(settings, parallel=width), [jobs[j] for j in ids],
                                            {'net': model}, sample=True, record=True, simulator=retry, graphs=graphs,
                                            packed_rollout=packed_rollout, pinned_readback=pinned_readback,
                                            record_order=paired_actor is not None or history is not None or anchor is not None,
                                            record_menu=uncertainty or focus or anchor is not None)
                    return recovered, fresh, retry

                pending = retired if getattr(args, 'joint_recovery', False) else []
                if retired and not pending:
                    choices.rename(file.with_suffix('.provisional.json'))
                    trajectories = replace_games(results, trajectories, sim, *replay(retired, 'retry', audit))
                    choices.write_text(json.dumps(sim.trace), encoding='utf8')
                differences = {}
                repair_seconds = 0.

                def repair(disputed):
                    nonlocal trajectories, repair_seconds, prepared, provisional
                    # A replaced deal can change seat order and every digest.
                    prepared = provisional = None
                    if set(disputed).intersection(retired):
                        raise ValueError('Reference recovery failed independent audit')
                    begin = perf_counter()
                    # Preserve the original complete transcript and conflicting
                    # evidence, including failures that only changed the digest.
                    evidence = {j: dict(referee=ref, native=results[j], digest=sim.digests[j])
                                for j, ref in disputed.items()}
                    if disputed:
                        file.with_suffix('.disputes.json').write_text(json.dumps(evidence), encoding='utf8')
                        choices.rename(file.with_suffix('.disputed.json'))
                    if pending:
                        # Preserve the untouched Rust prefixes, including both
                        # kinds of failure. Keep the two original ID manifests
                        # available to the differential replay tools.
                        if disputed:
                            file.with_suffix('.provisional.json').write_text(json.dumps(sim.trace), encoding='utf8')
                            subset_file(pending, 'retry')
                            subset_file(sorted(disputed), 'referee')
                        else:
                            choices.rename(file.with_suffix('.provisional.json'))
                    ids = sorted(pending + list(disputed))
                    tag = 'combined' if pending and disputed else ('retry' if pending else 'referee')
                    kept = retire_disputes(results, trajectories, disputed)
                    trajectories = replace_games(results, kept, sim, *replay(ids, tag, None))
                    choices.write_text(json.dumps(sim.trace), encoding='utf8')
                    differences.update(evidence)
                    repair_seconds = perf_counter()-begin

                before_check = perf_counter()
                if overlap and not retired:
                    # Complete transcripts are already with the TS workers.
                    # Locally invalid trajectories may still be replaced.
                    try:
                        prepared = _prepare_credit(results, trajectories, len(jobs), uncertainty, pump_spec,
                                                   two_step=two_step,
                                                   robust=robust, gru_width=gru_width, focus=focus,
                                                   runner_critic=runner_critic, anchor_menus=anchor is not None)
                    except (IndexError, ValueError, RuntimeError):
                        # Always run the independent audit. A surviving error
                        # fails the normal path before any optimizer step.
                        prepared = None
                    early_credit_s = perf_counter() - before_check
                    if stage_requested and prepared is not None:
                        # Host tables only. The learner gate and all accelerator
                        # work stay after finish(), even if no repair is needed.
                        begin_stage = perf_counter()
                        provisional = staging.prepare(prepared[0], model.spec, encoder_library)
                        early_stage_s = perf_counter() - begin_stage
                report = (audit.finish(results, sim.trace, sim.digests, retired=pending,
                                       repair=repair if args.repair_mismatches else None) if audit else
                          audit_games(file, args.runtime, args.audit_workers, results, sim.trace, sim.digests))
                if json.loads(file.read_bytes()) != sim.spec:
                    raise ValueError('Manual schedule changed during replay')
                checked = dict(native_s=native_seconds, replayed=sorted(retired+list(differences)),
                               disputed=list(differences), checked=report, streamed=bool(audit),
                               recovery_s=before_check-start-native_seconds+repair_seconds,
                               audit_s=perf_counter()-before_check-repair_seconds-early_credit_s-early_stage_s)
                file.with_suffix('.audit.json').write_text(json.dumps(checked), encoding='utf8')
                if getattr(args, 'staggered_audit', False):
                    print(json.dumps(dict(staggered_offered=audit.staggered_offered,
                                          staggered_sent=audit.staggered_sent)), flush=True)
                print(json.dumps(dict(native_s=native_seconds, replayed=checked['replayed'], verified=len(report),
                                      disputed=checked['disputed'], streamed=bool(audit),
                                      recovery_s=checked['recovery_s'], audit_s=checked['audit_s'])), flush=True)
        # Charge speculative credit and staging, even if discarded. The
        # audit timer covers only the remaining wait and verification.
        elapsed = perf_counter() - start - early_credit_s - early_stage_s
        overlap_info = (dict(early_credit_s=early_credit_s, reused_credit=prepared is not None)
                        if overlap else {})
        if staging is not None:
            overlap_info.update(early_stage_s=early_stage_s, reused_stage=provisional is not None,
                                stage_requested=stage_requested)
        if graphs:
            graph = graphs['net']
            print(json.dumps(dict(graphs=len(graph.entries), oom=len(graph.oom), replays=graph.replays,
                                  dynamic=graph.fallback, peak_MiB=torch.cuda.max_memory_allocated() // 2**20)), flush=True)
        if curriculum is not None:
            if prepared is not None or not teacher_free or not checked['streamed']:
                raise ValueError('Require the final audited Scratch batch before slicing credit')
            prepared = curriculum.accepted(i, trajectories, sim, checked)
            treatment['natural_starts'] = args.natural_starts
        if prepared is None:
            verified = (dict(paired_actor=paired_actor, traces=sim.trace, digests=sim.digests)
                        if paired_actor is not None else {})
            prepared = _prepare_credit(results, trajectories, len(jobs), uncertainty, pump_spec,
                                       two_step=two_step,
                                       robust=robust, gru_width=gru_width, focus=focus,
                                       runner_critic=runner_critic, anchor_menus=anchor is not None, **verified)
        if specialists is not None:
            # One physical rollout and joint audit. Train each seat exactly once
            # per pass and publish the two checkpoints as a single generation.
            specialists.update(i, prepared, results, trajectories, sim, checked, start)
            del prepared, trajectories
            continue
        if anchor is not None:
            sequences, masks, digest, original, decisions, info = prepared
            if (info or masks or provisional is not None or len(checked['checked']) != len(results)
                    or checked['disputed'] or not checked['streamed']):
                raise ValueError('Expected ordinary verified games for reference scoring')
            info['baseline_behavior_sha256'] = original.hexdigest()
            info[objective] = anchor.apply(sequences, trajectories, sim, i, decisions, graphs['net'])
            actual = _hash_behavior(sequences, info)
            if (actual.digest() == original.digest()) != (direct or i == 0):
                raise ValueError('Unexpected reference update')
            prepared = sequences, masks, digest, actual, decisions, info
        if hasattr(args, 'terminal_mix'):
            if provisional is not None or checked['disputed'] or len(checked['checked']) != len(results):
                raise ValueError('Terminal credit requires a verified, unstaged batch')
            prepared = _terminal_credit(prepared, len(results))
        if history is not None:
            prepared = _history_credit(prepared, trajectories, sim, history, i)
        # A reciprocal update must never exchange speculative or disputed
        # histories. The ordinary path and repair logic above stay identical.
        if league is not None:
            if not (boundary and teacher_free and args.stream_audit and args.repair_mismatches):
                raise ValueError('Reciprocal update without independent verification')
            prepared = league.accepted(i, prepared, results, trajectories, sim, checked)
            treatment['reciprocal'] = prepared[-1]['reciprocal']
        # Unpacking replaces the previous update's histories. Measure at
        # the original ownership boundaries, without retaining references.
        if profile_release:
            unpack_start, unpack_cpu = perf_counter(), thread_time()
        sequences, masks, digest, behavior, decisions, clock_info = prepared
        if profile_release:
            drop_start, drop_cpu = perf_counter(), thread_time()
        del prepared, trajectories
        if profile_release:
            drop_end, end_cpu = perf_counter(), thread_time()
            overlap_info['release'] = dict(unpack_s=drop_start-unpack_start, unpack_cpu_s=drop_cpu-unpack_cpu,
                                           drop_s=drop_end-drop_start, drop_cpu_s=end_cpu-drop_cpu)
            # Profile the already accepted histories, before either PPO shuffle.
            from play_counts import measure
            clock_info['plays'] = measure(sequences)
            clock_info['play_count_s'] = perf_counter()-drop_end
        if masks:
            print(json.dumps(dict(pump_advantage=pump_advantage(masks))), flush=True)
        print(json.dumps(dict(iteration=i, teacher_free=teacher_free, rollout_sha256=digest.hexdigest(),
                              behavior_sha256=behavior.hexdigest(), **clock_info,
                              forced_passes=sum(r.get('forced_passes', 0) for r in results),
                              games=len(results), corp_wins=sum(r['winner']=='corp' for r in results),
                              decisions=decisions, decisions_per_second=decisions/elapsed)), flush=True)
        credited = perf_counter()
        # Admit only the final credited batch after all repairs and audits.
        resident = encoder = None
        encoder_passes = []
        if provisional is not None:
            resident, encoder = provisional.stage(sequences, model.spec, model.device, args, encoder_library)
            provisional = None
        elif streaming is not None:
            if (len(checked['checked']) != len(results) or checked['disputed'] or not checked['streamed']
                    or hashlib.sha256(streaming_resident.LIBRARY.read_bytes()).hexdigest() != streaming):
                raise ValueError('Missing complete final audits or changed streaming library')
            from encoder_graph import Plan
            layout = streaming_resident.stage(sequences, model.spec, model.device)
            resident, encoder = layout.cache, Plan(layout, args, capture=True)
            del layout
        elif args.epochs and getattr(args, 'resident', False):
            from resident import Resident
            resident = Resident(sequences, model.spec, args.length, 'cpu' if encoder_library else model.device,
                                beliefs=False, pack_readout=getattr(args, 'pack_readout', False))
            if direct:
                reference_kl.stage(resident, sequences)
            if hasattr(args, 'runner_effects'):
                from effect_clock import retarget
                treatment['effect_receipt'] = retarget(resident, args.runner_effects)
            if encoder_library:
                resident, encoder = encoder_live.stage(resident, model.device, args, encoder_library)
        def phase_end():
            if device.type == 'cuda':
                torch.cuda.synchronize(device)
            return perf_counter()

        population = None
        if hasattr(args, 'block_sample'):
            from ppo_blocks import Population
            population = Population(sequences, args.length)
        staged = phase_end()
        epochs = [staged]
        timing = schedule.settings(args, i) if schedule else {}
        # Only the differentiable PPO path changes. Rollouts, referee retries
        # and saved inference models must keep the dense catalogue lookup.
        if lookup != 'dense':
            model.configure_indexing(lookup)
        try:
            for pass_index in range(args.epochs):
                options = {} if population is None else dict(
                    sampler=population.sampler(args.block_sample, args.seed, i, pass_index))
                if encoder is not None:
                    options['encoder'] = encoder
                with schedule.epoch_scope(opt, **timing) if schedule else nullcontext():
                    metrics = epoch(model, opt, sequences, args, rng, rl=True, resident=resident, **options)
                if queued:
                    check_queued_state(model, opt)
                if encoder is not None:
                    encoder_passes.append(metrics)
                print(json.dumps(dict(ppo=metrics)), flush=True)
                epochs.append(phase_end())
        finally:
            if lookup != 'dense':
                model.configure_indexing('dense')
        if encoder is not None:
            options.clear()
            timing['encoder'] = encoder_live.finish(encoder, opt, sum(len(s.rows) for s in sequences),
                                                   decisions, encoder_passes)
        del resident, population, encoder
        if args.epochs:
            extra = {}
            if boundary:
                extra = dict(before_publish=boundary.sync,
                             resume=boundary.snapshot(model, opt, rng, i, source, teacher_free, checked,
                                                      digest.hexdigest(), behavior.hexdigest()))
                if history is not None:
                    extra['resume']['history_state'] = history.state_dict()
                if direct:
                    extra['resume']['reference_state'] = anchor.snapshot()
            save(args.output / f'{i:04d}.pt', model, opt, (i+1)*args.epochs, teacher_free=teacher_free,
                 games=(i+1)*len(results), profile=spec['profile'],
                 source=boundary.source if boundary else str(args.checkpoint), **treatment, **extra)
            if pool is not None:
                pool.saved(args.output / f'{i:04d}.pt')
        end = phase_end()
        total = end - start
        print(json.dumps(dict(total_s=total, decisions_s=decisions/total, games_s=len(results)/total,
                              rollout_s=elapsed, credit_s=credited-start-elapsed-early_stage_s, staging_s=staged-credited+early_stage_s,
                              epochs_s=[b-a for a,b in zip(epochs, epochs[1:])], save_s=end-epochs[-1],
                              driver_cpu_s=process_time()-cpu_start, **overlap_info, **timing,
                              peak_MiB=torch.cuda.max_memory_allocated(device)//2**20 if device.type=='cuda' else 0)),
              flush=True)


def arguments(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('workload', type=Path)
    p.add_argument('output', type=Path)
    p.add_argument('--exe', type=Path, default=SCRIPT.parent / 'target' / 'release' / ('trace7-sim.exe' if os.name == 'nt' else 'trace7-sim'))
    p.add_argument('--runtime', default='node')
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--reference', action='store_true')
    mode.add_argument('--audit-workers', type=int, default=0,
                      help='Use the provisional mixed-deck simulator and require TS verification of every game')
    p.add_argument('--early-frame', type=Path, default=argparse.SUPPRESS, metavar='LIBRARY',
                   help='Stage primary Rust batches before Python decoding with a trusted frame_pack build')
    p.add_argument('--stream-audit', action='store_true',
                   help='Start verifying each complete deal during rollout. Requires --audit-workers')
    p.add_argument('--overlap-credit', action='store_true', default=argparse.SUPPRESS,
                   help='Prepare CPU credit while the streaming audit drains. Discard it on repair.')
    p.add_argument('--persistent-audit', action='store_true', default=argparse.SUPPRESS,
                   help='Reuse referee processes across separately verified updates. Requires --stream-audit')
    p.add_argument('--audit-chunk', type=int, default=argparse.SUPPRESS,
                   help='Replay every N choices. Requires persistent audit and joint recovery')
    p.add_argument('--staggered-audit', action='store_true', default=argparse.SUPPRESS,
                   help='Offer two staggered prefixes to available referees. Requires --audit-chunk 128')
    p.add_argument('--repair-mismatches', action='store_true',
                   help='Replace disputed native games from turn zero and verify again before PPO')
    p.add_argument('--joint-recovery', action='store_true',
                   help='Replay retired and disputed deals together after streaming audit, then check all replacements')
    p.add_argument('--uncertainty-gae', action='store_true', default=argparse.SUPPRESS,
                   help='Apply fractional actor credit decay using frozen policy probabilities')
    trial = p.add_mutually_exclusive_group()
    trial.add_argument('--play-prior', choices=('offer', 'common'), default=argparse.SUPPRESS,
                       help='Apply fixed Runner play offsets during sampling and both PPO passes only')
    trial.add_argument('--runner-effects', choices=('first', 'second'), default=argparse.SUPPRESS,
                       help='Time the Runner mechanics target by subsequent voluntary decisions')
    trial.add_argument('--history-critic', choices=('own', 'joint'), default=argparse.SUPPRESS,
                       help='Use a separate training-only value forecast in voluntary actor credit')
    p.add_argument('--self-clone', choices=('positive', 'uniform'), default=argparse.SUPPRESS,
                   help='Add positive-advantage self-imitation or its matched block-uniform control')
    delayed = p.add_mutually_exclusive_group()
    delayed.add_argument('--anchor-credit', action='store_true', default=argparse.SUPPRESS,
                         help='Account for both sides’ departure from their initial policy during training')
    delayed.add_argument('--reference-kl', action='store_true', default=argparse.SUPPRESS,
                         help='Add .03 times menu KL against a fixed policy refreshed every eight updates')
    delayed.add_argument('--bounded-hedge', action='store_true', default=argparse.SUPPRESS,
                         help='Use a bounded, centered logit gradient for the clipped actor objective')
    delayed.add_argument('--terminal-mix', action='store_true', default=argparse.SUPPRESS,
                         help='Blend ten percent game-result residual into voluntary actor credit after audit')
    delayed.add_argument('--two-step-credit', action='store_true', default=argparse.SUPPRESS,
                         help='Delay actor bootstrapping for one voluntary choice while keeping ordinary critic targets')
    delayed.add_argument('--runner-two-step-credit', dest='two_step_credit', action='store_const', const='runner',
                         default=argparse.SUPPRESS, help='Delay bootstrapping only in Runner actor advantages')
    p.add_argument('--robust-actor', action='store_true', default=argparse.SUPPRESS,
                   help='Clip voluntary actor advantages at +/-0.25, then restore L1 per seat')
    p.add_argument('--paired-actor', choices=('control', 'joint'), default=argparse.SUPPRESS,
                   help='Audit both seats in prompt order and optionally adjust post-audit actor credit')
    p.add_argument('--decision-critic', action='store_true', default=argparse.SUPPRESS,
                   help='Weight critic errors by .25 on menus with maximum behavior probability above .99, '
                        'then restore unit mean per seat')
    p.add_argument('--pump-gae', action='store_true',
                   help='Keep full actor credit across Runner pump-only menus outside encounters')
    p.add_argument('--live-ice', action='store_true',
                   help='Use compact v3 with public deck positions, encounter and breaker features')
    p.add_argument('--subroutines', action='store_true',
                   help='Use compact v4 with all v3 features and visible subroutine rows')
    p.add_argument('--corp-text', action='store_true', help='Use compact 7 with extra Corp captions')
    p.add_argument('--access-links', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact 8 with projected access sources and compact 6 history')
    p.add_argument('--current-links', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact 9 with current projected references and compact 8 history')
    variant = p.add_mutually_exclusive_group()
    variant.add_argument('--structured-runs', action='store_true', default=argparse.SUPPRESS,
                         help='Use compact 10 with current links and exact Runner server history. Requires --forced-passes')
    variant.add_argument('--linked-choices', action='store_true', default=argparse.SUPPRESS,
                         help='Use compact 11 with disambiguated choices after current links. Requires --forced-passes')
    p.add_argument('--freeze-board', action='store_true', default=argparse.SUPPRESS,
                   help='Hold the transferred card, board and link encoders fixed during both PPO passes')
    p.add_argument('--run-history', action='store_true',
                   help='Use compact v6 with observed Runner history, including the v5 features')
    p.add_argument('--captions', action='store_true',
                   help='Use compact v5 with visible subroutines and portable caption hashes')
    p.add_argument('--forced-passes', action='store_true',
                   help='Resolve forced Continue windows without an inference step')
    p.add_argument('--checkpoint', type=Path)
    p.add_argument('--transfer', action='store_true')
    p.add_argument('--resumable', action='store_true', default=argparse.SUPPRESS,
                   help='Publish each completed audited update with optimizer and RNG continuation state')
    p.add_argument('--resume', type=Path, default=argparse.SUPPRESS,
                   help='Continue an audited checkpoint in a fresh directory with the original total iterations')
    p.add_argument('--resume-sha256', default=argparse.SUPPRESS,
                   help='Required trusted SHA256 of --resume from the checkpoint archive')
    p.add_argument('--seed', type=int, default=17)
    p.add_argument('--iterations', type=int, default=1)
    p.add_argument('--parallel', type=int, help='Override the number of simultaneous deals in every round')
    p.add_argument('--epochs', type=int, default=0)
    p.add_argument('--device', choices=['cpu', 'cuda'], default='cpu')
    p.add_argument('--cuda-graphs', action='store_true')
    p.add_argument('--split-cohorts', action='store_true', help='split the same update over two Rust processes')
    p.add_argument('--dispatch-before-record', action='store_true', default=argparse.SUPPRESS,
                   help='Send sampled Rust moves before recording this frame for PPO')
    p.add_argument('--pipeline', action='store_true', help='submit the other cohort before collecting a pinned reply')
    p.add_argument('--pinned-readback', action='store_true',
                   help='Queue scores to pinned memory during CPU work in packed inference')
    p.add_argument('--defer-hashes', action='store_true',
                   help='Overlap digest and trajectory copies with packed inference before reading scores')
    p.add_argument('--packed-rollout', action='store_true',
                   help='Stage one int16 frame and keep both seat histories on device (compact v5+)')
    p.add_argument('--compact-graphs', action='store_true',
                   help='Use smaller optional CUDA graph buckets for short batches and narrow menus')
    p.add_argument('--bf16', action='store_true')
    p.add_argument('--batch', type=int, default=512)
    p.add_argument('--length', type=int, default=16)
    p.add_argument('--width', type=int, default=64)
    p.add_argument('--depth', type=int, default=2)
    add_layout_options(p)
    p.add_argument('--lr', type=float, default=1e-4)
    p.add_argument('--conversion-rounds', type=int, default=argparse.SUPPRESS,
                   help='Use 1e-5 for the first N audited Scratch rounds, then --lr 3e-6')
    p.add_argument('--ppo-no-prefill', action='store_true', default=argparse.SUPPRESS,
                   help='Skip deterministic allocation fill only inside the two PPO epochs')
    p.add_argument('--action-attention-lr', type=float,
                   help='Enable direct action attention and use this learning rate on its parameters')
    p.add_argument('--recent-seed', type=int, default=argparse.SUPPRESS,
                   help='Add causal attention over eight prior observations to a resumable compact Scratch run')
    p.add_argument('--resident', action='store_true', help='stage the frozen PPO rollout once per update')
    p.add_argument('--queued-ppo', action='store_true', default=argparse.SUPPRESS,
                   help='Preload PPO batches and check gradient norms in groups on audited resident updates')
    p.add_argument('--shared-encoder', action='store_true', default=argparse.SUPPRESS,
                   help='Share visible inputs within each 16-step seat history and capture CUDA batches')
    p.add_argument('--streaming-encoder', metavar='SHA256', default=argparse.SUPPRESS,
                   help='Use the pinned streaming library after final audit in ordinary shared PPO')
    p.add_argument('--seat-critic', type=float, nargs=2, metavar=('CORP', 'RUNNER'), default=argparse.SUPPRESS,
                   help='Scale only the value gradient into each seat’s shared features')
    p.add_argument('--carry-adam', action='store_true', default=argparse.SUPPRESS,
                   help='Keep the pinned Scratch parent’s AdamW history when starting a fresh audited fork')
    p.add_argument('--pair-gradients', action='store_true', default=argparse.SUPPRESS,
                   help='Average gradients of neighboring full shared-encoder batches before clipping')
    p.add_argument('--interaction-gain', type=float, default=argparse.SUPPRESS,
                   help='Append a neutral diagonal action-context term to a warm Scratch parent')
    p.add_argument('--seat-projection', action='store_true', default=argparse.SUPPRESS,
                   help='Give Runner a separate copy of the hidden move-scoring projection')
    p.add_argument('--align-temperature', action='store_true', default=argparse.SUPPRESS,
                   help='Use temperature .6 for both self-play sampling and the PPO distribution')
    # Missing means dense in old Boundary recipes. A true value is pinned
    # because embedding backward can accumulate gradients in another order.
    lookup = p.add_mutually_exclusive_group()
    lookup.add_argument('--catalogue-embedding', action='store_true', default=argparse.SUPPRESS,
                        help='Use F.embedding for the computed card catalogue during PPO updates only')
    lookup.add_argument('--catalogue-padding', action='store_true', default=argparse.SUPPRESS,
                        help='Spread padding across detached copies of catalogue row zero during PPO')
    p.add_argument('--pack-readout', action='store_true',
                   help='run the final policy feed-forward layers on legal moves only (requires --resident)')
    p.add_argument('--critic-loss', choices=('soft',), default=argparse.SUPPRESS,
                   help='Fit the ordinary signed value targets with calibrated soft-label log loss')
    p.add_argument('--runner-critic', nargs=2, type=float, metavar=('LAMBDA', 'WEIGHT'), default=argparse.SUPPRESS,
                   help='Set Runner critic horizon and loss weight, preserving actor and Corp credit')
    p.add_argument('--block-sample', choices=('priority', 'uniform'), default=argparse.SUPPRESS,
                   help='Select one intact recurrent block per pair in each audited minibatch')
    p.add_argument('--entropy', type=float, default=.005)
    p.add_argument('--kl-penalty', type=float, default=0.)
    p.add_argument('--mechanics-weight', type=float, default=DEFAULT_MECHANICS_WEIGHT,
                   help='Weight for predicting next-observation changes during PPO (default 0.2, zero disables)')
    p.set_defaults(profile=True, bucket=True, belief_mode='none')
    opt = p.parse_args(argv)
    if getattr(opt, 'structured_runs', False) or getattr(opt, 'linked_choices', False):
        opt.current_links = True
    try:
        _check_structured(opt)
        _check_critic_loss(opt)
        _check_runner_critic(opt)
        _check_block_sample(opt)
        _check_robust_actor(opt)
        _check_recent(opt)
        _schedule(opt)
    except ValueError as error:
        p.error(str(error))
    if getattr(opt, 'current_links', False):
        opt.access_links = True
    if getattr(opt, 'access_links', False) and opt.corp_text:
        p.error('Use projected links or --corp-text separately')
    if hasattr(opt, 'resume') != hasattr(opt, 'resume_sha256'):
        p.error('Use --resume with --resume-sha256')
    if hasattr(opt, 'resume') and (opt.checkpoint or opt.transfer):
        p.error('Resume restores weights. Omit --checkpoint and --transfer')
    if (hasattr(opt, 'resume') or hasattr(opt, 'resumable')) and (not opt.audit_workers or not opt.epochs):
        p.error('Resumable training requires --audit-workers and positive --epochs')
    if getattr(opt, 'uncertainty_gae', False) and (opt.pump_gae or not opt.audit_workers or opt.epochs <= 0):
        p.error('--uncertainty-gae requires audited positive epochs and excludes --pump-gae')
    if getattr(opt, 'catalogue_embedding', False) and opt.epochs <= 0:
        p.error('--catalogue-embedding requires positive --epochs')
    if getattr(opt, 'catalogue_padding', False) and opt.epochs <= 0:
        p.error('--catalogue-padding requires positive --epochs')
    if getattr(opt, 'queued_ppo', False) and (
            not opt.resident or opt.pack_readout or opt.epochs <= 0 or opt.audit_workers <= 0):
        p.error('--queued-ppo requires --resident, audited positive epochs and unpacked readout')
    if opt.pack_readout and not opt.resident:
        p.error('--pack-readout requires --resident')
    if not math.isfinite(opt.lr) or opt.lr <= 0:
        p.error('--lr must be finite and positive')
    if opt.action_attention_lr is not None and (not math.isfinite(opt.action_attention_lr) or opt.action_attention_lr <= 0):
        p.error('--action-attention-lr must be finite and positive')
    if not all(math.isfinite(x) and x >= 0 for x in (opt.entropy, opt.kl_penalty)):
        p.error('--entropy and --kl-penalty must be finite and nonnegative')
    if not math.isfinite(opt.mechanics_weight) or opt.mechanics_weight < 0:
        p.error('--mechanics-weight must be finite and nonnegative')
    if (min(opt.batch, opt.length, opt.iterations) < 1 or opt.audit_workers < 0 or opt.epochs < 0 or
            (opt.stream_audit and not opt.audit_workers) or (opt.repair_mismatches and not opt.stream_audit) or
            (getattr(opt, 'persistent_audit', False) and not opt.stream_audit) or
            (getattr(opt, 'overlap_credit', False) and not opt.stream_audit) or
            (opt.joint_recovery and not opt.repair_mismatches) or
            (opt.compact_graphs and not opt.cuda_graphs) or
            (opt.cuda_graphs and opt.device != 'cuda') or (opt.transfer and not opt.checkpoint)):
        p.error('Check batch, sequence, optimizer, checkpoint and device settings')
    return opt


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    run(arguments())
