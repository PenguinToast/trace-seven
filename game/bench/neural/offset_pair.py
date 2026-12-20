"""E825. Cross E769 padded and E823 compact input during two-pass training.

From game/ run offset_pair.py --stage once. Run --train with the local
CUDA environment and E807/E819 libraries. Omit flags for CPU readback.
"""
import argparse
from contextlib import nullcontext
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
import delivery_training
import e769_inputs
import native
import offset_check
from offset_scatter import Either
import scatter_crossover as cross
import scatter_session
from stream_fixture import require
import streaming_resident


BASE = Path('.neural/offset-pair-e825')
CONFIG = dict(dispatch=False, two_step=False, offset_pair=True)
PINS = dict(a='6087adfebc7a4e5ae9bce1c6d4445788e379d33a7ecbe4fc62632ab7540e0dde',
            b='5dcef46fd3e35bebb7870b1746261f966bf98a512f21a20f26258693798297e5')
STREAM = 'a8efb3d47952ea4c9c9920dd8ea3ee4f799ee5f7907ad838d59bbf9f74eef880'
DECODER = '40e2c3c5345b3fc9335a6cdecd901dbd1bd18098f424e1c5d5d6bd184ca3f210'
CAPS = dict(actor=.37, learner=.55)


def stage():
    data = {}
    for arm in 'ab':
        raw = subprocess.check_output(['bun', 'bench/neural/offline/runner_rotation.ts', '--offsets', '--arm', arm])
        require(sha256(raw).hexdigest() == PINS[arm], 'Changed rotation')
        data[arm] = raw
    BASE.mkdir()
    for arm, raw in data.items():
        with (BASE/(arm+'.json')).open('xb') as out:
            out.write(raw)


def plan(config):
    require(config == CONFIG and all(type(v) is bool for v in config.values())
            and cross.ORDER == 'ABBABAAB' and cross.BLOCK == 3, 'Unexpected crossover')
    source = e769_inputs.plan()
    return training.Schedule(cross.ROUNDS, dict(a=1291, b=1297), PINS, source.parents,
                             source.fingerprints, source.ages, source.exe, source.exe_sha256)


def libraries():
    require(sha256(streaming_resident.LIBRARY.read_bytes()).hexdigest() == STREAM
            and sha256(offset_check.LIBRARY.read_bytes()).hexdigest() == DECODER, 'Changed GPU inputs')


def configure_child(base, info, args, cuda):
    import duplex_worker
    libraries()
    require(base == BASE and info['caps'] == CAPS and info['continuation'] == CONFIG and info['starts'] == [0, 0]
            and args.resumable and args.carry_adam and args.streaming_encoder == STREAM and args.defer_hashes
            and not hasattr(args, 'resume') and not info.get('audit_staging')
            and (duplex_worker.ACTOR, duplex_worker.LEARNER) == (.26, .66)
            and sum(CAPS.values()) <= .92, 'Expected fresh paired launch')
    duplex_worker.ACTOR, duplex_worker.LEARNER = CAPS['actor'], CAPS['learner']
    cuda.set_per_process_memory_fraction(duplex_worker.ACTOR)


class Primary(offset_check.Primary):
    """One actor and one set of graph pools. Never advance GRU state on a mode change."""
    layout_type = Either
    indexed = None

    def step(self, batch, *, bf16):
        require(self.indexed is (self.staged is not None), 'Wrong primary packet')
        if self.indexed:
            return super().step(batch, bf16=bf16)
        return scatter_session.Primary.step(self, batch, bf16=bf16)


class Dispatch(delivery_training.Actor):
    def __call__(self, settings, jobs, networks, *, graphs, simulator, **kwargs):
        if self.session is None:
            self.session = scatter_session.attach(graphs, self.args, self.teacher_free)
            actor = self.session.primary = Primary(self.session.net, len(jobs), 384)
            actor.stock, actor.fast = self.session.stock, self.session.fast
        actor = self.session.primary
        require(not kwargs.get('frame_storage') and actor.staged is None, 'Outstanding packet')
        indexed = cross.enabled(len(self.proofs))
        if simulator.shadow:
            actor.indexed = indexed
        require(actor.indexed == indexed, 'Treatment changed in recovery')
        context = (patch.object(native, 'Driver', offset_check.primary_driver(actor))
                   if simulator.shadow and indexed else nullcontext())
        with context:
            result = super().__call__(settings, jobs, networks, graphs=graphs, simulator=simulator, **kwargs)
        require(actor.staged is None, 'Lost packet')
        return result

    def finish(self, resume):
        i = len(self.proofs)
        super().finish(resume)
        actor = self.session.primary
        require(actor.indexed == cross.enabled(i), 'Unexpected actor selection')
        proof = self.proofs[-1]
        proof['scatter'].update(index=i, limit=actor.limit)
        proof['input'] = dict(indexed=actor.indexed, stream=STREAM, decoder=DECODER)


def lane(log, proofs):
    # Both modes capture all eligible frames, including the reference.
    for i, proof in enumerate(proofs):
        require(proof['input'] == dict(indexed=cross.enabled(i), stream=STREAM, decoder=DECODER)
                and proof['input']['indexed'] is cross.enabled(i),
                'Wrong input receipt')
    return cross.lane(log, proofs, order='B'*len(cross.ORDER))


def report():
    total, detail = training.report(BASE, CONFIG)
    graph = BASE/'graph'
    clock = json.loads((graph/'clock.json').read_bytes())
    require(clock['caps'] == CAPS and all(detail[a][2]['streaming_encoder'] == STREAM for a in 'ab'),
            'Unexpected staging or memory caps')
    folders = [graph/(arm+'-graph') for arm in 'ab']
    total['input'] = cross.measure([r['events'] for r in total['timeline']['runs']],
                                    [training.records(f) for f in folders],
                                    [json.loads((f/'delivery.json').read_bytes()) for f in folders],
                                    read_lane=lane, labels=('padded', 'indexed'))
    return total


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    task = parser.add_mutually_exclusive_group()
    task.add_argument('--stage', action='store_true')
    task.add_argument('--train', action='store_true')
    args = parser.parse_args()
    if args.stage:
        stage()
    else:
        if args.train:
            libraries()
            training.train(BASE, CONFIG)
        print(json.dumps(report(), allow_nan=False))
