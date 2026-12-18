"""Synthetic results exercise the promotion criteria without playing confirmation games."""
from functools import cache
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scorecard import evaluate, FINAL, ROTATION, TRANSFER
from curve import compare_panels
from controls import control_checksum


@cache
def confirmation_schedule():
    # Read only the declared deck pairs. Use the same list key format as sim.ts.
    script = """
        import { createHash } from 'node:crypto'
        import { matchups } from './decks.ts'
        const key = d => createHash('sha256').update(JSON.stringify([d.identity, Object.entries(d.cards).sort()]))
          .digest('hex').slice(0, 16)
        const pairs = Array.from({length: 24}, (_, i) => matchups('confirm', i)).flat()
        console.log(JSON.stringify(pairs.map(([c, r]) => ({
          corp: c.identity, runner: r.identity, schedule: [c.name, r.name], lists: [key(c), key(r)]
        }))))
    """
    return json.loads(subprocess.check_output(
        ['node', '--experimental-strip-types', '--input-type=module', '--eval', script],
        cwd=Path(__file__).resolve().parent))


def fixtures(n, opponents=('hard',), pool='dev', transfer_loss=False, start=0, cached=False):
    rows = _fixtures(n, opponents, pool, transfer_loss, start)
    if pool != 'confirm' and not cached:
        # Original development panels predate verifiable control exports.
        yield from rows
        return
    panels = {opponent: [] for opponent in opponents}
    for row in rows:
        rival = next((p for p in (row['corp'], row['runner']) if p not in ('hard', 'net')), 'hard')
        row['outcome'].update(i=len(panels[rival]), steps=100, reason='points')
        panels[rival].append(row)
    for opponent, panel in panels.items():
        key = hashlib.sha256(opponent.encode()).hexdigest()
        reference = control_checksum(key, [r for r in panel if 'net' not in (r['corp'], r['runner'])])
        for row in panel:
            yield dict(row, split_controls=True, control_key=key, control_reference=reference)


def _fixtures(n, opponents, pool, transfer_loss, start):
    shared = dict(seed=7, pool=pool, sample=True, manual=False, version=2, search=0,
                  reference='1'*64, checkpoint='2'*64, deals='example')
    for index in range(start, start + n):
        if pool == 'confirm':
            board = confirmation_schedule()[index % ROTATION]
        else:
            c, r = index % 24, (index % 24 + index // 24) % 24
            board = dict(corp=f'c{c%12}', runner=f'r{r%12}', lists=[f'{c:016x}', f'{24+r:016x}'],
                         schedule=[f'{pool}-corp-{1+c%12}-{"ab"[c//12]}',
                                   f'{pool}-runner-{1+r%12}-{"ab"[r//12]}'])
        for opponent in opponents:
            def game(corp, runner, winner):
                return dict(shared, index=index, corp=corp, runner=runner,
                            past='3'*64 if opponent == 'past' else None,
                            outcome=dict(board, winner=winner))
            control = 'corp' if index % 2 else 'runner'
            yield game('hard', opponent, control)
            if opponent != 'hard':
                yield game(opponent, 'hard', control)
            period = 4 if pool == 'confirm' and opponent == 'hard' else 3
            won = index % period != 0 and not (transfer_loss and opponent in TRANSFER)
            yield game('net', opponent, 'corp' if won else 'runner')
            yield game(opponent, 'net', 'runner' if won else 'corp')


class ScoreTest(unittest.TestCase):
    def test_compact_diagnostic_keeps_full_past_and_the_control_reference(self):
        rows = [dict(r, manual=True, binary=True) for r in fixtures(3, FINAL, cached=True)]
        original = evaluate(rows)
        self.assertNotIn('profiles', original['settings'])
        for version in range(2, 9):
            for suffix in ('', '-pass'):
                profiles = {'net': f'manual-compact-{version}{suffix}'}
                diagnostic = evaluate(dict(r, profiles=profiles) for r in rows)
                self.assertEqual(diagnostic['verdict'], 'diagnostic')
                self.assertEqual(diagnostic['settings'], dict(original['settings'], profiles=profiles))
                self.assertEqual(diagnostic['seats'], original['seats'])

    def test_pass_facts_require_one_matched_development_treatment(self):
        rows = [dict(r, manual=True, profiles={'net': 'manual-compact-8-pass'})
                for r in fixtures(2, FINAL, cached=True)]
        observed = [dict(row, pass_facts=True) for row in rows]
        self.assertIs(evaluate(observed)['settings']['pass_facts'], True)
        with self.assertRaises(ValueError):
            evaluate([*observed[:-1], rows[-1]])
        for profiles in (None, {'net': 'manual-compact-8'}, {'net': 'manual-compact-6-pass'}):
            with self.assertRaises(ValueError):
                evaluate(dict(row, profiles=profiles) for row in observed)

    def test_compact_cannot_enter_confirmation_or_mix_encoders_within_a_panel(self):
        rows = [dict(r, manual=True, profiles={'net': 'manual-compact-3'})
                for r in fixtures(2, FINAL, cached=True)]
        with self.assertRaisesRegex(ValueError, 'development'):
            evaluate(rows, final=True)
        for flags in (dict(pool='confirm'), dict(version=1), dict(profiles={}), dict(profiles=None),
                      dict(profiles={'net': 'manual-compact-1'}), dict(profiles={'net': 'manual-compact-2-passx'}),
                      dict(profiles={'net': 'manual-compact-3', 'past': 'manual-compact-2'}),
                      dict(manual=False), dict(selective=True), dict(routes=True), dict(search=3),
                      dict(refinement={'count': 2}), dict(split_controls=False), dict(control_key=None)):
            with self.subTest(flags=flags), self.assertRaises(ValueError):
                evaluate(dict(row, **flags) for row in rows)
        for i in (0, 2, -1):
            mixed = list(rows)
            mixed[i] = dict(rows[i], profiles={'net': 'manual-compact-2'})
            with self.assertRaisesRegex(ValueError, 'profiles'):
                evaluate(mixed)
            del mixed[i]['profiles']
            with self.assertRaisesRegex(ValueError, 'profiles'):
                evaluate(mixed)

    def test_compare_explicit_pass_facts_on_the_same_checkpoint_only(self):
        with tempfile.TemporaryDirectory() as temp:
            base, observed = Path(temp, 'base'), Path(temp, 'observed')
            for folder in (base, observed):
                folder.mkdir()
                for rival in FINAL:
                    with (folder / (rival + '.jsonl')).open('w') as out:
                        for row in fixtures(3, (rival,), cached=True):
                            row.update(manual=True, profiles={'net': 'manual-compact-8-pass'})
                            if folder == observed:
                                row['pass_facts'] = True
                            print(json.dumps(row), file=out)
            result = compare_panels(observed, base)
            self.assertEqual(result['treatment'], 'pass_facts')
            self.assertFalse(result['before'])
            self.assertTrue(result['after'])
            for path in observed.glob('*.jsonl'):
                rows = [dict(json.loads(line), checkpoint='9'*64) for line in path.read_text().splitlines()]
                path.write_text(''.join(json.dumps(row)+'\n' for row in rows))
            with self.assertRaisesRegex(ValueError, 'Vary only'):
                compare_panels(observed, base)

    def test_pairing_rejects_legacy_vs_compact_in_both_directions(self):
        with tempfile.TemporaryDirectory() as temp:
            base, compact = Path(temp, 'base'), Path(temp, 'compact')
            for folder in (base, compact):
                folder.mkdir()
                for rival in FINAL:
                    with (folder / (rival + '.jsonl')).open('w') as out:
                        for row in fixtures(3, (rival,), cached=True):
                            row['manual'] = True
                            if folder == compact:
                                row.update(profiles={'net': 'manual-compact-3-pass'}, checkpoint='9'*64)
                            print(json.dumps(row), file=out)
            for current, earlier in ((base, compact), (compact, base)):
                with self.assertRaisesRegex(ValueError, 'Vary only'):
                    compare_panels(current, earlier)

    def test_capped_challenger_stays_in_development_denominator_only(self):
        rows = list(fixtures(144))
        def cap(row):
            del row['outcome']['winner']
            row['outcome'].update(steps=3000, step_cap=3000, turns=163)
        cap(rows[4])
        report = evaluate(rows, games=144)
        hard = report['seats']['corp']['by_opponent']['hard']
        self.assertEqual((hard['wins'], hard['games']), (95, 144))
        self.assertEqual(report['capped_nonwins'], [dict(index=1, corp='net', runner='hard', turns=163)])
        for final, target in [(True, 4), (False, 0)]:
            bad = list(fixtures(144, pool='confirm' if final else 'dev'))
            bad[target]['outcome'].pop('reason', None)
            cap(bad[target])
            with self.assertRaisesRegex(ValueError, 'Stalled'):
                evaluate(bad, games=144, final=final)
        manual = [dict(r, manual=True, max_steps=6000) for r in rows]
        with self.assertRaisesRegex(ValueError, 'Stalled'):
            evaluate(manual, games=144)
        manual[4]['outcome'] = dict(manual[4]['outcome'], steps=6000, step_cap=6000)
        self.assertEqual(evaluate(manual, games=144)['capped_nonwins'], report['capped_nonwins'])
        for r in manual:
            r['manual'] = False
        with self.assertRaisesRegex(ValueError, 'Stalled'):
            evaluate(manual, games=144)
        cap(rows[7])
        with self.assertRaisesRegex(ValueError, '0.5%'):
            evaluate(rows, games=144)

    def test_pairing_panels_requires_matching_controls_and_one_treatment(self):
        with tempfile.TemporaryDirectory() as folder:
            def write(name, temperature, checkpoint='2'*64, flip=False, change_ref=False):
                path = Path(folder, name)
                path.mkdir()
                for i, rival in enumerate(FINAL):
                    with (path / (rival + '.jsonl')).open('w') as f:
                        for row in fixtures(3, (rival,)):
                            row.update(temperature=temperature, checkpoint=checkpoint,
                                       control_reference=str(i + 1 + change_ref)*64)
                            if flip and row['corp'] == 'past' and row['runner'] == 'hard':
                                winner = row['outcome']['winner']
                                row['outcome']['winner'] = 'corp' if winner == 'runner' else 'runner'
                            print(json.dumps(row), file=f)
                return path

            original = write('base', 1.)
            cooled = write('cooled', .6)
            comparison = compare_panels(cooled, original)
            self.assertEqual(comparison['treatment'], 'temperature')
            self.assertTrue(all(row['delta'] == 0. for row in comparison['rows']))
            for bad in [write('drift', .6, flip=True), write('cache', .6, change_ref=True),
                        write('both', .6, checkpoint='5'*64)]:
                with self.assertRaises(ValueError):
                    compare_panels(bad, original)

    def test_controls_and_uncertainty_share_one_deal(self):
        # Four identical opponent effects must not divide the standard
        # error by two just because an opening was repeated four times.
        report = evaluate(fixtures(12, FINAL), games=12, details=True)
        corp = report['seats']['corp']
        hard = corp['by_opponent']['hard']
        self.assertEqual(report['verdict'], 'diagnostic')
        self.assertEqual(hard['wins'], 8)
        self.assertEqual(hard['hard_wins'], 6)
        self.assertAlmostEqual(hard['wilson95'][0], .39062, places=4)
        self.assertEqual(hard['paired95'], corp['equal_mix']['paired95'])
        self.assertAlmostEqual(hard['delta'], 1/6)
        self.assertEqual(corp['transfer']['games'], 36)
        self.assertEqual(len(corp['own_lists']), 12)
        self.assertEqual(len(corp['opposing_families']), 12)
        self.assertIsNone(corp['own_identities']['c0']['hard']['paired95'])

    def test_family_weighting_is_independent_of_repetition(self):
        # Deals 0 and 12 exercise the same family pair. Only it wins.
        rows = list(fixtures(13))
        for row in rows:
            if row['corp'] == 'net':
                row['outcome']['winner'] = 'corp' if row['index'] % 12 == 0 else 'runner'
        result = evaluate(rows)['seats']['corp']['by_opponent']['hard']
        self.assertAlmostEqual(result['rate'], 1/12)
        self.assertAlmostEqual(result['raw_rate'], 2/13)

    def test_reject_mixed_or_incomplete_comparisons(self):
        rows = list(fixtures(3, ('hard', 'past')))
        for field, replacement in [('seed', 42), ('deals', 'other'), ('version', 1), ('search', 3),
                                   ('reference', '4'*64), ('checkpoint', '4'*64), ('past', '4'*64),
                                   ('selective', True), ('routes', True), ('temperature', .6),
                                   ('headless', True), ('binary', True), ('groups', 2), ('runtime', 'bun'),
                                   ('control_reference', 'a'*64), ('deterministic', True)]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                evaluate(rows[:-1] + [dict(rows[-1], **{field: replacement})])
        with self.assertRaisesRegex(ValueError, 'Stalled'):
            evaluate(rows[:-1] + [dict(rows[-1], outcome={})])
        with self.assertRaisesRegex(ValueError, 'Duplicate'):
            evaluate(rows + [rows[0]])
        with self.assertRaisesRegex(ValueError, 'Unmatched comparisons'):
            evaluate(rows[1:])
        with self.assertRaisesRegex(ValueError, 'Missing'):
            evaluate(rows, games=4)
        with self.assertRaisesRegex(ValueError, 'Unmatched decks'):
            evaluate(rows[:-1] + [dict(rows[-1], outcome=rows[0]['outcome'])])

    def test_final_needs_a_complete_matrix_and_transfer_on_both_sides(self):
        with self.assertRaises(ValueError):
            evaluate(fixtures(24, FINAL, 'confirm'), games=24, final=True)
        with self.assertRaises(ValueError):
            evaluate(fixtures(12, FINAL, 'dev'), games=12, final=True)
        passed = evaluate(fixtures(ROTATION, FINAL, 'confirm', start=17), start=17, games=ROTATION, final=True)
        self.assertEqual(passed['verdict'], 'pass')
        self.assertEqual(passed['seats']['corp']['transfer']['family_pairs'], 144)
        failed = evaluate(fixtures(ROTATION, FINAL, 'confirm', transfer_loss=True), games=ROTATION, final=True)
        self.assertEqual(failed['verdict'], 'fail')
        self.assertFalse(failed['seats']['runner']['checks']['transfer_paired_lower_above_minus_5pp'])

    def test_final_hard_rate_requires_404_of_576_wins_in_each_seat(self):
        rows = list(fixtures(576, FINAL, 'confirm'))
        check = 'hard_rate_at_least_70'
        for corp, runner, failing in [(403, 540, 'corp'), (540, 403, 'runner'), (404, 404, None)]:
            with self.subTest(corp=corp, runner=runner):
                # A strong opposite seat always puts the pooled result over 70%.
                self.assertGreater((corp + runner) / (2 * 576), .70)
                for row in rows:
                    if (row['corp'], row['runner']) == ('net', 'hard'):
                        row['outcome']['winner'] = 'corp' if row['index'] < corp else 'runner'
                    elif (row['corp'], row['runner']) == ('hard', 'net'):
                        row['outcome']['winner'] = 'runner' if row['index'] < runner else 'corp'
                report = evaluate(rows, games=576, final=True)
                self.assertEqual(report['verdict'], 'fail' if failing else 'pass')
                for side, wins in [('corp', corp), ('runner', runner)]:
                    seat = report['seats'][side]
                    self.assertEqual(seat['by_opponent']['hard']['wins'], wins)
                    self.assertIs(seat['checks'][check], side != failing)
                    self.assertTrue(all(v for k, v in seat['checks'].items() if k != check))

    def test_final_requires_verifiable_controls_and_rechecks_exported_content(self):
        rows = list(fixtures(ROTATION, FINAL, 'confirm'))
        # The same panel remains verifiable if its files or lines are read out of order.
        self.assertEqual(evaluate(reversed(rows), games=ROTATION, final=True)['verdict'], 'pass')
        for field in ('control_key', 'control_reference', 'split_controls'):
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, 'control reference'):
                evaluate(({k: v for k, v in r.items() if k != field} for r in rows), games=ROTATION, final=True)
        for pilots in (('hard', 'hard'), ('hard', 'past'), ('past', 'hard')):
            row = next(r for r in rows if (r['corp'], r['runner']) == pilots)
            original = row['outcome']
            for field, value in [('winner', 'corp'), ('steps', 123), ('reason', 'exhaustion')]:
                row['outcome'] = dict(original, **{field: value})
                with self.subTest(pilots=pilots, field=field), self.assertRaisesRegex(ValueError, 'Control results'):
                    evaluate(rows, games=ROTATION, final=True)
            row['outcome'] = original

    def test_final_rejects_consistent_substitutions_and_reassigned_deals(self):
        # Preserve all pairs and controls. Even a substitution shared by
        # every pilot in the full matrix must invalidate the confirmation.
        for field in ('lists', 'schedule', 'corp', 'index'):
            rows = list(fixtures(ROTATION, FINAL, 'confirm'))
            for row in rows:
                out = row['outcome']
                name, other = out['schedule']
                if field == 'index':
                    row['index'] = (row['index'] + 1) % ROTATION
                elif field == 'schedule' and name in ('confirm-corp-1-a', 'confirm-corp-1-b'):
                    out['schedule'] = [name[:-1] + ('b' if name.endswith('a') else 'a'), other]
                elif name == 'confirm-corp-1-a' and field == 'lists':
                    out['lists'] = ['e'*16, out['lists'][1]]
                elif name == 'confirm-corp-1-a' and field == 'corp':
                    out['corp'] = 'another_identity'
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, 'confirmation lineup'):
                evaluate(rows, games=ROTATION, final=True)

    def test_hybrid_confirmation_keeps_hard_controls_and_frozen_past(self):
        rows = list(fixtures(ROTATION, FINAL, 'confirm'))
        for row in rows:
            row['search'] = 4
            if 'net' in (row['corp'], row['runner']):
                row['outcome']['planning'] = {'searched': 1}
        self.assertEqual(evaluate(rows, games=ROTATION, final=True)['verdict'], 'pass')
        control = next(r for r in rows if (r['corp'], r['runner']) == ('hard', 'past'))
        control['outcome']['planning'] = {'searched': 1}
        with self.assertRaisesRegex(ValueError, 'challenger search'):
            evaluate(rows, games=ROTATION, final=True)
        del control['outcome']['planning']
        control['corp'] = 'guarded'
        with self.assertRaisesRegex(ValueError, 'baseline hard'):
            evaluate(rows, games=ROTATION, final=True)


if __name__ == '__main__':
    unittest.main()
