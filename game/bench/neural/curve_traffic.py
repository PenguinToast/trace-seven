"""Offline range and retention experiment for the E398 and E428 curve archives.

Recompress in memory only. Charge the entire terminal evidence tail on each
hypothetical freeze, with no tail reuse. Never publish a sparse archive or
change the required inventory of any existing worker, verifier or restore.
"""
import argparse
import gzip
from hashlib import sha256
import json
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from checkpoint_window import retention as retain
from dual_report import require
import heads_replicates as heads
from multipart_r2 import PART_SIZE
import retire_sequence
import snapshot_delta as archive


def traffic(name, items, records):
    """Count confirmed file ranges only. Reject gaps, duplicates and unknown copies."""
    observed = {}
    for line in records:
        if line[:2] in (['ranges', name], ['copied', name]):
            step = int(line[2])
            copied, sent = observed.setdefault(step, ([], []))
            if line[0] == 'copied':
                require(line[4:-1] == ['ranges', 'within', 'R2'], 'Unexpected copy record')
                copied.append(int(line[3]))
            else:
                require(line[3:-1], 'Empty upload')
                sent.extend(map(int, line[3:-1]))
    require(list(observed) == [i['step'] for i in items], 'Unexpected upload sequence')
    total = previous = 0
    for i in items:
        copies, sent = observed[i['step']]
        k = sum(copies)
        size = i['size']
        require(len(copies) <= 1 and 0 <= k*PART_SIZE <= min(previous, size)
                and sorted(sent) == list(range(k+1, (size-1)//PART_SIZE+2)),
                'Missing or duplicated ranges')
        total += size - k*PART_SIZE
        previous = size
    return total


class Parts:
    """Discard the compressed bytes after measuring full immutable prefix parts."""
    def __init__(self):
        self.size = 0
        self.parts = []
        self.h = sha256()

    def write(self, data):
        view = memoryview(data)
        while view:
            n = min(PART_SIZE-self.size % PART_SIZE, len(view))
            self.h.update(view[:n])
            self.size += n
            if self.size % PART_SIZE == 0:
                self.parts.append(self.h.digest())
            view = view[n:]


def measure(path, job, device, items):
    counts = [i['metadata']['count'] for i in items]
    span = job.get('name') in ('span-a', 'span-b') and job['args'][2:4] == ['--window-curve', '240']
    expected = 480 if span else 80
    require(1 <= len(counts) <= expected+1 and counts[-1] == expected
            and all(type(n) is int and 1 <= n <= expected for n in counts)
            and all(a < b for a, b in zip(counts[:-2], counts[1:-1])), 'Unexpected checkpoint order')
    if '--window-curve' in job['args']:
        if span:
            import span_results as window_results
        else:
            import window_results
        require(path.stat().st_size == items[-1]['size'], 'Changed terminal archive size')
        files, hashes = heads.read_archive(path, job, device['archive'], extended=True, curve=True)
        omitted = window_results.terminal(path, job, files, hashes)
        paths = curve_results.panel_paths(120, 240) if span else curve_results.PATHS
        measured = {key: hashes[key] for key in paths.values()}
        require(device['window'] == dict(omitted_commitments=omitted, measured=measured,
                                         manifest=hashes['window.json']), 'Changed window report')
        return dict(counts=counts, observed_terminal=items[-1]['size'], retained=sorted(measured))
    selections = [retain(n) for n in counts]
    prefix = job['outputs'][0]+'/'
    files, hashes = heads.read_archive(path, job, device['archive'], extended=True, curve=True)
    expected = ['scratch.pt']+[f'lane{i%2}/{i//2:04d}.pt' for i in range(80)]
    for key in expected[1:]:
        marker = json.loads(files[key[:-3]+'.ready.json'])
        require(marker['files']['.pt'] == hashes[key], 'Unverified checkpoint digest')
    for key, pins in (('midpoints', 15), ('endpoints', 39)):
        require(device[key] == {lane: hashes[f'{lane}/{pins:04d}.pt'] for lane in curve_results.LANES},
                'Unexpected scored checkpoint')
    del files
    sinks = [Parts() for _ in counts]
    writers = [gzip.GzipFile(filename='', mode='wb', fileobj=s, compresslevel=1, mtime=0) for s in sinks]
    sizes = [0]*len(sinks)
    with archive._input(path, stamp=dict(size=items[-1]['size'], sha256=device['archive'])) as src:
        for key in expected:
            entry, header = archive._header(src, archive._read(src, 512))
            require(entry.name == prefix+key and entry.size <= 64 << 20, 'Unexpected weight order')
            destinations = [j for j, selection in enumerate(selections) if key in selection]
            for j in destinations:
                writers[j].write(header)
                sizes[j] += len(header)+entry.size+(-entry.size % 512)
            archive._copy(src, entry.size+(-entry.size % 512), *(writers[j].write for j in destinations))
        boundary = [s.parts.copy() for s in sinks]
        # Keep all logs, receipts, training and control data in the cost estimate.
        while True:
            block = archive._read(src, 512)
            if not any(block):
                break
            entry, header = archive._header(src, block)
            require(not entry.name.endswith('.pt'), 'Unexpected extra weights')
            for j, writer in enumerate(writers):
                writer.write(header)
                sizes[j] += len(header)+entry.size+(-entry.size % 512)
            archive._copy(src, entry.size+(-entry.size % 512), *(w.write for w in writers))
        for size, writer in zip(sizes, writers, strict=True):
            writer.write(bytes(1024+(-(size+1024) % 10240)))
            writer.close()
    sent = 0
    prior = []
    for sink, parts in zip(sinks, boundary, strict=True):
        reused = 0
        for a, b in zip(prior, parts):
            if a != b:
                break
            reused += PART_SIZE
        sent += sink.size-reused
        prior = parts
    return dict(counts=counts, original_terminal=items[-1]['size'], estimated_terminal=sinks[-1].size,
                estimated_sent=sent, retained=sorted(selections[-1]))


def report(attempt, verified):
    spec = curve_results.study_for(attempt.parent)
    jobs, _ = heads.plan(attempt.parent, study=spec)
    log = attempt/'campaign.log'
    terminal = heads.receipts(log, attempt, study=spec)
    store = SimpleNamespace(root='offline/scratch/v1/', run=spec.root, client=None, bucket=None)
    queue = {(j.key, j.name): j for j, in retire_sequence.jobs_for(attempt.parent, spec.launch, attempt, store)}
    data = (attempt/'outbox/uploads.json').read_bytes()
    retire_sequence.drained(data, queue, {(spec.launch, k): v for k, v in terminal.items()})
    records = [line.split() for line in log.read_text().splitlines()]
    result = {}
    for job, device in zip(jobs, verified['devices'], strict=True):
        name = job['name']
        require(device['job'] == name and device['archive'] == terminal[name] and not device['resumed'],
                'Expected matching uninterrupted campaign')
        items = [r['item'] for r in json.loads(data)['rows'] if r['item']['job'] == name]
        actual = traffic(name, items, records)
        result[name] = dict(observed_sent=actual, **measure(attempt/(name+'.tar.gz'), job, device, items))
    return result


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    p.add_argument('verified', type=Path)
    args = p.parse_args()
    print(json.dumps(report(args.attempt, json.loads(args.verified.read_bytes())), indent=2))
