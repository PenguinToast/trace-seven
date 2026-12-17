"""Reuse complete scripted control groups on the fixed development field."""
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


SCRIPTED = {'easy', 'medium', 'hard', 'guarded'}
SIDES = ('corp', 'runner')


def _encode(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()


def _digest(value):
    return hashlib.sha256(_encode(value)).hexdigest()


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


def _lineup(row):
    hashes, names = row.get('lists'), row.get('schedule')
    if (not all(isinstance(row.get(s), str) and row[s] for s in SIDES)
            or not isinstance(hashes, list) or len(hashes) != 2
            or not all(isinstance(h, str) and re.fullmatch('[0-9a-f]{16}', h) for h in hashes)
            or not isinstance(names, list) or len(names) != 2
            or not all(isinstance(n, str) and re.fullmatch(f'dev-{s}-([1-9]|1[0-2])-[ab]', n)
                       for s, n in zip(SIDES, names))):
        raise ValueError('Invalid development lineup')
    return row['corp'], row['runner'], hashes, names


class ControlCache:
    """Split controls even on misses so hits never change a neural batch shape.

    The caller verifies the original reference and checkpoint fingerprints
    after run() and only then calls commit(). No model gets cached, including
    past-vs-scripted controls. The checkpoint can therefore vary between runs.
    """
    def __init__(self, directory, config, jobs, reference, seed, sample):
        self.jobs = jobs
        self.hits = 0
        self.path = self.pending = None
        if directory is None:
            return
        if config.get('pool') != 'dev' or 'decks' in config or config.get('supervise'):
            raise ValueError('Control caching requires the built-in development field')
        self.scripted, self.live = [], []
        seen = set()
        for i, job in enumerate(jobs):
            if (set(job) != {'index', *SIDES} or type(job['index']) is not int or job['index'] < 0
                    or not {job[s] for s in SIDES} <= SCRIPTED | {'net', 'past'}):
                raise ValueError('Invalid development job')
            key = job['index'], job['corp'], job['runner']
            if key in seen:
                raise ValueError('Duplicate development job')
            seen.add(key)
            group = self.scripted if all(job[s] in SCRIPTED for s in SIDES) else self.live
            group.append(i)
        if not self.scripted:
            return
        self.limit = config['maxSteps']
        self.command = config.get('runtime', 'node')
        self.runtime = runtime_identity(self.command)
        # Bind the complete ordered deal and pilot schedule, including offsets.
        # The reference covers the rules, deck generator, pilots and card data.
        self.key = _digest(dict(format=1, reference=reference, runtime=self.runtime,
                                config=config, jobs=jobs, seed=seed, sample=sample))
        self.path = Path(directory) / (self.key + '.json')

    def run(self, play):
        if not self.path:
            if any('past' in job.values() for job in self.jobs):
                # A different challenger's game lengths change the padded
                # shape of the next batch. Floating-point noise can then
                # change a sampled Past control even on identical draws.
                # Run it independently every time, including confirmation.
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
        self.pending = None
        self.hits = 0
        warm = self.path.exists()
        if warm:
            entry = json.loads(self.path.read_bytes())
            if (not isinstance(entry, dict) or not isinstance(entry.get('controls'), list)
                    or entry.get('checksum') != _digest([self.key, entry['controls']])):
                raise ValueError('Control cache is corrupt or belongs to another schedule')
            controls = entry['controls']
        else:
            controls = play([self.jobs[i] for i in self.scripted])

        # play() numbers jobs within each group. Reassemble the exact order
        # expected by compare(), including the single shared Hard-vs-Hard row.
        results = [None] * len(self.jobs)
        lineups = {}

        def merge(indices, rows, scripted):
            if len(rows) != len(indices):
                raise ValueError('Incomplete evaluation group')
            for local, (i, row) in enumerate(zip(indices, rows)):
                if (not isinstance(row, dict) or type(row.get('i')) is not int or row['i'] != local
                        or type(row.get('steps')) is not int or not 0 < row['steps'] <= self.limit):
                    raise ValueError('Invalid or out-of-order evaluation result')
                if scripted and (
                        row.get('winner') not in SIDES or not isinstance(row.get('reason'), str)
                        or not row['reason'] or 'planning' in row or 'targets' in row):
                    raise ValueError('Expected completed scripted controls')
                deal = self.jobs[i]['index']
                lineup = _lineup(row)
                if lineups.setdefault(deal, lineup) != lineup:
                    raise ValueError(f'Unmatched control and challenger decks at deal {deal}')
                results[i] = dict(row, i=i)

        merge(self.scripted, controls, scripted=True)
        if self.live:
            merge(self.live, play([self.jobs[i] for i in self.live]), scripted=False)
        if warm:
            self.hits = len(controls)
        elif all(row.get('winner') in SIDES for row in results):
            # Retain the simulator's output order for byte-identical JSONL.
            entry = dict(controls=controls, checksum=_digest([self.key, controls]))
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
            temp.replace(self.path)
        self.pending = None
