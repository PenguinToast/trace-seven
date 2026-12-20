"""Recover both E769 Scratch chains at the last complete pair of saves.

Run scatter_resume.py --run from game/. Only the local child process uses
the new CUDA allocation split. No cloud worker or locked comparison changes.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import digest
import scatter_crossover as trial
from stream_fixture import require

ROOT = Path('.neural/scatter-e769r')
START = 8
RESUME = dict(start=START, order='ABBA', block=4)
CAPS = dict(actor=.37, learner=.55)
HASHES = ('fcd43235f0f23a1b5e72eb5e4d49067f947628559d4e003894ad7c57fd9a5e91',
          'ef71145f262462c45e028fe1c5d7fdaddbc5083800f9d511ebe20e0001c74a4c')


def checkpoint(slot):
    return trial.BASE/'graph'/('ab'[slot]+'-graph')/'0007.pt'


def configure_launch(info):
    require(info['continuation'] == trial.CONFIG and info['starts'] == [0, 0]
            and info['rounds'] == START + len(RESUME['order'])*RESUME['block'] == trial.ROUNDS,
            'Wrong crossover')
    info.update(starts=[START]*2, scatter_resume=RESUME, caps=CAPS)


def configure_child(base, slot, info, args, cuda):
    import duplex_worker
    require(base == ROOT and info['starts'] == [START]*2 and info['scatter_resume'] == RESUME
            and info['caps'] == CAPS and info['continuation'] == trial.CONFIG
            and args.checkpoint == trial.training.schedule(trial.CONFIG).parents['ab'[slot]]
            and args.output == ROOT/'graph'/('ab'[slot]+'-graph')
            and not hasattr(args, 'resume') and args.resumable and args.carry_adam
            and digest(checkpoint(slot)) == HASHES[slot], 'Changed continuation')
    args.checkpoint = None
    args.resume, args.resume_sha256 = checkpoint(slot), HASHES[slot]
    # Single child process. One learner can overlap one actor or two
    # actors can overlap. Retain the same maximum combined reservation.
    require((duplex_worker.ACTOR, duplex_worker.LEARNER) == (.26, .66)
            and CAPS['actor'] < CAPS['learner'] and sum(CAPS.values()) <= .92, 'Unexpected CUDA budget')
    duplex_worker.ACTOR, duplex_worker.LEARNER = CAPS['actor'], CAPS['learner']
    cuda.set_per_process_memory_fraction(duplex_worker.ACTOR)


def settings_for(args):
    require((args.resume, args.resume_sha256) in [(checkpoint(i), HASHES[i]) for i in (0, 1)],
            'Unknown scatter restart')
    return RESUME


def stage():
    plan = trial.training.check(trial.BASE, trial.CONFIG)
    for slot in (0, 1):
        path = checkpoint(slot)
        events = [json.loads(s) for s in (trial.BASE/'graph'/f'{slot}.jsonl').read_bytes().splitlines()]
        require(digest(path) == HASHES[slot] and plan.rounds == trial.ROUNDS
                and [r['index'] for r in events if r['event'] == 'saved'] == list(range(slot, 2*START, 2))
                and not path.with_name('0008.pt').exists(), 'Changed saved prefix')
    ROOT.mkdir(exist_ok=True)
    require(not (ROOT/'graph').exists(), 'Refusing to repeat a restart')
    for arm in 'ab':
        name = arm+'.json'
        with (ROOT/name).open('xb') as out:
            out.write((trial.BASE/name).read_bytes())
    trial.training.check(ROOT, trial.CONFIG)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', action='store_true', required=True)
    parser.parse_args()
    stage()
    trial.training.train(ROOT, trial.CONFIG)
