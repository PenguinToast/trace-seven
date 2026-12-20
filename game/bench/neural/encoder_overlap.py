"""E636. Can independent shared-encoder updates overlap on a single 4090?

Run once with encoder_overlap.py E633_DIR NEW_DIR --run after E633.
The two processes use the same games as the serial reference. Count no
additional learning progress. Omit --run to recheck the measurements.
Add --early-release to start the next independent collector once the
primary Rust rollout ends or --tail-release at 32 games remaining.
Audits and repairs still gate every update.
"""
import argparse
from contextlib import nullcontext
import json
from pathlib import Path
from statistics import mean
import subprocess
import sys
import time
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_worker import _Gate, _timing, ACTOR
from stream_fixture import require


class _EarlyRelease:
    """Give up the collector slot once. The learner slot still requires verified data."""

    def __init__(self, gate, play, tail=False):
        self.gate, self.play = gate, play
        self.tail = tail
        self.windows = []

    def frame(self, remaining):
        # Only called after validating a primary, unsplit Rust frame. No
        # observation or action needs to cross the process boundary.
        if self.tail and 0 < remaining <= 32:
            if self.gate.step == 1:
                self.windows.append(dict(index=self.gate.index, released_at=remaining,
                                         tail_frames=0, tail_rows=0))
                self.gate.event('collected')
            window = self.windows[-1]
            require(self.gate.step == 2 and window['index'] == self.gate.index
                    and 'primary_end' not in window, 'Unexpected tail frame')
            window['tail_frames'] += 1
            window['tail_rows'] += remaining

    def __call__(self, *a, simulator, **kw):
        if simulator.shadow:
            require(self.gate.step == 1 and simulator.retry is None, 'Repeated primary rollout')
            result = self.play(*a, simulator=simulator, **kw)
            completed = time.monotonic()
            if self.gate.step == 1:
                self.windows.append(dict(index=self.gate.index, primary_end=completed))
                self.gate.event('collected')
            else:
                self.windows[-1]['primary_end'] = completed
            return result
        # A dispute can require another play call after the handoff. It
        # belongs to this same update and runs under the actor memory cap.
        require(self.gate.step == 2 and simulator.reference and simulator.retry is not None,
                'Unexpected recovery rollout')
        return self.play(*a, simulator=simulator, **kw)

    def verified(self):
        # Called on entry to Resident, after repair, independent acceptance
        # and final credit. Exclude any wait for the preceding learner.
        require(self.gate.step == 2 and self.windows and 'primary_end' in self.windows[-1]
                and self.windows[-1]['index'] == self.gate.index
                and 'verified' not in self.windows[-1], 'Missing primary or repeated verification')
        self.windows[-1]['verified'] = time.monotonic()


def release_timing(timeline, windows, tail=False):
    """Measure actual use of the released collector, excluding waits and the final drain."""
    events = {e['index']: {} for run in timeline['runs'] for e in run['events']}
    for slot, run in enumerate(timeline['runs']):
        for e in run['events']:
            events[e['index']][e['event']] = e['clock']
        require([w['index'] for w in windows[slot]] == [i for i in sorted(events) if i % 2 == slot],
                'Incorrect handoff sequence')
    rows = []
    for w in sorted(windows[0]+windows[1], key=lambda row: row['index']):
        e = events[w['index']]
        early = 'released_at' in w
        if early:
            require(tail and 0 < w['released_at'] <= 32 and 0 < w['tail_frames'] <= w['tail_rows']
                    <= w['released_at']*w['tail_frames'], 'Invalid tail handoff')
        first, second = e['collected'], w['primary_end']
        if not early:
            first, second = second, first
        require(e['rollout'] <= first <= second <= w['verified'] <= e['learning'],
                'Incorrect primary or verification timing')
        rows.append(dict(**w, rollout=e['rollout'], release=e['collected'],
                         remaining_s=w['verified']-e['collected'], overlap_s=0., tail_overlap_s=0.))
    for row, following in zip(rows, rows[1:]):
        # The peer could still be saving its own previous checkpoint.
        require(row['release'] <= following['rollout'], 'Next rollout preceded its release')
        row['overlap_s'] = max(0., min(row['verified'], following['primary_end'])-following['rollout'])
        row['tail_overlap_s'] = max(0., min(row['primary_end'], following['primary_end'])-following['rollout'])
    return dict(windows=rows, remaining_s=sum(row['remaining_s'] for row in rows),
                tail_overlap_s=sum(row['tail_overlap_s'] for row in rows),
                overlap_s=sum(row['overlap_s'] for row in rows))


def child(base, root, slot):
    import torch
    import native
    from encoder_matched import command

    info = json.loads((root/'clock.json').read_bytes())
    mode = info.get('fresh', 'graph')
    name = 'ab'[slot]+'-'+mode
    target = root/name
    if 'pool' in info:
        import pool_training
        args = native.arguments(pool_training.command(base, slot, target, info['pool']))
    elif 'reciprocal' in info:
        import reciprocal
        args = native.arguments(reciprocal.command(base, slot, target, info['reciprocal']))
    elif 'continuation' in info:
        import continued_training
        args = native.arguments(continued_training.command(base, slot, target, info['continuation']))
    elif info.get('exchange'):
        from actor_exchange import SEEDS
        argv = command(base, name, target, seeds=SEEDS, iterations=info['rounds'],
                       zero_entropy=info.get('zero_entropy', False))
        if info.get('pair_gradients'):
            argv.append('--pair-gradients')
        if info.get('carry_adam'):
            argv.append('--carry-adam')
        args = native.arguments(argv)
    elif 'fresh' in info:
        from encoder_stretch import fresh_command
        args = native.arguments(fresh_command(base, name, target))
    else:
        args = native.arguments(command(base, name, target))
    cuda = torch.cuda
    require(cuda.device_count() == 1 and '4090' in cuda.get_device_name(), 'Expose just one RTX 4090')
    if info.get('continuation', {}).get('offset_pair'):
        from offset_pair import configure_child
        configure_child(base, info, args, cuda)
    elif info.get('scatter_resume'):
        from scatter_resume import configure_child
        configure_child(base, slot, info, args, cuda)
    elif info.get('reference_resume'):
        import duplex_worker
        from reference_trial import CAPS, CONFIG, RECOVERY, START, crossover
        require(base == RECOVERY and info['continuation'] == CONFIG and info['starts'] == [START]*2
                and info['reference_resume'] == crossover(args) and info['caps'] == CAPS
                and (duplex_worker.ACTOR, duplex_worker.LEARNER) == (.26, .66)
                and CAPS[0] < CAPS[1] and sum(CAPS) <= .92, 'Wrong E848 restart budget')
        duplex_worker.ACTOR, duplex_worker.LEARNER = CAPS
        cuda.set_per_process_memory_fraction(duplex_worker.ACTOR)
    elif any(info.get('continuation', {}).get(k) for k in ('anchor_credit', 'reference_kl')):
        # Score the parent on the rollout graph after audit and release
        # that memory to the learner. Only this child changes.
        import duplex_worker
        require((duplex_worker.ACTOR, duplex_worker.LEARNER) == (.26, .66)
                and (getattr(args, 'anchor_credit', False) or getattr(args, 'reference_kl', False))
                and info['caps'] == [.27, .65]
                and bool(getattr(args, 'resume', None)) == bool(info.get('anchor_resume')), 'Wrong reference budget')
        duplex_worker.ACTOR, duplex_worker.LEARNER = info['caps']
        cuda.set_per_process_memory_fraction(duplex_worker.ACTOR)
    else:
        cuda.set_per_process_memory_fraction(ACTOR)
    gate_type = _Gate
    if info.get('cross_pilot'):
        from cross_gate import CrossGate
        require('reciprocal' in info and info['rounds'] == 2 and info['starts'] == [1, 1],
                'Expected only the first reciprocal pair')
        gate_type = CrossGate
    gate = gate_type(root, slot, info['starts'], False, info['start']+info.get('timeout', 900), cuda)
    if 'continuation' in info or 'reciprocal' in info or 'pool' in info:
        from capture_streams import streams
        with streams() as ids:
            train_child(root, slot, info, args, target, gate)
        with (root/f'{slot}.streams.json').open('x') as out:
            json.dump({role: [len(calls), len(set(calls))] for role, calls in ids.items()}, out)
    else:
        train_child(root, slot, info, args, target, gate)


def train_child(root, slot, info, args, target, gate, *, stride=2):
    """Run one isolated policy chain under the supplied rollout and learner gates."""
    import native
    import native_audit
    import resident
    mode = info.get('fresh', 'graph')
    stage_owner, stage_name = resident, 'Resident'
    if info.get('continuation', {}).get('offset_pair'):
        import streaming_resident
        require(not info.get('audit_staging') and args.streaming_encoder, 'Expected streaming staging')
        stage_owner, stage_name = streaming_resident, 'stage'
    audit, stage, publish = native_audit.StreamAudit, getattr(stage_owner, stage_name), native.save
    staging = None
    if info.get('audit_staging'):
        from audit_staging import Stager
        require(mode == 'graph' and info.get('delivery') and 'reciprocal' not in info,
                'Early CPU preparation requires ordinary guarded training')
        enabled = None
        if info['audit_staging'] is not True:
            import staging_crossover as timing
            require(info['audit_staging'] == timing.PROTOCOL and info['rounds'] == timing.ROUNDS
                    and info['continuation'].get('after') is True, 'Unknown staging plan')
            enabled = timing.enabled
        stage = staging = Stager(stage, enabled=enabled)
    tail = info.get('tail_release', False)
    release = _EarlyRelease(gate, native.play, tail) if info.get('early_release') else None
    actor = None
    if info.get('delivery'):
        from delivery_training import Actor
        require(mode == 'graph' and tail, 'Expected E657 shared handoff')
        if 'pool' in info:
            from pool_training import Dispatch
            actor = Dispatch(args, release.play, slot)
        elif 'reciprocal' in info:
            from reciprocal import League
            actor = League(args, release.play, slot, info['reciprocal'], gate)
        elif info.get('continuation', {}).get('offset_pair'):
            from offset_pair import Dispatch
            actor = Dispatch(args, release.play)
        elif 'continuation' in info:
            from continued_training import Dispatch
            actor = Dispatch(args, release.play, slot, info['continuation'])
        elif info.get('exchange'):
            from actor_exchange import Exchange
            actor = Exchange(args, release.play, slot)
        else:
            actor = Actor(args, release.play)
        release.play = actor
    receive = native.Driver.receive

    def observe(driver, worker):
        result = receive(driver, worker)
        if driver.shadow:
            release.frame(driver.remaining[0])
        return result

    def rollout(*a, **kw):
        gate.event('rollout')
        return audit(*a, **kw)

    def learning(*a, **kw):
        if release is None:
            gate.event('collected')
        else:
            release.verified()
        gate.event('learning')
        return stage(*a, **kw)

    def save(path, *a, **kw):
        require(path == target/f'{gate.index//stride:04d}.pt' and kw.get('resume')
                and kw.get('shared_encoder', False) is (mode == 'graph'), 'Unexpected training boundary')
        if actor is not None:
            actor.finish(kw['resume'])
        publish(path, *a, **kw)
        if 'reciprocal' in info:
            actor.published(path)
        gate.event('saved')

    play = patch.object(native, 'play', release) if release else nullcontext()
    frames = patch.object(native.Driver, 'receive', observe) if tail else nullcontext()
    with patch.object(native_audit, 'StreamAudit', rollout), patch.object(stage_owner, stage_name, learning), \
            patch.object(native, 'save', save), play, frames:
        if 'pool' in info:
            from pool_training import trial
            native.run(args, pool=trial(slot, info['pool']))
        elif 'reciprocal' in info:
            native.run(args, league=actor, stop_after=2 if info.get('cross_pilot') else None)
        elif staging is not None:
            native.run(args, staging=staging)
        elif info.get('continuation', {}).get('runner_trial'):
            native.run(args, profile_release=True)
        else:
            native.run(args)
    stop = 2 if info.get('cross_pilot') else args.iterations
    require(gate.step == 0 and gate.index == stride*stop+slot, 'Missing save')
    if actor is not None:
        with (target/'delivery.json').open('x') as out:
            json.dump(actor.proofs, out, allow_nan=False)
    if release:
        with (root/f'{slot}.handoff.json').open('x') as out:
            json.dump(release.windows, out, allow_nan=False)


def launch(base, root, *, early_release=False, tail_release=False, fresh=None, delivery=False,
           exchange=False, pair_gradients=False, zero_entropy=False, carry_adam=False, continuation=None, league=None,
           audit_staging=False, cross_pilot=False, pool=None):
    if pool is not None:
        require(fresh == 'graph' and delivery and not exchange and continuation is None
                and not audit_staging and league is None, 'Isolate pooled learner')
    require(not cross_pilot or league is not None, 'Crossed timing requires the league')
    require(not carry_adam or (exchange and not pair_gradients and not zero_entropy), 'Change one factor at a time')
    require(not zero_entropy or (exchange and not pair_gradients), 'Change one factor at a time')
    require(not pair_gradients or exchange, 'Paired gradients require the exchange schedule')
    require(not exchange or delivery, 'Exchange requires guarded actor')
    require(not delivery or (fresh == 'graph' and tail_release), 'Ordered delivery requires E657 shared')
    require(continuation is None or (fresh == 'graph' and not exchange and delivery), 'Unexpected continuation')
    if audit_staging:
        require(continuation is not None and not continuation['two_step'] and not continuation['dispatch']
                and league is None, 'Stage early only for ordinary continuations')
    if league is not None:
        require(fresh == 'graph' and delivery and not exchange and continuation is None, 'Unexpected league')
    if fresh is None:
        from encoder_matched import report
        report(base)
    else:
        from encoder_stretch import ROUNDS, check_workloads
        require(fresh in ('graph', 'dense', 'rotate') and tail_release, 'Unknown fresh protocol')
        if pool is not None:
            import pool_training
            ROUNDS = pool_training.check(base, pool)
        elif league is not None:
            import reciprocal
            ROUNDS = reciprocal.check(base, league)
        elif continuation is not None:
            import continued_training
            ROUNDS = continued_training.check(base, continuation).rounds
        elif exchange:
            from actor_exchange import PINS
            check_workloads(base, pins=PINS)
        elif fresh == 'rotate':
            from matchup_rotation import PINS
            check_workloads(base, pins=PINS)
        else:
            check_workloads(base)
    root.mkdir()
    workers, runs = [], []
    with (root/'gpu.csv').open('xb') as samples:
        monitor = subprocess.Popen(['nvidia-smi', '-i', '0', '--format=csv,noheader,nounits', '-lms', '500',
                                    '--query-gpu=timestamp,utilization.gpu,memory.used,power.draw'], stdout=samples)
        try:
            info = dict(start=time.monotonic(), unix_start=time.time(), serial=False, starts=[0, 0], rounds=3)
            if fresh:
                info.update(fresh=fresh, rounds=ROUNDS)
            if audit_staging:
                info['audit_staging'] = audit_staging
            if league is not None:
                info.update(reciprocal=league, starts=[1, 1], timeout=100*ROUNDS)
                if cross_pilot:
                    info.update(cross_pilot=True, rounds=2, timeout=480)
            if pool is not None:
                info.update(pool=pool, starts=[1, 1], timeout=75*ROUNDS)
            if continuation is not None:
                info.update(continuation=continuation, timeout=75*ROUNDS)
                if continuation.get('anchor_credit') or continuation.get('reference_kl'):
                    from anchor_trial import RECOVERY, START
                    info['caps'] = [.27, .65]
                    if continuation.get('anchor_credit') and base == RECOVERY:
                        info.update(starts=[START, START], anchor_resume=True)
                    info['timeout'] = 120*ROUNDS
                if continuation.get('reference_kl'):
                    from reference_trial import RECOVERY, START, CAPS
                    if base == RECOVERY:
                        from scatter_crossover import ORDER, BLOCK
                        info.update(starts=[START]*2, caps=CAPS,
                                    reference_resume=dict(start=START, order=ORDER[START//BLOCK:], block=BLOCK))
                if continuation.get('offset_pair'):
                    from offset_pair import CAPS
                    info['caps'] = CAPS
                if continuation.get('scatter_crossover'):
                    import scatter_resume
                    if base == scatter_resume.ROOT:
                        scatter_resume.configure_launch(info)
            if delivery:
                info['delivery'] = True
            if exchange:
                info['exchange'] = True
            if pair_gradients:
                info['pair_gradients'] = True
            if zero_entropy:
                info['zero_entropy'] = True
            if carry_adam:
                info['carry_adam'] = True
            if early_release or tail_release:
                info['early_release'] = True
            if tail_release:
                info['tail_release'] = True
            (root/'clock.json').write_text(json.dumps(info))
            for slot, arm in enumerate('ab'):
                with (root/(arm+'-'+(fresh or 'graph')+'.log')).open('xb') as out:
                    runs.append(dict(spawn=time.monotonic()))
                    workers.append(subprocess.Popen([sys.executable, '-IB', __file__, base, root,
                                                     '--slot', str(slot)], stdout=out))
            while any('finished' not in r for r in runs):
                for p, r in zip(workers, runs, strict=True):
                    code = p.poll()
                    require(code in (0, None), 'Paired child failed')
                    if code == 0:
                        r.setdefault('finished', time.monotonic())
                require(time.monotonic()-info['start'] < info.get('timeout', 900), 'Local benchmark expired')
                time.sleep(.02)
            end, unix_end = time.monotonic(), time.time()
        finally:
            for p in [*workers, monitor]:
                if p.poll() is None:
                    p.terminate()
                p.wait()
    (root/'finish.json').write_text(json.dumps(dict(runs=runs, end=end, unix_end=unix_end)))


def same(left, right):
    """Ignore archive container details. Compare every optimizer and RNG tensor."""
    import torch
    require(type(left) is type(right), 'Changed store type')
    if torch.is_tensor(left):
        require(left.dtype == right.dtype and torch.equal(left, right), 'Checkpoint tensor changed')
    elif isinstance(left, dict):
        require(left.keys() == right.keys(), 'Checkpoint keys changed')
        for key in left:
            same(left[key], right[key])
    elif isinstance(left, (list, tuple)):
        for a, b in zip(left, right, strict=True):
            same(a, b)
    else:
        require(left == right, 'Checkpoint value changed')


def verify(base, root, *, early_release=False, tail_release=False):
    import torch
    from encoder_matched import report
    from native_trial import check_prefix, records
    baseline = report(base)
    info = json.loads((root/'clock.json').read_bytes())
    finish = json.loads((root/'finish.json').read_bytes())
    require(info['starts'] == [0, 0] and info['rounds'] == 3 and info['serial'] is False
            and len(finish['runs']) == 2, 'Unexpected timeline')
    for slot, arm in enumerate('ab'):
        name = arm+'-graph'
        left, right = base/name, root/name
        check_prefix(left, right, 3, identical_updates=False)
        require([r['ppo'] for r in records(left) if 'ppo' in r] ==
                [r['ppo'] for r in records(right) if 'ppo' in r], 'Changed learning metrics')
        for i in range(3):
            same(*(torch.load(p/f'{i:04d}.pt', map_location='cpu', weights_only=True) for p in (left, right)))
        events = (root/f'{slot}.jsonl').read_bytes().splitlines()
        finish['runs'][slot]['events'] = [json.loads(r) for r in events]
    timeline = _timing(info, **finish)
    paths = [root/f'{i}.handoff.json' for i in range(2)]
    enabled = info.get('early_release', False)
    tail = info.get('tail_release', False)
    require(type(tail) is bool and (not tail or enabled) and not (early_release and tail)
            and (not tail_release or tail), 'Wrong tail release protocol')
    require(type(enabled) is bool and (enabled or not early_release)
            and all(p.is_file() == enabled for p in paths), 'Incorrect release protocol')
    if enabled:
        timeline['handoff'] = release_timing(timeline, [json.loads(p.read_bytes()) for p in paths], tail)
    first = min(r['events'][0]['clock'] for r in timeline['runs'])
    last = max(r['events'][-1]['clock'] for r in timeline['runs'])
    require(timeline['overlap_s'] > 0 and timeline['seconds'] >= last-first > 0, 'Missing overlap')
    ref = [baseline[k]['graph'] for k in 'ab']
    samples = [float(line.split(',')[1]) for line in (root/'gpu.csv').read_text().splitlines() if line]
    return dict(games=sum(r['games'] for r in ref), choices=sum(r['decisions'] for r in ref),
                serial_wall_s=sum(r['wall_s'] for r in ref), serial_train_s=sum(r['iterations_s'] for r in ref),
                paired_train_s=last-first, timeline=timeline, gpu_activity=mean(samples), samples=len(samples))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('root', type=Path)
    release = p.add_mutually_exclusive_group()
    release.add_argument('--early-release', action='store_true')
    release.add_argument('--tail-release', action='store_true')
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--run', action='store_true')
    mode.add_argument('--slot', type=int, choices=(0, 1), help=argparse.SUPPRESS)
    args = p.parse_args()
    if args.slot is not None:
        child(args.base, args.root, args.slot)
    else:
        if args.run:
            launch(args.base, args.root, early_release=args.early_release, tail_release=args.tail_release)
        print(json.dumps(verify(args.base, args.root, early_release=args.early_release,
                                tail_release=args.tail_release), allow_nan=False))
