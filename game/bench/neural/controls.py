"""Freeze all non-challenger games for one matched evaluation suite."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


SCRIPTED = {'easy', 'medium', 'hard', 'guarded'}
SIDES = ('corp', 'runner')


def reference_hash():
    """Fingerprint both pilots, search, rules and card inputs, independent of line endings."""
    root = Path(__file__).resolve().parents[2]
    digest = hashlib.sha256()
    # catalog.ts and engine/match.ts also import physical card definitions,
    # public turn history and setup from outside engine/. A caller may
    # launch from a frozen tree containing only the required dependencies.
    for pattern in ('*.ts', 'ai/**/*.ts', 'engine/**/*.ts', 'heist/**/*.ts',
                    'puzzles/**/*.ts', 'story/**/*.ts', 'data/**/*.json', 'bench/guarded.ts',
                    'bench/neural/*.ts', 'bench/rust/tensor.ts', 'bench/rust/live.ts',
                    'bench/rust/captions.ts', 'bench/rust/corp_text.ts', 'bench/rust/link_probe.ts', 'bench/rust/audit.ts',
                    'bench/rust/preview.json', 'bench/rust/compact_titles.json', 'bench/neural/arena.py', 'bench/neural/native_forward.py',
                    'bench/neural/model.py', 'bench/neural/ensemble.py', 'bench/neural/relations.py',
                    'bench/neural/recent.py', 'bench/neural/turn_memory.py', 'bench/neural/relation_fork.py',
                    'bench/neural/train.py', 'bench/neural/wire.py', 'bench/neural/controls.py',
                    'bench/neural/collect.py', 'bench/neural/workers.py', 'bench/neural/routes.py',
                    'bench/neural/styles.py', 'bench/worlds2026/swiss.json'):
        for file in sorted(root.glob(pattern)):
            digest.update(file.relative_to(root).as_posix().encode() + b'\0')
            digest.update(file.read_bytes().replace(b'\r\n', b'\n') + b'\0')
    return digest.hexdigest()


def validate_profiles(config):
    """Only the challenger can vary its observation profile on a dev panel.

    The offline scorecard uses this check without importing PyTorch. A full
    panel (including pre-profile logs) omits the field altogether.
    """
    profiles = config['profiles']
    if (not isinstance(profiles, dict) or set(profiles) != {'net'}
            or not isinstance(profiles['net'], str)
            or not re.fullmatch(r'manual-compact-(?:[2-9](?:-pass)?|1[01]-pass)', profiles['net'])):
        raise ValueError('Expected one supported compact challenger profile and a full Past')
    if config.get('refinement') is not None and profiles['net'] != 'manual-compact-9-pass':
        raise ValueError('Only compact 9-pass supports frozen-policy refinement')
    if (config.get('pool') != 'dev' or type(config.get('version')) is not int or config['version'] != 2
            or config.get('manual') is not True or config.get('selective', False) is not False
            or config.get('search', 0) != 0 or config.get('routes', False) is not False
            or config.get('registrationPrefix')):
        raise ValueError('Compact evaluation requires a manual v2 development panel without tactical search or selective play')


def _encode(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()


def _digest(value):
    return hashlib.sha256(_encode(value)).hexdigest()


def ensemble_identity(method, first, second, past=None):
    """A composite has its own identity. Neither member may be the reserved rival."""
    if (method not in ('logits', 'probabilities') or first == second or past in (first, second)
            or not all(isinstance(k, str) and re.fullmatch('[0-9a-f]{64}', k) for k in (first, second))):
        raise ValueError('Expected two distinct ensemble checkpoints separate from Past')
    definition = dict(method=method, members=sorted((first, second)))
    return dict(checkpoint=_digest(definition), ensemble=definition)


def control_checksum(key, rows):
    """Bind complete outcomes to their original deals and seats, independent of log order."""
    games = [(r['index'], r['corp'], r['runner'], r['outcome']) for r in rows]
    games.sort(key=lambda game: game[:3])
    return _digest([key, games])


def runtime_identity(command):
    binary = shutil.which(command)
    if not binary:
        raise FileNotFoundError(command)
    path = Path(binary).resolve()
    digest = hashlib.sha256()
    with path.open('rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            digest.update(chunk)
    version = subprocess.check_output([binary, '--version'], text=True).strip()
    return dict(executable=str(path), version=version, sha256=digest.hexdigest())


def _lineup(row, pool):
    hashes, names = row.get('lists'), row.get('schedule')
    if (not all(isinstance(row.get(s), str) and row[s] for s in SIDES)
            or not isinstance(hashes, list) or len(hashes) != 2
            or not all(isinstance(h, str) and re.fullmatch('[0-9a-f]{16}', h) for h in hashes)
            or not isinstance(names, list) or len(names) != 2
            or not all(isinstance(n, str) and re.fullmatch(f'{pool}-{s}-([1-9]|1[0-2])-[ab]', n)
                       for s, n in zip(SIDES, names))):
        raise ValueError('Invalid evaluation lineup')
    return row['corp'], row['runner'], hashes, names


class ControlCache:
    """Split controls even on misses so hits never change a neural batch shape.

    The caller verifies the original reference and checkpoint fingerprints
    after run() and only then calls commit(). The frozen opponent is part of
    the key. The candidate never contributes a stored game or a cache key.
    """
    def __init__(self, directory, config, jobs, reference, seed, sample, past=None, inference=None,
                 *, path_bound=False):
        self.jobs = jobs
        self.key = self.checksum = None
        self.hits = 0
        self.path = self.pending = None
        if 'profiles' in config:
            validate_profiles(config)
            if config.get('refinement') is not None:
                raise ValueError('Apply refinement only to isolated challengers after splitting controls')
            if directory is None:
                raise ValueError('Compact evaluation requires a control cache')
        if directory is None:
            return
        self.pool = config.get('pool')
        if self.pool not in ('dev', 'confirm') or 'decks' in config or config.get('supervise'):
            raise ValueError('Control caching requires a built-in development or confirmation field')
        self.controls, self.live = [], []
        seen = set()
        baselines, opponents = set(), set()
        for i, job in enumerate(jobs):
            if (set(job) != {'index', *SIDES} or type(job['index']) is not int or job['index'] < 0
                    or not {job[s] for s in SIDES} <= SCRIPTED | {'net', 'past'}):
                raise ValueError('Invalid evaluation job')
            key = job['index'], job['corp'], job['runner']
            if key in seen:
                raise ValueError('Duplicate evaluation job')
            seen.add(key)
            if 'net' in key[1:]:
                self.live.append(i)
                opponents.add(job['runner'] if job['corp'] == 'net' else job['corp'])
            else:
                self.controls.append(i)
        if len(opponents) != 1 or 'net' in opponents:
            raise ValueError('Expected one opponent for both challenger seats')
        opponent = opponents.pop()
        for i in self.controls:
            pair = self.jobs[i]
            if opponent not in (pair['corp'], pair['runner']):
                raise ValueError('Wrong control opponent')
            baselines.add(pair['runner'] if pair['corp'] == opponent else pair['corp'])
        if len(baselines) != 1 or not baselines <= SCRIPTED:
            raise ValueError('Expected one scripted baseline')
        baseline = baselines.pop()
        expected = {(i, c, r) for i in {j['index'] for j in jobs} for pilot in ('net', baseline)
                    for c, r in ((pilot, opponent), (opponent, pilot))}
        if seen != expected:
            raise ValueError('Incomplete evaluation schedule')
        if opponent == 'past':
            if (not isinstance(past, str) or not re.fullmatch('[a-f0-9]{64}', past)
                    or not isinstance(inference, dict) or not inference):
                raise ValueError('Require frozen checkpoint and inference fingerprints')
        elif past is not None:
            raise ValueError('Unexpected frozen opponent')
        self.limit = config['maxSteps']
        self.command = config.get('runtime', 'node')
        self.runtime = runtime_identity(self.command)
        # Bind the complete ordered deal and pilot schedule, including offsets.
        # The reference covers the rules, deck generator, pilots and card data.
        # Temperature here belongs only to the challenger. Past's sampling
        # temperature and numeric settings are in its inference fingerprint.
        # The validated profiles map contains only net. Neither hard nor
        # full-v2 Past uses the challenger's encoder in the isolated batch.
        settings = {k: v for k, v in config.items() if k not in ('temperature', 'profile', 'profiles')}
        # The sealed cloud worker puts an identical Bun binary in a different
        # directory for each launch. Relocation alone must not cost a new set
        # of baseline games. Retain its version, bytes and invocation name.
        # commit() still checks the exact path throughout this evaluation.
        runtime = self.runtime
        if not path_bound and self.command == 'bun' and Path(runtime['executable']).name in ('bun', 'bun.exe'):
            runtime = dict(runtime, executable=Path(runtime['executable']).name)
        self.key = _digest(dict(format=3, reference=reference, runtime=runtime,
                                config=settings, jobs=jobs, seed=seed, sample=sample,
                                past=past, inference=inference if past else None))
        self.path = Path(directory) / self.pool / (self.key + '.json')

    def run(self, play):
        if not self.path:
            if any('past' in job.values() for job in self.jobs):
                # A different challenger's game lengths change the padded
                # shape of the next batch. Floating-point noise can then
                # change a sampled Past control even on identical draws.
                # Even an uncached run must keep those batches independent.
                results = [None] * len(self.jobs)
                for challenger in (False, True):
                    indices = [i for i, j in enumerate(self.jobs) if ('net' in j.values()) == challenger]
                    if indices:
                        rows = play([self.jobs[i] for i in indices])
                        for local, (i, row) in enumerate(zip(indices, rows, strict=True)):
                            if row['i'] != local:
                                raise ValueError('Out-of-order frozen opponent result')
                            results[i] = dict(row, i=i)
                return results
            return play(self.jobs)
        self.pending = self.checksum = None
        self.hits = 0
        warm = self.path.exists()

        def checksum(rows):
            return control_checksum(self.key, (dict(self.jobs[i], outcome=row)
                                               for i, row in zip(self.controls, rows, strict=True)))

        if warm:
            entry = json.loads(self.path.read_bytes())
            if (not isinstance(entry, dict) or not isinstance(entry.get('controls'), list)
                    or len(entry['controls']) != len(self.controls)
                    or entry.get('checksum') != checksum(entry['controls'])):
                raise ValueError('Control cache is corrupt or belongs to another schedule')
            controls = entry['controls']
        else:
            controls = play([self.jobs[i] for i in self.controls])

        # play() numbers jobs within each group. Reassemble the exact order
        # expected by compare(), including the single shared Hard-vs-Hard row.
        results = [None] * len(self.jobs)
        lineups = {}

        def merge(indices, rows, control):
            if len(rows) != len(indices):
                raise ValueError('Incomplete evaluation group')
            for local, (i, row) in enumerate(zip(indices, rows)):
                # Stored controls use the same indices as their exported JSONL.
                expected = i if control and warm else local
                if (not isinstance(row, dict) or type(row.get('i')) is not int or row['i'] != expected
                        or type(row.get('steps')) is not int or not 0 < row['steps'] <= self.limit):
                    raise ValueError('Invalid or out-of-order evaluation result')
                if control and (
                        row.get('winner') not in SIDES or not isinstance(row.get('reason'), str)
                        or not row['reason'] or 'planning' in row or 'targets' in row):
                    raise ValueError('Expected completed controls')
                deal = self.jobs[i]['index']
                lineup = _lineup(row, self.pool)
                if lineups.setdefault(deal, lineup) != lineup:
                    raise ValueError(f'Unmatched control and challenger decks at deal {deal}')
                results[i] = dict(row, i=i)

        merge(self.controls, controls, control=True)
        merge(self.live, play([self.jobs[i] for i in self.live]), control=False)
        if warm:
            self.checksum = entry['checksum']
            self.hits = len(controls)
        else:
            controls = [results[i] for i in self.controls]
            self.checksum = checksum(controls)
        if not warm and all(row.get('winner') in SIDES for row in results):
            # Retain the simulator's output order for byte-identical JSONL.
            entry = dict(controls=controls, checksum=self.checksum)
            self.pending = json.dumps(entry, separators=(',', ':'), allow_nan=False).encode()
        return results

    def commit(self):
        if (self.pending is not None or self.hits) and self.runtime != runtime_identity(self.command):
            raise RuntimeError('Simulator runtime changed during evaluation')
        if self.pending is None:
            return
        self.path.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=self.path.parent) as folder:
            temp = Path(folder) / 'controls.json'
            temp.write_bytes(self.pending)
            # Publish only a complete file. Concurrent suites must never
            # replace the first reference with a different GPU realization.
            try:
                if os.name == 'nt':
                    # Windows rename has no-replace semantics.
                    os.rename(temp, self.path)
                else:
                    os.link(temp, self.path)
            except FileExistsError:
                if self.path.read_bytes() != self.pending:
                    raise RuntimeError('A different reference won publication. Retry with the fixed controls.')
        self.pending = None
