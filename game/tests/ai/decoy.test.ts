import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { plausibleDecoy } from '../../ai/corp/decoy.ts'
import { reviewDecision } from '../../ai.ts'
import { corpInstall } from '../../ai/corp/install.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('A facedown defense can represent a score even when the real layer would allow a winning steal', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.credits = 12
  g.corp.clicks = 3
  g.runner.credits = 20
  g.runner.extraPoints = g.corp.extraPoints = 5
  put(g, 'cleaver')
  const open = rez(g, 'palisade', 'new')
  const hidden = put(g, 'palisade', 'new')
  const answer = add(g, 'enigma', 'deck')
  const prize = add(g, 'melies_city_luxury_line', 'deck')
  const card = add(g, 'cerebral_overwriter')
  g['lists'].corp = { hedge_fund: 8, palisade: 2, enigma: 1, melies_city_luxury_line: 1, cerebral_overwriter: 1 }
  const score = (room: string) => {
    g.check()
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    const x = context(v, 'hard', {}, { cleaver: 1, sure_gamble: 8 })
    return corpInstall(x, x.server(room)!, x.face(card.uid)!).score
  }
  assert.ok(score(open.server!) < 0)
  assert.ok(score(hidden.server!) > 0)
  play(g.install(answer, 'hq', Infinity))
  play(g.rez(answer, Infinity))
  assert.ok(score(hidden.server!) < 0)
  // The final draw makes staging behind a passable layer reasonable.
  for (const f of g.corp.deck.slice()) if (f !== prize) g.move(f, 'discard')
  assert.ok(score(open.server!) > 0)
  g.move(prize, 'discard')
  prize.faceup = true
  assert.ok(score(open.server!) < 0)
})

test('Only show the counters a real score could need before the Runner replies', () => {
  for (const target of ['elivagar_bifurcation', 'project_ingatan', 'offworld_office', 'melies_city_luxury_line']) {
    const g = fixture()
    g.goal = 7
    g.active = 'corp'
    g.corp.credits = 12
    g.runner.extraPoints = g.corp.extraPoints = 6
    const site = rez(g, 'palisade', 'new').server!
    const ambush = put(g, 'urtica_cipher', site)
    add(g, target, 'deck')
    g['lists'].corp = { hedge_fund: 8, palisade: 1, urtica_cipher: 1, [target]: 1 }
    for (const shown of [1, 2]) {
      g.corp.clicks = 3 - shown
      ambush.counters.advancement = shown - 1
      g.check()
      const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
      const x = context(v, 'hard', {}, { sure_gamble: 8 })
      assert.equal(plausibleDecoy(x, x.server(site)!, x.face(ambush.uid)!),
        target === 'melies_city_luxury_line' || target === 'offworld_office' && shown === 1, target)
    }
  }
})

test('An ambush can look like income, until a counter rules out the remaining asset', () => {
  for (const [trap, cover] of [
    ['urtica_cipher', 'nico_campaign'],
    ['cerebral_overwriter', 'nico_campaign'],
    ['cerebral_overwriter', 'clearinghouse'],
    ['cerebral_overwriter', 'idiosyncresis'],
  ]) {
    const g = fixture()
    g.active = 'corp'
    g.corp.clicks = 3
    g.corp.credits = 7
    const room = put(g, 'hadrians_wall', 'new').server!
    add(g, 'sure_gamble')
    const card = add(g, trap)
    add(g, cover, 'deck')
    g['lists'].corp = { hedge_fund: 8, hadrians_wall: 1, [cover]: 1, [trap]: 1 }
    const menu = () => {
      g.check()
      const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
      return reviewDecision(v, 'hard', {}, { sure_gamble: 9 }).menu
    }
    const install = menu().find(t => t.action.card === card.uid && t.action.server === room)!
    const countersPay = cover !== 'nico_campaign'
    assert.equal(install.score > 0, countersPay || trap === 'urtica_cipher')
    play(g.install(card, room, Infinity))
    g.corp.clicks--
    const advance = menu().find(t => t.action.card === card.uid && t.action.kind === 'advance')!
    assert.equal(advance.score > 0, countersPay)
  }
})
