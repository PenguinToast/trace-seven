"""Check matched evaluation logs and score a single frozen challenger against Hard."""
import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass, field
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import NormalDist
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import control_checksum, ensemble_identity, validate_profiles


SIDES = ('corp', 'runner')
TRANSFER = ('medium', 'guarded', 'past')
FINAL = ('hard', *TRANSFER)
ROTATION = 24 * 24
# Pin the predeclared confirm schedule independently of the generator.
# Compact JSON in deal order, each entry [labels, identities, list hashes].
CONFIRM_SHA256 = 'e912d7064f685694cba58da45b2b731a491a472862671c77eb207d1fa6f5e179'
Z = NormalDist().inv_cdf(.975)
SETTINGS = ('checkpoint', 'reference', 'version', 'search', 'pool', 'deals', 'seed', 'sample', 'manual')
LINK_TREATMENTS = ('runner_destinations', 'current_links')


@dataclass
class Deal:
    identities: tuple
    lists: tuple
    labels: tuple
    winners: dict = field(default_factory=dict)
    capped: dict = field(default_factory=dict)

    @property
    def families(self):
        return tuple(name.rsplit('-', 1)[0] for name in self.labels) or self.identities


def digest(value, size=64):
    return isinstance(value, str) and re.fullmatch(f'[a-f0-9]{{{size}}}', value)


def validate_links(profiles, options):
    """Additional restrictions beyond the cached, manual compact development protocol."""
    if (sum(options.get(k) is True for k in LINK_TREATMENTS) != 1
            or profiles not in ({'net': 'manual-compact-8'}, {'net': 'manual-compact-8-pass'})
            or any(options.get(k) for k in ('pass_facts', 'run_audit', 'ensemble', 'generator'))):
        raise ValueError('Use one of --runner-destinations or --current-links on an isolated compact 8 or 8-pass challenger')


def load(rows, start, games, final):
    """One seed prefix and index define a cluster shared by every player and seat."""
    settings, deals, list_ids, labels = {}, {}, {}, {}
    controls, keys, baselines = {}, {}, defaultdict(list)
    opponents, past = set(), None
    ensemble = None
    for row in rows:
        if not settings:
            ensemble = row.get('ensemble')
        if row.get('ensemble') != ensemble:
            raise ValueError('Mixed ensemble settings')
        if 'ensemble' in row:
            if (final or row.get('pool') != 'dev' or row.get('search') or row.get('refinement')
                    or 'profiles' in row or row.get('sample') is not True
                    or not isinstance(ensemble, dict) or not isinstance(ensemble.get('members'), list)
                    or len(ensemble['members']) != 2):
                raise ValueError('Invalid development ensemble')
            expected = ensemble_identity(ensemble.get('method'), *ensemble['members'], row.get('past'))
            if ensemble != expected['ensemble'] or row['checkpoint'] != expected['checkpoint']:
                raise ValueError('Inconsistent ensemble identity')
        current = dict({key: row[key] for key in SETTINGS}, selective=row.get('selective', False),
                       refinement=row.get('refinement'), max_steps=row.get('max_steps', 3000),
                       routes=row.get('routes', False), runtime=row.get('runtime', 'node'),
                       groups=row.get('groups', 1), binary=row.get('binary', False),
                       temperature=row.get('temperature', 1.),
                       deterministic=row.get('deterministic', False),
                       workers=row.get('workers'), parallel=row.get('parallel'),
                       split_controls=row.get('split_controls', False), headless=row.get('headless', False))
        if 'run_audit' in row or 'runAudit' in row['outcome']:
            audit = row['outcome'].get('runAudit')
            if (final or current['pool'] != 'dev' or current['search'] or current['refinement']
                    or not current['split_controls'] or row.get('run_audit') is not True
                    or not isinstance(audit, dict) or not isinstance(audit.get('runs'), list)
                    or not isinstance(audit.get('opportunities'), list)):
                raise ValueError('Invalid development run audit')
            current['run_audit'] = True
        compact = 'profiles' in row
        if compact:
            if final:
                raise ValueError('Compact evaluation is development-only')
            current['profiles'] = row['profiles']
            validate_profiles(current)
        if 'pass_facts' in row:
            if row['pass_facts'] is not True or current.get('profiles') != {'net': 'manual-compact-8-pass'}:
                raise ValueError('Expected compact 8-pass development diagnostics')
            current['pass_facts'] = True
        for key in LINK_TREATMENTS:
            if key in row:
                if row[key] is not True:
                    raise ValueError('Invalid link treatment setting')
                validate_links(current.get('profiles'), row)
                current[key] = True
        if not settings:
            settings = current
            if not digest(current['checkpoint']) or not digest(current['reference']):
                raise ValueError('Expected checkpoint and reference SHA-256 digests')
            if (not isinstance(current['pool'], str) or not isinstance(current['deals'], str)
                    or type(current['seed']) is not int or type(current['version']) is not int
                    or type(current['sample']) is not bool or type(current['manual']) is not bool
                    or type(current['selective']) is not bool or type(current['routes']) is not bool):
                raise ValueError('Invalid evaluation settings')
            if type(current['max_steps']) is not int or current['max_steps'] <= 0:
                raise ValueError('Invalid step budget')
            if type(current['search']) is not int or current['search'] < 0:
                raise ValueError('Invalid search budget')
            ref = current['refinement']
            if ref is not None and (final or current['pool'] != 'dev' or current['search'] or current['binary']
                    or not current['split_controls'] or not isinstance(ref, dict)
                    or set(ref) != {'count', 'limit', 'proposals', 'generator'}
                    or any(type(ref[k]) is not int or ref[k] <= 0 for k in ('count', 'limit', 'proposals'))
                    or ref['count'] > ref['proposals'] or (ref['generator'] is not None and not digest(ref['generator']))):
                raise ValueError('Invalid frozen-policy refinement')
            t = current['temperature']
            if type(t) not in (float, int) or not math.isfinite(t) or t <= 0 or (t != 1. and not current['sample']):
                raise ValueError('Invalid challenger temperature')
        elif current != settings:
            changed = sorted(k for k in current.keys() | settings.keys() if settings.get(k) != current.get(k))
            raise ValueError('Mixed settings: ' + ', '.join(changed))
        i = row['index']
        if type(i) is not int or i < 0:
            raise ValueError('Expected a nonnegative deal index')
        pilots = row['corp'], row['runner']
        if 'net' not in pilots and 'hard' not in pilots:
            raise ValueError('Expected --baseline hard for every opponent')
        rival = next((p for p in pilots if p not in ('hard', 'net')), 'hard')
        reference = row.get('control_reference')
        key = row.get('control_key')
        # Historical development logs may only have the reference. A final
        # verdict requires a key so the exported games can be checked again.
        if (reference is not None and not digest(reference)) or (
                (key is not None or final or compact or ensemble is not None) and
                (not digest(key) or not reference or current['split_controls'] is not True)):
            raise ValueError('Invalid control reference')
        if controls.setdefault(rival, reference) != reference or keys.setdefault(rival, key) != key:
            raise ValueError('Mixed control references')
        if key and 'net' not in pilots:
            baselines[rival].append(row)
        if row.get('past') is not None or 'past' in pilots:
            if not digest(row.get('past')) or row['past'] == current['checkpoint']:
                raise ValueError('Expected a distinct frozen past checkpoint')
            if past and past != row['past']:
                raise ValueError('Mixed past checkpoints')
            past = row['past']
        if 'net' in pilots:
            opponents.add(pilots[1 - pilots.index('net')])
        result = row['outcome']
        # Retain every deal. A live development challenger can exhaust its
        # budget without winning. Never infer a result from a missing winner
        # alone or extend this allowance to controls or confirmation.
        cap = result.get('step_cap')
        capped = (not final and current['pool'] == 'dev' and 'net' in pilots
                  and 'winner' not in result and 'reason' not in result
                  and type(cap) is int and cap == current['max_steps'] and result.get('steps') == cap
                  and (cap == 3000 or (cap == 6000 and current['manual']))
                  and type(result.get('turns')) is int and result['turns'] > 0)
        if not capped and (result.get('winner') not in SIDES or 'step_cap' in result):
            raise ValueError(f'Stalled or incomplete game at deal {i} {pilots}')
        # Search is a challenger setting even on control rows in the same
        # file. Only games with the challenger may report planning activity.
        if (final or compact) and ('planning' in result) != (current['search'] > 0 and 'net' in pilots):
            raise ValueError(f'Inconsistent challenger search at deal {i} {pilots}')
        if ('refinement' in result) != (current['refinement'] is not None and 'net' in pilots):
            raise ValueError(f'Inconsistent refinement at deal {i} {pilots}')
        ids = result['corp'], result['runner']
        if not all(isinstance(card, str) and card for card in ids):
            raise ValueError(f'Missing identity at deal {i}')
        hashes = tuple(result['lists'])
        if len(hashes) != 2 or not all(digest(value, 16) for value in hashes):
            raise ValueError(f'Invalid list identifiers at deal {i}')
        schedule = tuple(result.get('schedule', ()))
        pool = settings['pool']
        if pool in ('dev', 'confirm'):
            if len(schedule) != 2 or any(not re.fullmatch(f'{pool}-{s}-([1-9]|1[0-2])-[ab]', name)
                                         for s, name in zip(SIDES, schedule)):
                raise ValueError(f'Missing or invalid family labels at deal {i}')
        elif schedule:
            raise ValueError('Unexpected family labels outside dev or confirm')
        for side, card, key in zip(SIDES, ids, hashes):
            if list_ids.setdefault(key, (side, card)) != (side, card):
                raise ValueError(f'Inconsistent identity for list {key}')
        for name, key in zip(schedule, hashes):
            if labels.setdefault(name, key) != key:
                raise ValueError(f'Multiple lists for {name}')
        if i not in deals:
            deals[i] = Deal(ids, hashes, schedule)
        deal = deals[i]
        if (deal.identities, deal.lists, deal.labels) != (ids, hashes, schedule):
            raise ValueError(f'Unmatched decks at deal {i}')
        if pilots in deal.winners:
            raise ValueError(f'Duplicate game at deal {i} {pilots}')
        deal.winners[pilots] = result.get('winner')
        if capped:
            deal.capped[pilots] = result['turns']

    if not deals or not opponents or not opponents <= set(FINAL + ('easy',)):
        raise ValueError('Expected neural evaluations against supported opponents')
    if len(set(labels.values())) != len(labels):
        raise ValueError('Same list under different family labels')
    if start < 0 or min(deals) != start or max(deals) != start + len(deals) - 1 or (
            games is not None and games != len(deals)):
        raise ValueError('Missing or unexpected deal indices')
    # Hard vs Hard is a single shared control. All other opponents need a
    # separate control for each seat. Set equality catches unmatched extras.
    required = {pair for opponent in opponents for pilot in ('net', 'hard')
                for pair in ((pilot, opponent), (opponent, pilot))}
    for i, deal in deals.items():
        if set(deal.winners) != required:
            raise ValueError(f'Unmatched comparisons at deal {i}. Use --baseline hard for every opponent')
    ordered = [deals[i] for i in sorted(deals)]
    if sum(len(d.capped) for d in ordered) > .005 * 2 * len(opponents) * len(ordered):
        raise ValueError('More than 0.5% of live development games reached the step cap')
    if final:
        if settings['pool'] != 'confirm' or opponents != set(FINAL):
            raise ValueError('Final confirmation requires confirm vs hard, medium, guarded and past')
        if not games or games % ROTATION:
            raise ValueError('Specify --games in complete 576-deal rotations for final confirmation')
        for offset in range(0, games, ROTATION):
            block = ordered[offset:offset + ROTATION]
            if len(labels) != 48 or len({d.lists for d in block}) != ROTATION:
                raise ValueError('Each rotation must cover the full 24 by 24 matrix exactly once')
            # A nonzero --start can wrap across two rotations. Bind each
            # deal to its original position even when a log is out of order.
            schedule = [None] * ROTATION
            for i, d in enumerate(block, start):
                schedule[i % ROTATION] = [d.labels, d.identities, d.lists]
            encoded = json.dumps(schedule, separators=(',', ':')).encode()
            if hashlib.sha256(encoded).hexdigest() != CONFIRM_SHA256:
                raise ValueError('Unexpected confirmation lineup or deal order')
    if (any(controls.values()) and not all(controls.values())) or (any(keys.values()) and not all(keys.values())):
        raise ValueError('Missing control references')
    for rival, key in keys.items():
        if key and control_checksum(key, baselines[rival]) != controls[rival]:
            raise ValueError(f'Control results do not match the reference for {rival}')
    return dict(settings, past=past, start=start, games=len(deals), controls=controls), ordered, sorted(opponents)


def wilson(wins, n):
    p = wins / n
    centre = p + Z**2 / (2*n)
    half = Z * math.sqrt((p * (1-p) + Z**2 / (4*n)) / n)
    return [max(0., (centre-half) / (1+Z**2/n)), min(1., (centre+half) / (1+Z**2/n))]


def paired(deals, side, opponents):
    # Collapse the repeated games for an opening before estimating uncertainty.
    # Assign equal weight to each represented family pair, then to each deal
    # within that pair. Complete confirmation rotations weight all deals equally.
    counts = Counter(d.families for d in deals)
    n, m = len(deals), len(opponents)
    weights = [1 / (len(counts) * counts[d.families]) for d in deals]

    def scores(pilot):
        pairs = [(pilot, opp) if side == 'corp' else (opp, pilot) for opp in opponents]
        return [sum(d.winners[key] == side for key in pairs) for d in deals]

    def balanced(results):
        return math.fsum(w * score for w, score in zip(weights, results)) / m

    wins, controls = scores('net'), scores('hard')
    changes = [a-b for a, b in zip(wins, controls)]
    delta = balanced(changes)
    interval = None
    if n > 1:
        # Cluster-robust variance with a finite-sample correction. On a
        # balanced schedule this is the paired sample variance divided by n.
        variance = n / (n-1) * math.fsum((w * (d/m - delta))**2 for w, d in zip(weights, changes))
        half = Z * math.sqrt(variance)
        interval = [max(-1., delta-half), min(1., delta+half)]
    result = dict(deals=n, games=n*m, family_pairs=len(counts), wins=sum(wins), hard_wins=sum(controls),
                  rate=balanced(wins), hard_rate=balanced(controls), delta=delta, paired95=interval)
    if m == 1:
        # Raw proportions only. Games against different opponents on the
        # same opening are not independent Bernoulli observations.
        result.update(raw_rate=sum(wins)/n, wilson95=wilson(sum(wins), n),
                      gains=changes.count(1), losses=changes.count(-1))
    return result


def evaluate(rows, start=0, games=None, final=False, details=False):
    settings, deals, opponents = load(rows, start, games, final)
    report = dict(settings=settings, opponents=opponents,
                  families='schedule' if deals[0].labels else 'identity', seats={})
    capped = [dict(index=i, corp=c, runner=r, turns=n) for i, d in enumerate(deals, start)
              for (c, r), n in d.capped.items()]
    if capped:
        report['capped_nonwins'] = capped
    for j, side in enumerate(SIDES):
        def summarize(group):
            return {opp: paired(group, side, [opp]) for opp in opponents}

        result = dict(by_opponent=summarize(deals), equal_mix=paired(deals, side, opponents))
        if set(TRANSFER) <= set(opponents):
            result['transfer'] = paired(deals, side, TRANSFER)
        if details:
            for position, prefix in [(j, 'own'), (1-j, 'opposing')]:
                for attr in ('families', 'identities', 'lists'):
                    groups = defaultdict(list)
                    for deal in deals:
                        groups[getattr(deal, attr)[position]].append(deal)
                    result[prefix + '_' + attr] = {name: summarize(group) for name, group in groups.items()}
        if final:
            hard = result['by_opponent']['hard']
            # Each full rotation represents every family pair equally.
            # Compare exact counts before rounding displayed percentages.
            result['checks'] = dict(hard_rate_at_least_70=10 * hard['wins'] >= 7 * hard['games'],
                                    hard_wilson_lower_above_50=hard['wilson95'][0] > .50,
                                    hard_paired_lower_positive=hard['paired95'][0] > 0,
                                    transfer_paired_lower_above_minus_5pp=result['transfer']['paired95'][0] > -.05)
        report['seats'][side] = result
    report['verdict'] = 'diagnostic'
    if final:
        passed = all(all(r['checks'].values()) for r in report['seats'].values())
        report['verdict'] = 'pass' if passed else 'fail'
    if details:
        report['lineup'] = {key: dict(seat=SIDES[j], identity=d.identities[j], family=d.families[j],
                                      label=d.labels[j] if d.labels else None)
                            for d in deals for j, key in enumerate(d.lists)}
    return report


def read_rows(paths):
    for path in paths:
        with path.open(encoding='utf8') as f:
            for line in f:
                yield json.loads(line)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('files', nargs='+', type=Path)
    parser.add_argument('--start', type=int, default=0)
    parser.add_argument('--games', type=int, help='expected deal count per opponent')
    parser.add_argument('--final', action='store_true', help='apply predeclared confirmation criteria')
    parser.add_argument('--details', type=Path, help='new JSON file with family, identity and list breakdowns')
    args = parser.parse_args()
    try:
        report = evaluate(read_rows(args.files), args.start, args.games, args.final, bool(args.details))
        if args.details:
            with args.details.open('x', encoding='utf8') as out:
                json.dump(report, out, indent=2, allow_nan=False)
                out.write('\n')
            del report['lineup']
            for result in report['seats'].values():
                for key in list(result):
                    if key.startswith(('own_', 'opposing_')):
                        del result[key]
        print(json.dumps(report, allow_nan=False))
        if report['verdict'] == 'fail':
            raise SystemExit(1)
    except (ValueError, TypeError, OSError, KeyError) as exc:
        parser.error(str(exc))
