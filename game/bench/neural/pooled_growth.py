"""E873. Estimate progress across both rates on already scored development grids.

Read the verified E851 panels with --through 120 or --through 240.
Use --relay for E859, --stride for E900, --sweep for E1100, --sustain for E1148,
--grow for E1201, --reach for E1239, --ascent for E1268, --summit for E1293,
--traverse for E1343, --advance for E1442 or --voyage for E1505.
With --through 120 add --midpoint SHA256 for a verified comparison to
both the matched starting policies and the shared same-seat control.
With --through 240 add
--trend SHA256 to verify the published terminal report and estimate
both halves and opponent contrasts. Run the latter with CUDA hidden,
the pinned Bun and -IB. Never run a candidate or read confirmation.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
from circuit_growth import FINAL, SIDES, TRANSFER, estimate, report as growth, series
from circuit_rule import LANES, MID, ROUNDS, require


def paired_changes(arms):
    """Both learners on a grid reuse each opening and all its control outcomes."""
    paired = []
    for base, fast in zip(arms['base'], arms['fast'], strict=True):
        require(base['job'] == fast['job'] and base['hard'] == fast['hard'], 'Changed grid or controls')
        paired.append([x+y for x, y in zip(base['gains'], fast['gains'], strict=True)])
    return paired


def pool(arms, rivals):
    paired = paired_changes(arms)
    gain = estimate(paired, 2*len(rivals))
    totals = {k: sum(row[k] for group in arms.values() for row in group) for k in ('start', 'end')}
    require(sum(gain['net_by_grid']) == totals['end']-totals['start'], 'Inconsistent gains')
    return dict(games=2*len(rivals)*sum(map(len, paired)), **totals, gain=gain)


def read(field, age, pin=None, *, weights=None, midpoint=False):
    if midpoint:
        require(age == MID and pin is not None, 'Expected a pinned midpoint')
    # Live handoffs share age zero with the previous course. Recovered
    # archives supply all checkpoint ages together in one directory.
    current = field.root/'weights' if weights is None else weights
    initial = field.initial_weights if weights is None and field.initial_weights is not None else current
    raw = (field.root/f'through-{age}.json').read_bytes()
    if pin is not None:
        require(age == (MID if midpoint else ROUNDS) and sha256(raw).hexdigest() == pin,
                'Expected pinned midpoint' if midpoint else 'Expected pinned terminal report')
    prior = json.loads(raw)
    ages = (0, MID, ROUNDS) if pin is not None and not midpoint else (0, age)
    if pin is not None:
        require(field.reference() == prior['reference'] and field.plan.REFERENCE == prior['linux_reference'],
                'Changed scoring reference')
    rows = {}
    for job in field.rule.SEEDS:
        points = {}
        for lane in LANES:
            for when in ages:
                sha = prior['panels'][job][f'{lane}-{when}']['sha']
                require(len(sha) == 64 and all(c in '0123456789abcdef' for c in sha), 'Invalid checkpoint')
                folder = initial if when == 0 else current
                points[job, lane, when] = folder/(sha+'.pt'), sha
        controls, rows[job] = panels.grid(job, points, prior['reference'], False, field)
        require(controls == prior['controls'][job], 'Changed controls')
    require(len({v for controls in prior['controls'].values() for v in controls.values()}) == 8,
            'Control overlap between grids')
    if pin is not None:
        for group in rows.values():
            require(len({entry['sha'] for entry in group.values()}) == len(LANES)*len(ages),
                    'Missing or repeated weights')
            opening = group[LANES[0], 0]['games']
            for entry in group.values():
                for first, game in zip(opening, entry['games'], strict=True):
                    require(not game.capped and (first.identities, first.lists, first.labels)
                            == (game.identities, game.lists, game.labels), 'Unpaired or capped game')
        result = growth(rows, ages, prior['mean_gpu_hours_per_learner'], rule=field.rule)
        require(json.loads(json.dumps(result, allow_nan=False)) == prior['growth'], 'Changed paired estimates')
    return prior, rows


def report(field, age):
    prior, rows = read(field, age)
    groups = {r: (r,) for r in FINAL} | {'transfer': TRANSFER, 'scripted': ('medium', 'guarded')}
    results = {}
    for seat in SIDES:
        results[seat] = {}
        for label, rivals in groups.items():
            arms = series(rows, seat, rivals, age, field.rule)
            if label != 'scripted':
                saved = prior['growth'][str(age)][seat][label]
                for rate, devices in arms.items():
                    for k in ('start', 'end', 'hard'):
                        require(saved[rate][k] == sum(row[k] for row in devices), 'Changed paired counts')
            results[seat][label] = pool(arms, rivals)
    return results


def difference(left, right, multiplier=1):
    """Subtract on each opening before estimating variability across openings."""
    return [[x-multiplier*y for x, y in zip(a, b, strict=True)] for a, b in zip(left, right, strict=True)]


def periods(midpoint, endpoint, denominator):
    """Changes share the same initial sample. The midpoint enters acceleration twice."""
    return dict(first=estimate(midpoint, denominator), full=estimate(endpoint, denominator),
                second=estimate(difference(endpoint, midpoint), denominator),
                second_minus_first=estimate(difference(endpoint, midpoint, 2), denominator))


def against_control(rows, seat, rivals, *, age=ROUNDS):
    """Count a shared Hard control once per opening, however many learners reuse it."""
    paired = []
    for group in rows.values():
        gaps = []
        for left, right in zip(*(group[lane, age]['games'] for lane in LANES), strict=True):
            def score(game, player):
                return tuple(game.winners[(player, r) if seat == 'corp' else (r, player)] == seat
                             for r in rivals)
            baseline = score(left, 'hard')
            require(baseline == score(right, 'hard'), 'Changed control wins')
            gaps.append(sum(score(left, 'net'))+sum(score(right, 'net'))-2*sum(baseline))
        paired.append(gaps)
    return estimate(paired, 2*len(rivals))


def midpoint(field, age, pin):
    """Compare matched siblings at the midpoint without reading terminal panels."""
    from curve import family_effects
    _, rows = read(field, age, pin, midpoint=True)

    def deals(at):
        return [game for group in rows.values() for lane in LANES for game in group[lane, at]['games']]

    groups = {r: (r,) for r in FINAL} | {'transfer': TRANSFER, 'scripted': ('medium', 'guarded')}
    out = {}
    for seat in SIDES:
        out[seat] = {}
        for label, rivals in groups.items():
            arms = series(rows, seat, rivals, age, field.rule)
            totals = pool(arms, rivals)
            control = against_control(rows, seat, rivals, age=age)
            # The same Hard game occurs once in each arm of the pair.
            hard = sum(row['hard'] for row in arms['base'])
            require(sum(control['net_by_grid']) == totals['end']-2*hard, 'Unmatched midpoint control')
            out[seat][label] = dict(totals, vs_control=control, same_seat=hard)
            if label in ('hard', 'transfer'):
                out[seat][label]['families'] = family_effects(deals(age), deals(0), seat, rivals)
    return dict(report=pin, summary=out)


def trend(field, age, pin):
    from curve import family_effects
    prior, rows = read(field, age, pin)

    def deals(at):
        return [game for group in rows.values() for lane in LANES for game in group[lane, at]['games']]

    hours = prior['mean_gpu_hours_per_learner']
    groups = {r: (r,) for r in FINAL} | {'transfer': TRANSFER}
    output, changes = {}, {}
    for seat in SIDES:
        out = output[seat] = {}
        for label, rivals in groups.items():
            mid, end = [series(rows, seat, rivals, when, field.rule) for when in (MID, ROUNDS)]
            both = changes[seat, label] = (paired_changes(mid), paired_changes(end))
            scores = periods(*both, 2*len(rivals))
            totals = pool(end, rivals)
            hard = sum(d['hard'] for group in end.values() for d in group)
            gap = against_control(rows, seat, rivals)
            require(sum(gap['net_by_grid']) == totals['end']-hard, 'Unmatched control')
            out[label] = dict(games=totals['games'], start=totals['start'], mid=pool(mid, rivals)['end'],
                              end=totals['end'], control=hard, end_minus_control=gap, **scores)
            if label in ('hard', 'transfer'):
                out[label]['families'] = family_effects(deals(ROUNDS), deals(0), seat, rivals)
            if hours:
                out[label]['full_pp_per_gpu_hour'] = scores['full']['pp']/hours
        # Each opening has two Hard games and six transfer games across both learners.
        gaps = [difference([[3*v for v in grid] for grid in hard], others)
                for hard, others in zip(changes[seat, 'hard'], changes[seat, 'transfer'], strict=True)]
        out['hard_minus_transfer'] = periods(*gaps, 6)
    for label in ('hard', 'transfer'):
        gaps = [difference(c, r) for c, r in zip(changes['corp', label], changes['runner', label], strict=True)]
        output.setdefault('corp_minus_runner', {})[label] = periods(*gaps, 2*len(groups[label]))
    return dict(published=pin, mean_gpu_hours_per_learner=hours, results=output)


def main(argv=None):
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--through', type=int, choices=(MID, ROUNDS), required=True)
    group = cli.add_mutually_exclusive_group()
    group.add_argument('--relay', action='store_true')
    group.add_argument('--stride', action='store_true')
    group.add_argument('--sweep', action='store_true', help='Read the E1100 development grids')
    group.add_argument('--reach', action='store_true', help='Read the E1239 development grids')
    group.add_argument('--summit', action='store_true', help='Read the E1293 development grids')
    group.add_argument('--voyage', action='store_true', help='Read the E1505 development grids')
    group.add_argument('--advance', action='store_true', help='Read the E1442 development grids')
    group.add_argument('--traverse', action='store_true', help='Read the E1343 development grids')
    group.add_argument('--ascent', action='store_true', help='Read the E1268 development grids')
    group.add_argument('--grow', action='store_true', help='Read the E1201 development grids')
    group.add_argument('--sustain', action='store_true', help='Read the E1148 development grids')
    proof = cli.add_mutually_exclusive_group()
    proof.add_argument('--trend', metavar='SHA256')
    proof.add_argument('--midpoint', metavar='SHA256')
    args = cli.parse_args(argv)
    field = panels.study(args.relay, stride=args.stride, sweep=args.sweep, sustain=args.sustain,
                         grow=args.grow, reach=args.reach, ascent=args.ascent, summit=args.summit,
                         traverse=args.traverse, advance=args.advance, voyage=args.voyage)
    if args.midpoint is not None:
        return midpoint(field, args.through, args.midpoint)
    return trend(field, args.through, args.trend) if args.trend is not None else report(field, args.through)


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
