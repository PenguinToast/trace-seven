"""Build a reusable, independently refereed replay set from a finished queue job.

Use the operator's jobs.json and published SHA-256, never the worker's scripts,
weights, paths or runtime. Only primary arms count, excluding timing mirrors.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive, sim_command
from model import schema
from native import SCRIPT
from native_replay import verify_round
from native_trial import arguments, learning_arms, registration_rounds, trial_lanes


def recipe(plan, name):
    jobs = [j for j in plan['jobs'] if j['name'] == name]
    if (len(jobs) != 1 or not jobs[0]['args'][0].endswith('/native_trial.py')
            or jobs[0]['args'][1] != jobs[0]['outputs'][0]):
        raise ValueError('Expected one native trial from the local queue plan')
    trial = arguments(jobs[0]['args'][1:])
    if trial.validate or trial.smoke:
        raise ValueError('Expected a full training trial')
    return trial, tuple(learning_arms(trial)) or trial_lanes(trial)


def schedules(trial, runtime):
    command = [*sim_command(runtime)[:-1], SCRIPT.with_name('policy_probe.ts'), '--seed', trial.seed,
               '--rounds', str(trial.iterations), '--shards', '1', '--shard', '0']
    _, rounds = registration_rounds(subprocess.check_output(command), trial, schema(2, runtime)['cardIds'])
    for spec in rounds:
        spec.update(forced_passes=True, live_ice=True, subroutines=True, captions=True)
        if trial.corp_text:
            spec['corp_text'] = True
        if getattr(trial, 'current_links', False):
            spec['current_links'] = True
        if getattr(trial, 'access_links', False):
            spec['access_links'] = True
        if trial.corp_text or trial.run_history or spec.get('access_links'):
            spec['run_history'] = True
        spec.update(mode='policy', warmup=0)
    return rounds


def read_transcripts(archive, digest, folder, trial, arms):
    wanted = {f'{trial.directory.as_posix()}/{arm}/{i:04d}{end}': folder / arm / f'{i:04d}{end}'
              for arm in arms for i in range(trial.iterations)
              for end in ('.json', '.choices.json', '.audit.json')}
    missing = set(wanted)
    with archive.open('rb') as stream:
        if hashlib.file_digest(stream, 'sha256').hexdigest() != digest:
            raise ValueError('Result archive digest mismatch')
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode='r|gz') as tar:
            size = 0
            for count, member in enumerate(tar, 1):
                size += member.size
                if (not member.isreg() or member.issparse() or member.size < 0
                        or size > 8 * 1024**3 or count > 50000):
                    raise ValueError('Invalid queue archive member')
                if member.name not in wanted:
                    continue
                if member.name not in missing or not 0 < member.size <= 16 * 1024**2:
                    raise ValueError('Duplicate or invalid transcript')
                missing.remove(member.name)
                path = wanted[member.name]
                path.parent.mkdir(exist_ok=True)
                with tar.extractfile(member) as source:
                    path.write_bytes(source.read())
    if missing:
        raise ValueError('Missing trial transcript')


def verify(archive, digest, plan, name, output, runtime, workers):
    if output.exists():
        raise FileExistsError(output)
    trial, arms = recipe(plan, name)
    rounds = schedules(trial, runtime)
    with TemporaryDirectory(dir=output.parent) as tmp:
        folder = Path(tmp) / 'verified'
        folder.mkdir()
        read_transcripts(archive, digest, folder, trial, arms)
        for arm in arms:
            for i, spec in enumerate(rounds):
                path = folder / arm / f'{i:04d}.json'
                verify_round(path, spec, runtime, workers)
                print(json.dumps(dict(arm=arm, iteration=i, verified=spec['games'])), flush=True)
            (folder / arm / 'args.json').write_text(json.dumps(dict(
                iterations=len(rounds), job=name, archive_sha256=digest)))
        folder.rename(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plan', type=Path)
    parser.add_argument('job')
    parser.add_argument('archive', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--audit-workers', type=positive, default=4)
    args = parser.parse_args()
    verify(args.archive, args.sha256, json.loads(args.plan.read_bytes()), args.job,
           args.output, args.runtime, args.audit_workers)
