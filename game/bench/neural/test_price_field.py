import unittest

from price_field import FIELD, nominal, report


def attack(credits=2, server='remote1', **changes):
    before = dict(turn=3, move='run', direct=server, server=server, clicks=2, credits=credits,
                  ice=1, rezzed=[dict(id='palisade', strength=4)], advancement=1,
                  programs=[dict(id='cleaver', strength=3)])
    before.update(changes)
    return dict(kind='basic', server=server, turn=before['turn'], before=before,
                success=False, accesses=0, steals=0)


def field(**ledgers):
    rows = []
    for opponent in FIELD:
        ledger = ledgers.get(opponent, [])
        rows.append(dict(index=0, opponent=opponent, corp='corpID', runner='runnerID',
                         lists=['a'*16, 'b'*16], schedule=['dev-corp-1-a', 'dev-runner-1-a'],
                         event=None, baseline=dict(winner='corp', ledger=ledger, runs=len(ledger)),
                         swap=dict(winner='runner', ledger=[attack()])))
    return dict(data=rows, summary=dict(deals=1),
                config=dict(pool='dev', eventProbe=True, runAudit=True, maxSteps=3000, seed='fixture'))


class PriceFieldTest(unittest.TestCase):
    def test_all_eight_pairs_upfront_visible_strength_and_minimum(self):
        for guard, strength, prices in [
                ('palisade', 4, [('marjanah', 1, 5), ('cleaver', 3, 3), ('makler', 2, 4)]),
                ('ping', 1, [('marjanah', 1, 2), ('cleaver', 3, 1), ('makler', 2, 2)]),
                ('flyswatter', 0, [('buzzsaw', 3, 1), ('cats_cradle', 1, 1)])]:
            ice = dict(id=guard, strength=strength)
            for name, power, expected in prices:
                self.assertEqual(nominal(ice, [dict(id=name, strength=power)], False), expected)
        # A boosted guard costs two extra credits, even for a one-point gap.
        self.assertEqual(nominal(dict(id='palisade', strength=5), [dict(id='makler', strength=2)], False), 6)
        options = [dict(id='makler', strength=2), dict(id='cleaver', strength=3)] * 2
        exact = report(field(past=[attack(3, programs=options)]))['groups']['transfer']['exercised']
        self.assertEqual(exact['attacks'], 1)
        self.assertEqual(exact['by_budget']['exact']['attacks'], 1)

    def test_prior_success_not_current_run_and_reset_at_turn(self):
        def marjanah(turn):
            return attack(4, turn=turn, programs=[dict(id='marjanah', strength=1)])
        first = dict(marjanah(3), success=True)
        redirected = dict(marjanah(4), success=True, kind='event', finalServer='hq')
        runs = [first, marjanah(3), marjanah(4), redirected, marjanah(4)]
        buckets = report(field(hard=runs))['groups']['hard']['exercised']['by_budget']
        self.assertEqual(buckets['short']['attacks'], 2)
        self.assertEqual(buckets['exact']['attacks'], 2)

    def test_full_natural_denominator_distinct_lost_games_and_caps(self):
        runs = [attack(0), attack(2), attack(2), dict(attack(4), success=True, accesses=2, steals=1), attack(5)]
        data = field(medium=runs, past=[attack(3)], hard=[attack(2)])
        data['data'][1]['baseline'].update(winner=None, steps=3000, step_cap=3000)
        data['data'][2]['baseline']['winner'] = 'runner'
        groups = report(data)['groups']
        primary = groups['medium_guarded']
        self.assertEqual((primary['games'], primary['losses'], primary['caps'], primary['runs']), (2, 1, 1, 5))
        trace = groups['transfer']['exercised_advanced_remote']
        self.assertEqual((trace['attacks'], trace['games'], trace['losses'], trace['deals']), (6, 2, 1, 1))
        self.assertEqual((trace['accessed'], trace['stole']), (1, 1))
        self.assertEqual({k: v['attacks'] for k, v in trace['by_budget'].items()},
                         dict(below_short=1, short=2, exact=1, spare=1, above_spare=1))
        self.assertEqual(trace['by_budget']['short']['losses'], 1)
        self.assertEqual(groups['hard']['exercised']['attacks'], 1)

    def test_one_guard_installed_and_advanced_are_separate_filters(self):
        runs = [attack(clicks=1), attack(ice=2), attack(rezzed=[]),
                attack(programs=[dict(id='cleaver')]),  # hosted, held
                attack(programs=[dict(id='audrey_v2', strength=0)]),  # installed but outside probe
                attack(programs=[dict(id='buzzsaw', strength=3)]),  # wrong type
                attack(advancement=0), attack(server='hq'), dict(attack(), kind='event')]
        group = report(field(medium=runs))['groups']['medium_guarded']
        self.assertEqual(group['basic_2plus']['attacks'], 7)
        self.assertEqual(group['one_rezzed_breaker']['attacks'], 4)
        self.assertEqual(group['advanced_remote']['attacks'], 2)
        self.assertEqual(group['exercised']['attacks'], 2)
        self.assertEqual(group['exercised_advanced_remote']['attacks'], 0)

    def test_reject_missing_duplicate_unmatched_and_truncated(self):
        for change in ('missing', 'duplicate', 'lineup', 'ledger', 'snapshot'):
            with self.subTest(change=change), self.assertRaises(ValueError):
                data = field(hard=[attack()])
                rows = data['data']
                if change == 'missing':
                    rows.pop()
                elif change == 'duplicate':
                    rows.append(rows[0])
                elif change == 'lineup':
                    rows[-1]['runner'] = 'different'
                elif change == 'ledger':
                    rows[-1]['baseline']['ledger'].clear()
                else:
                    rows[-1]['baseline']['ledger'][0]['before']['direct'] = 'hq'
                report(data)
