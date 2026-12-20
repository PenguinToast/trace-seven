"""Read E763 and E770 published windows on CPU. No model loads or simulation.

Run panel_capacity.py E763_ATTEMPT E770_ATTEMPT from game/. Until E770 has a
terminal clock, extrapolate training at its observed pace and borrow only
durations from the same E763 slot. Never reuse outcomes or control identities.
"""
import argparse
import json
from math import isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import require
import group_clock
import heads_replicates
import published_window
import shared_epoch


RIVALS = ('guarded', 'past', 'medium', 'hard')
GAMES = 80*432


def costs(files, panel, references):
    """Control and challenger arenas are separate and serial within a panel."""
    rivals = {}
    read = infer = cold = 0.
    for rival in RIVALS:
        rows = [json.loads(s) for s in files[f'{panel}/{rival}.log'].splitlines()]
        cache, = (r for r in rows if 'control_cache_hits' in r)
        arenas = [r['arena'] for r in rows if 'arena' in r]
        n = 144 if rival == 'hard' else 288
        hits = 0 if panel == 'direct' else n
        key = cache['control_reference']
        require(cache['control_games'] == n and cache['control_cache_hits'] == hits
                and cache['challenger_games'] == 288 and key and references.setdefault(rival, key) == key
                and [a['games'] for a in arenas] == ([288] if hits else [n, 288]),
                'Changed controls or challenger coverage')
        for a in arenas:
            require(a['parallel'] == 144 and a['workers'] == 12 and isfinite(a['seconds'])
                    and 0 <= a['read_s'] <= a['seconds']-a['inference_s'] and a['inference_s'] >= 0,
                    'Invalid arena timings')
            read += a['read_s']
            infer += a['inference_s']
        cold += 0 if hits else arenas[0]['seconds']
        rivals[rival] = sum(a['seconds'] for a in arenas)
    # Existing --overlap-past keeps Hard last and never mixes challenger batches.
    return dict(read=read, inference=infer, controls=cold, arenas=sum(rivals.values()),
                past_overlap=min(rivals['past'], rivals['guarded']+rivals['medium']))


def critical(panels, work):
    """Recompute the later exit in each pair, holding starts and gaps fixed."""
    groups = (panels[:1], panels[1:3], panels[3:])
    for p in panels:
        require(work[p['name']]['arenas'] <= p['end']-p['start']+.002, 'Arenas exceed panel')
    def duration(group, key=None, fraction=0.):
        return max(p['exit']-(work[p['name']][key]*fraction if key else 0)
                   for p in group)-group[0]['launch']
    union = sum(duration(g) for g in groups)
    savings = {k: union-sum(duration(g, k, fraction) for g in groups)
               for k, fraction in (('read', .5), ('inference', .5), ('controls', 1.), ('past_overlap', 1.))}
    return dict(panel_union=union, direct=duration(groups[0]), read_2x=savings['read'],
                inference_2x=savings['inference'], free_controls=savings['controls'],
                direct_past_overlap=work['direct']['past_overlap'],
                ideal_past_overlap=savings['past_overlap'])


def device(attempt, job, prior=None):
    files, manifest, sha = published_window.read(attempt, job)
    n = manifest['count']
    require(0 < n <= 80, 'Expected a saved training prefix')
    elapsed = 0.
    for i in range(n):
        marker = json.loads(files[f'lane{i%2}/{i//2:04d}.ready.json'])
        if not i:
            segment = marker['segment']
        log = marker['log']
        shared_epoch.verify(log)
        audit, = (r for r in log if 'verified' in r)
        require(marker['segment'] == segment and isfinite(marker['wall_s']) and marker['wall_s'] > elapsed
                and audit['verified'] == log[-4]['games'] == 432 and log[-4]['iteration'] == i//2
                and log[-4]['teacher_free'] is True, 'Changed training prefix or resumed clock')
        elapsed = marker['wall_s']
    result = dict(archive=sha, updates=n, saved_games=n*432, saved_s=elapsed,
                  saved_games_h=3600*n*432/elapsed, full_run_upper_games_h=3600*GAMES/elapsed)
    if manifest['terminal']:
        study = json.loads(files['study.json'])
        require(n == 80 and not study['resumed'], 'Need complete uninterrupted clocks')
        spans = group_clock.intervals(study)
        refs = {}
        work = {name: costs(files, name, refs) for name in group_clock.NAMES}
        result['serial_work_s'] = {k: sum(w[k] for w in work.values()) for k in ('read', 'inference', 'arenas')}
        savings = critical(study['panels'], work)
        train = study['clock']['end']-study['clock']['start']
        require(train >= elapsed, 'Save after training exit')
        overhead = spans[-1][1]-study['clock']['end']
        result['timing'] = 'measured'
    else:
        require(prior and prior['timing'] == 'measured', 'Need measured reference timings')
        savings = prior['potential_s']
        train, overhead = elapsed*80/n, prior['evaluation_s']
        result['timing'] = 'projection at prefix pace with E763 evaluation durations'
    total = train+overhead
    return dict(result, training_s=train, evaluation_s=overhead, potential_s=savings,
                games_h=dict(training=3600*GAMES/train, through_evaluation=3600*GAMES/total,
                             **{k: 3600*GAMES/(total-s) for k, s in savings.items()}))


def report(reference, current):
    results = {}
    for attempt, root, prefix in ((reference, group_clock.SHARED_RETRY, 'shared'),
                                  (current, group_clock.MECHANICS, 'mechanics')):
        require(attempt.parent.name == root, 'Wrong study')
        jobs, _ = heads_replicates.plan(attempt.parent, study=curve_results.study_for(attempt.parent))
        require([j['name'] for j in jobs] == [prefix+'-'+s for s in 'ab'], 'Wrong device order')
        for j in jobs:
            results[j['name']] = device(attempt, j, results.get('shared-'+j['name'][-1]))
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', type=Path)
    parser.add_argument('current', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.reference, args.current), indent=2))
