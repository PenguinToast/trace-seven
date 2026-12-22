"""E549. Verify the direct panel and two concurrent evaluation pairs.

The coordinator observes launch and exit. The children report start and
end of panel work. Require real work overlap, but charge the entire union
of process lifetimes to evaluation, including startup and shutdown.
"""
from importlib import import_module
import json
from math import fsum, isfinite

from dual_report import require
import duplex_clock


ROOT = 'cloud-group-e549'
PHASE = 'cloud-phase-e556'
BASELINE = 'cloud-baseline-e565'
TILING = 'cloud-tiling-e599'
SHARED = 'cloud-shared-e721'
SHARED_RETRY = 'cloud-shared-e763'
SHARED_ROOTS = (SHARED, SHARED_RETRY)
MECHANICS = 'cloud-mechanics-e770'
BALANCE = 'cloud-balance-e786'
MENU_COST = 'cloud-cost-e803'
INTERACTION = 'cloud-interaction-e815'
INTERACTION_JOBS = ('interaction-a', 'interaction-b')
STREAM = 'cloud-stream-e844'
FRONTIER = 'cloud-frontier-e849'
FORECAST = 'cloud-forecast-e907'
TEMPO = 'cloud-tempo-e983'
ANCHOR = 'cloud-anchor-e1010'
CONTEXT = 'cloud-context-e1047'
PLACEMENT = 'cloud-placement-e1056'
AGE = 'cloud-age-e1115'
CADENCE = 'cloud-cadence-e1304'
OUTLOOK = 'cloud-outlook-e1351'
UNROLL = 'cloud-unroll-e1278'
SEQUENCE = 'cloud-sequence-e1276'
STITCH = 'cloud-stitch-e1259'
LAG = 'cloud-lag-e1165'
ROUTE = 'cloud-route-e1174'
# The same registry drives queue admission, terminal archive names,
# seed and workload validation, and reconstruction of the optimizer rate.
# Values are trusted operator modules. Never import a name from a job.
PILOT_SCHEDULES = {
    FORECAST: 'forecast_rule', TEMPO: 'tempo_rule', ANCHOR: 'anchor_rule',
    CONTEXT: 'context_schedule', PLACEMENT: 'placement_rule', AGE: 'age_rule', LAG: 'lag_rule',
    ROUTE: 'route_rule', STITCH: 'stitch_rule', SEQUENCE: 'sequence_rule', UNROLL: 'unroll_rule',
    CADENCE: 'cadence_rule', OUTLOOK: 'outlook_rule',
}
RATE_PILOTS = (TEMPO, PLACEMENT)
MATCHED_PILOTS = tuple(PILOT_SCHEDULES)
PILOT_JOBS = tuple(f'{root.split("-")[1]}-{slot}' for root in MATCHED_PILOTS for slot in 'ab')
EARLY_ROOTS = (MECHANICS, BALANCE, MENU_COST, INTERACTION, STREAM, FRONTIER, *MATCHED_PILOTS)
ROOTS = (ROOT, PHASE, BASELINE, TILING, *SHARED_ROOTS, *EARLY_ROOTS)
NAMES = ('direct', 'lane0-40', 'lane1-40', 'lane0-16', 'lane1-16')
STAMPS = ('launch', 'start', 'end', 'exit')
FIELDS = {'name', *STAMPS, *('unix_'+s for s in STAMPS)}


def pilot(root):
    require(root in PILOT_SCHEDULES, 'Unknown matched pilot')
    return import_module(PILOT_SCHEDULES[root])


def _number(x):
    return type(x) in (int, float) and isfinite(x) and x > 0


def intervals(study):
    """Return ordered, disjoint process windows after checking both time bases."""
    clock, panels = study['clock'], study['panels']
    require(isinstance(panels, list) and len(panels) == len(NAMES)
            and all(isinstance(p, dict) and p.keys() == FIELDS and p['name'] == name
                    for name, p in zip(NAMES, panels)), 'Changed grouped panel records')
    offsets = []
    for row in [clock, *panels]:
        for key in (('start', 'end') if row is clock else STAMPS):
            mono, unix = row[key], row['unix_'+key]
            require(_number(mono) and _number(unix), 'Invalid grouped timestamps')
            offsets.append(unix-mono)
    require(max(offsets)-min(offsets) < .1, 'Inconsistent Unix and monotonic clocks')
    # A restart before both endpoints committed cannot have finished a
    # panel. With both present, the children may just revalidate old work.
    restored = study['resumed'] and all(r['start_iteration'] == 40 for r in clock['runs'])
    for prefix in ('', 'unix_'):
        launch, start, end, exit_key = (prefix+s for s in STAMPS)
        require(clock[start] < clock[end] and all(p[launch] <= p[start] < p[end] <= p[exit_key]
                                                  for p in panels), 'Invalid child lifetime')
        previous = clock[end]
        for group in (panels[:1], panels[1:3], panels[3:]):
            require(previous <= group[0][launch] <= group[-1][launch], 'Overlapping or reordered groups')
            require(restored or max(p[start] for p in group) < min(p[end] for p in group),
                    'Missing overlap between panel evaluations')
            previous = max(p[exit_key] for p in group)
    spans = []
    for panel in panels:
        left, right = panel['launch'], panel['exit']
        if spans and left <= spans[-1][1]:
            spans[-1] = spans[-1][0], max(spans[-1][1], right)
        else:
            spans.append((left, right))
    return spans


def timing(study, files, runs, *, early=False):
    """Called after curve_results verifies the two prefixes and restart status."""
    spans = intervals(study)
    if study['resumed']:
        return None
    clock, panels = study['clock'], study['panels']
    # Use the authenticated queue destination to select the same verifier
    # for the full report and for generic phase and activity readers.
    if early and 'queue.json' in files and json.loads(files['queue.json'])['args'][0] in {
            '.neural/'+job for job in INTERACTION_JOBS}:
        from handoff_crossover import Crossover
        with Crossover(INTERACTION_JOBS).clock_check():
            stats = duplex_clock.verify(clock, files, runs, rounds=40, early=True)
    else:
        stats = duplex_clock.verify(clock, files, runs, rounds=40, early=early)
    elapsed = spans[-1][1]-clock['start']
    overlap = fsum(min(a['end'], b['end'])-max(a['start'], b['start'])
                   for a, b in (panels[1:3], panels[3:]))
    return dict(stats, panel_s={p['name']: p['end']-p['start'] for p in panels},
                panel_overlap_s=overlap, panel_union_s=fsum(b-a for a, b in spans),
                through_panels_s=elapsed, through_panels_games_h=stats['games']*3600/elapsed,
                through_panels_voluntary_s=sum(r['decisions'] for r in runs.values())/elapsed)
