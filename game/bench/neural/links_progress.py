"""Provisional E208 Links panels from the operator's endpoint rescues.

From game/: python -B bench/neural/links_progress.py .neural/cloud-handoff-e232/salvage
Add --job links-a (or links-b) to report a single available archive.
Trust the authenticated worker's local JOB.json digest and pinned launch files.
No extraction, checkpoint loading, terminal receipts or queue publication.
"""
import argparse
import io
import json
from pathlib import Path
from statistics import fmean
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import endpoint_rescue
import heads_replicates as heads
import link_replicates as links
from dual_report import digest, require


def read_rescue(folder, job):
    name = job['name']
    path = folder / (name + '.tar.gz')
    if not path.is_file():
        raise FileNotFoundError(f'Missing endpoint rescue {path}')
    info = json.loads((folder / (name + '.json')).read_bytes())
    checked = endpoint_rescue.verify(path, name, info['sha256'])
    require(info == checked and info['partial'] is True, 'Wrong worker rescue record')
    # verify() checked the canonical bounded tar, every retained byte and
    # the exact marker layout. Bind the second read to those very bytes.
    with path.open('rb') as source:
        raw = source.read(checked['size'] + 1)
    require(digest(raw) == checked['sha256'], 'Rescue changed during validation')
    files, hashes, cache = {}, dict(checked['checkpoints']), {}
    prefix, controls = (p + '/' for p in job['outputs'])
    with tarfile.open(fileobj=io.BytesIO(raw), mode='r|gz') as tar:
        for entry in tar:
            if entry.name.startswith(controls):
                cache[entry.name.removeprefix(controls)] = digest(tar.extractfile(entry).read())
            elif entry.name.startswith(prefix) and not entry.name.endswith('.pt'):
                key = entry.name.removeprefix(prefix)
                files[key] = tar.extractfile(entry).read()
                hashes[key] = digest(files[key])
    return files, hashes, cache, checked['sha256']


def trial(folder, job, pins):
    name = job['name']
    files, measured, cache, sha = read_rescue(folder, job)
    queue, study, args = links.provenance(job, pins, files, measured)
    runs, settings = {}, []
    for arm in study['order']:
        rounds = links.schedule(files['workload.json'], name, arm)
        # The 15 omitted optimizer digests per arm are declarations only.
        # Keep them separate from measured bytes. Never fill in a missing
        # endpoint, control, action transcript, audit or training log.
        declared = {}
        for i in range(len(rounds) - 1):
            stem = f'{arm}/{i:04d}'
            declared[stem + '.pt'] = json.loads(files[stem + '.ready.json'])['files']['.pt']
        runs[arm], config, _ = heads.training(
            files, declared | measured, queue, arm, study['performance'][arm], rounds,
            args['training_seed'], links.LINKS, profile=links.profile(arm))
        settings.append({k: v for k, v in config.items()
                         if k not in ('checkpoint', 'checkpoint_sha256', 'profile', 'current_links')})
    require(settings[0] == settings[1], 'Mixed training settings')
    panels = links.panels(files, cache, study, args, queue['past'])
    return dict(name=name, partial=True, rescue_sha256=sha, omitted_intermediate_pt=2 * (links.LINKS.rounds - 1),
                seed=args['training_seed'], deals=args['deals'], device=queue['device'],
                order=study['order'], workload=study['workload'], past=queue['past'],
                controls=panels['full'][0]['controls'], checkpoints=study['checkpoints'], training=runs,
                capped_nonwins={k: sum(len(d.capped) for d in games) for k, (_, games) in panels.items()},
                rows=list(links.results(panels, runs, study['comparisons'])))


def summary(a, b):
    require(a['workload'] != b['workload'] and a['order'] == b['order'][::-1]
            and all(a['controls'][k] != b['controls'][k] for k in heads.FINAL)
            and all(a['checkpoints'][k] == b['checkpoints'][k] for k in ('full', 'access-before', 'current-before')),
            'Expected independent seeds and controls, shared anchors and reversed order')
    for x, y in zip(a['rows'], b['rows'], strict=True):
        row = dict(seat=x['seat'], opponent=x['opponent'])
        require(all(y[k] == v for k, v in row.items()), 'Unmatched comparison rows')
        for key in ('initial', 'endpoint', 'gain_difference'):
            values = x[key]['pp'], y[key]['pp']
            row[key] = dict(mean_pp=fmean(values), range_pp=sorted(values))
        yield row


def report(folder, job=None):
    plan = Path(__file__).resolve().parents[2] / '.neural' / links.LINKS.root
    jobs, pins = heads.plan(plan, study=links.LINKS)
    require(job is None or job in links.LINKS.seeds, 'Unknown Links job')
    runs = [trial(folder, j, pins) for j in jobs if job is None or j['name'] == job]
    return dict(partial=True, evidence='provisional-endpoint-rescue', registrations=links.REGISTRATIONS,
                repeats=runs, summary=list(summary(*runs)) if job is None else [],
                limits='30 intermediate checkpoints per job absent. Timing covers committed training '
                       'segments only. No terminal receipt. Intervals condition on each seed.')


def display(result):
    print('PROVISIONAL Links endpoint rescues.', result['limits'])
    print('Current v9 minus access v8, percentage points with paired 95% intervals.')

    def estimate(change):
        bounds = change['paired95_pp']
        interval = f'[{bounds[0]:+.2f}, {bounds[1]:+.2f}]' if bounds else '[unavailable]'
        return f"{change['pp']:+.2f} {interval}"

    for run in result['repeats']:
        print(run['name'], 'seed', run['seed'], run['device'], 'capped nonwins', run['capped_nonwins'])
        for arm in run['order']:
            t = run['training'][arm]
            print(f"  {arm}: {t['games']} games in {t['wall_s']:.1f}s, {t['games_per_hour']:,.0f}/h,"
                  f" {t['replayed']} recovered, {t['disputed']} disputed")
        for r in run['rows']:
            print(f"  {r['seat']:6} {r['opponent']:8} n={r['games']} full {r['full']} hard {r['hard_control']}",
                  *(f"{a} {r[a]['before']}->{r[a]['after']}" for a in links.PROFILES),
                  'endpoint', estimate(r['endpoint']), 'gain difference', estimate(r['gain_difference']))
    if result['summary']:
        print('Equal-seed means [range] in pp, no pooled interval.')
        for r in result['summary']:
            print(r['seat'], r['opponent'], *(f"{k} {r[k]['mean_pp']:+.2f} "
                  f"[{r[k]['range_pp'][0]:+.2f}, {r[k]['range_pp'][1]:+.2f}]"
                  for k in ('endpoint', 'gain_difference')))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--job', choices=links.LINKS.seeds)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    try:
        result = report(args.folder, args.job)
        if args.json:
            print(json.dumps(result, allow_nan=False))
        else:
            display(result)
    except (ValueError, OSError, KeyError, TypeError, IndexError, tarfile.TarError, EOFError) as exc:
        parser.error(str(exc))
