"""Count distinct accepted E542 transcripts in the closed archives without replaying a game."""
from collections import Counter
import json
from pathlib import Path
import re
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
import span_results as span


def accepted(audit, games):
    """Only the final referee table counts. Ignore provisional or superseded attempts."""
    rows = audit['checked']
    require(len(rows) == games and sorted(row['deal'] for row in rows) == list(range(games)),
            'Missing or repeated deal')
    for row in rows:
        require(re.fullmatch('[a-f0-9]{64}', row['digest']) and row['winner'] in ('corp', 'runner')
                and 0 <= row['passes'] < row['steps'], 'Invalid accepted transcript')
        yield bytes.fromhex(row['digest']), row['winner'], row['steps'], row['passes']


def evidence(path, device, *, rounds=span.ROUNDS):
    """Read only terminal audits and save markers from the previously verified tar."""
    require(dual_queue.digest(path) == device['archive'], 'Changed terminal archive')
    prefix = '.neural/'+device['job']+'/'
    stems = [f'{lane}/{n:04d}' for lane in span.base.LANES for n in range(rounds)]
    names = {s+ext for s in stems for ext in ('.ready.json', '.audit.json')} | {'window.json'}
    data = {}
    with tarfile.open(path, mode='r|gz') as archive:
        for file in archive:
            key = file.name.removeprefix(prefix)
            if file.name.startswith(prefix) and key in names:
                require(key not in data and file.isfile() and 0 < file.size < 8 << 20, 'Invalid evidence member')
                data[key] = archive.extractfile(file).read()
    require(data.keys() == names and digest(data['window.json']) == device['window']['manifest'],
            'Incomplete archive or changed manifest')
    manifest = json.loads(data['window.json'])
    for stem in stems:
        marker, audit = data[stem+'.ready.json'], data[stem+'.audit.json']
        require(digest(marker) == manifest['markers'][stem]
                and digest(audit) == json.loads(marker)['files']['.audit.json'], 'Changed referee evidence')
        update, = [r for r in json.loads(marker)['log'] if 'iteration' in r]
        require(update['iteration'] == int(stem.split('/')[1]) and update['teacher_free'] is True
                and update['games'] == 432, 'Wrong training update')
        yield stem.split('/')[0], json.loads(audit), update


def report(folder):
    terminal = span.heads.receipts(folder/'campaign.log', folder, study=span.protocol())
    verified = json.loads((folder/'span.verified.json').read_bytes())
    fingerprints, receipts = set(), set()
    streams = {}
    for job, device in zip(span.SEEDS, verified['devices'], strict=True):
        require(job == device['job'] and device['archive'] == terminal[job], 'Wrong E542 terminal')
        for lane, audit, update in evidence(folder/(job+'.tar.gz'), device):
            stats = streams.setdefault(job+'/'+lane, Counter())
            rows = list(accepted(audit, 432))
            # Every recorded choice contributes to the digest, including singletons.
            # The training clock counts only menus with a voluntary decision.
            require(sum(r[3] for r in rows) == update['forced_passes']
                    and 0 < update['decisions'] <= sum(r[2]-r[3] for r in rows), 'Invalid menu counts')
            stats['decisions'] += update['decisions']
            for receipt in rows:
                key, _, steps, passes = receipt
                stats.update(games=1, steps=steps, passes=passes, observations=steps-passes)
                fingerprints.add(key)
                receipts.add(receipt)
        for lane in span.base.LANES:
            s = streams[job+'/'+lane]
            require(s['games'] == device['training'][lane]['games'] == span.ROUNDS*432
                    and s['decisions'] == device['training'][lane]['decisions'], 'Changed training counts')
    totals = sum(streams.values(), Counter())
    return dict(streams=streams, totals=totals, distinct_digests=len(fingerprints),
                distinct_receipts=len(receipts), repeated_digests=totals['games']-len(fingerprints))


if __name__ == '__main__':
    print(json.dumps(report(Path(sys.argv[1]).resolve(strict=True)), allow_nan=False))
