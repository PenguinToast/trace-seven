"""E823. One audited PPO update with compact primary input and E807 staging.

Use offset_check.py --run once from game/ with the E822 setup. Without
--run, verify an already finished local save on CPU. Only the child installs
the new driver, for uncompressed all-neural primary shadows exclusively.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import delivery_training
from dual_report import require
from frame_offsets import Hook, Index
from frame_scatter import Captured, bucket
from actor_speed import links
import native
from offset_scatter import Compact
import scatter_session
import streaming_check as baseline


ROOT = Path('.neural/offset-e823')
LIVE = ROOT/'live'
LIBRARY = Path('.neural/frame_offsets.dll')


class Primary(scatter_session.Primary):
    staged = None
    layout_type = Compact

    @torch.inference_mode()
    def step(self, batch, *, bf16):
        require(self.staged is not None and len(batch) == len(self.staged[0]) and bf16
                and all(a is b for a, b in zip(batch, self.staged[0], strict=True))
                and torch.are_deterministic_algorithms_enabled() and not self.model.training
                and not torch.is_deterministic_algorithms_warn_only_enabled(), 'Unexpected actor frame')
        _, host, stats, guard = self.staged
        self.staged = None
        n, b, a, peak, _ = stats
        key = bucket(n, b, a, compact=True)
        if key is None or peak >= links.WIDE:
            return super().step(batch, bf16=bf16)
        start = perf_counter()
        self.ordered, self.shape = True, (n, b, a)
        if key not in self.tails:
            self.tails[key] = Captured(self.model, self.layout_type(key, self._history))
        entry = self.tails[key]
        entry.layout.upload(host, n, b, a)
        self.upload_bytes += host.nbytes
        self.stats.update(ordered=n, tail_calls=1, tail_rows=n, guard_s=guard)
        ready = perf_counter()
        self.pack_s += ready-start
        result = entry.launch(self, n, a)
        self.fast.replays += 1
        self.ledger.record(self.local, batch, 0, guard)
        return *result, ready


def primary_driver(actor):
    class Driver(native.Driver):
        stage = None

        def _requests(self, header, buf, offset, n):
            if not self.shadow or not n:
                return super()._requests(header, buf, offset, n)
            require(self.forced_passes and self.defer_hashes and self.registrations is None
                    and self.on_frame is None and not self.keep_frame and actor.staged is None
                    and len(self.jobs) == actor.games and self.width == actor.limit,
                    'Indexed actor requires one complete shadow')
            if self.stage is None:
                require(all(j['corp'] == j['runner'] == 'net' for j in self.jobs), 'Mixed pilots')
                self.stage = Hook(Index(LIBRARY, actor.games, self.width), self, pinned=True)
            before = perf_counter()
            self.stage.stage(header, buf)
            elapsed = perf_counter()-before
            batch = [dict(i=deal, side=native.SEATS[native.COMPACT.unpack_from(row)[4]], pilot='net', row=row)
                     for deal, row in self._unhashed]
            # This private view is copied by the arena before the next send.
            actor.staged = batch, self.stage.packet, self.stage.stats, elapsed
            return batch

    return Driver


class IndexedPlay(delivery_training.Actor):
    def __call__(self, settings, jobs, networks, *, graphs, simulator, **kwargs):
        if self.session is None:
            self.session = scatter_session.attach(graphs, self.args, self.teacher_free)
            actor = self.session.primary = Primary(self.session.net, len(jobs), 384)
            actor.stock, actor.fast = self.session.stock, self.session.fast
        primary = self.session.primary
        require(not kwargs.get('frame_storage') and primary.staged is None, 'Incompatible recording mode')
        with patch.object(native, 'Driver', primary_driver(primary)):
            result = super().__call__(settings, jobs, networks, graphs=graphs, simulator=simulator, **kwargs)
        require(primary.staged is None, 'Unconsumed upload')
        return result


def worker():
    from capture_streams import streams
    plan = baseline.source.plan()
    argv = baseline.encoder_matched.command(baseline.source.ROOT, baseline.OLD.name, baseline.OLD,
                                            seeds=plan.seeds, iterations=plan.rounds)
    require(json.loads((ROOT/'open.json').read_bytes()) == baseline.opening(), 'Changed input')
    argv[:2] = [str(ROOT/'open.json'), str(LIVE)]
    for k, v in (('--checkpoint', plan.parents['a']), ('--exe', plan.exe), ('--iterations', 1)):
        argv[argv.index(k)+1] = str(v)
    argv.extend(['--carry-adam', '--streaming-encoder', baseline.digest(baseline.streaming_resident.LIBRARY.read_bytes())])
    args = native.arguments(argv)
    play = IndexedPlay(args, native.play)
    save = native.save

    def publish(path, *a, **kwargs):
        play.finish(kwargs['resume'])
        save(path, *a, **kwargs)

    with streams(), patch.object(native, 'play', play), patch.object(native, 'save', publish):
        native.run(args)
    with (LIVE/'delivery.json').open('x') as out:
        json.dump(dict(proofs=play.proofs, decoder=sha256(LIBRARY.read_bytes()).hexdigest()), out, allow_nan=False)


def report():
    with patch.object(baseline, 'ROOT', ROOT), patch.object(baseline, 'LIVE', LIVE):
        result = baseline.report()
    def record(path):
        rows = list(map(json.loads, path.with_suffix('.log').read_bytes().splitlines()))
        return next(r for r in rows if 'rollout_sha256' in r)
    control, indexed = map(record, (baseline.LIVE, LIVE))
    proof = json.loads((LIVE/'delivery.json').read_bytes())
    delivery, = proof['proofs']
    require(all(control[k] == indexed[k] for k in ('rollout_sha256', 'behavior_sha256', 'decisions'))
            and proof['decoder'] == sha256(LIBRARY.read_bytes()).hexdigest()
            and delivery['scatter']['calls'] == delivery['frames'][0] == 1034
            and sum(delivery['frames']) == 1049 and result['decisions'] == 166114, 'Changed admitted rollout')
    return dict(**result, delivery=delivery)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--run', action='store_true')
    mode.add_argument('--child', action='store_true')
    options = parser.parse_args()
    if options.child:
        worker()
        sys.exit()
    if options.run:
        with baseline.device_lock():
            ROOT.mkdir()
            (ROOT/'open.json').write_text(json.dumps(baseline.opening()))
            with LIVE.with_suffix('.log').open('xb') as out, LIVE.with_suffix('.err').open('xb') as err:
                subprocess.run([sys.executable, '-IB', __file__, '--child'], stdout=out, stderr=err, check=True)
    print(json.dumps(report(), allow_nan=False))
