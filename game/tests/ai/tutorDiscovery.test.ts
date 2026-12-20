import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import type { Pick } from '../../ai/shared.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function turn(g: ReturnType<typeof fixture>, list: Record<string, number>) {
  const seat = g.active
  const memory: Memory = {}
  const picks: Pick[] = []
  try {
    play(g['actionPhase'](seat, g[seat]), d => {
      if (d.side !== seat) return next(d)
      const v = decisionView(g, d)
      v.decklist = list
      const pick = decide(v, 'hard', memory, {})
      picks.push(pick)
      return v.actions.indexOf(pick.action)
    })
  } catch (error) {
    if (g.winner !== seat) throw error
  }
  assert.equal(memory.intent?.title, undefined)
  return picks
}

test('A stored search finds a tag multiplier enabler before the two remaining clicks', () => {
  const g = fixture('nbn_making_news')
  g.active = 'corp'
  const atlas = put(g, 'project_atlas', 'new')
  atlas.counters.advancement = 4
  play(g.score(atlas))
  g.runner.tags = 1
  g.corp.clicks = 2
  g.corp.credits = 2
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  add(g, 'high_profile_target')
  add(g, 'big_brother', 'deck')
  add(g, 'scorched_earth', 'deck')
  const picks = turn(g, { hedge_fund: 8, project_atlas: 1, high_profile_target: 1, big_brother: 1, scorched_earth: 1 })
  assert.equal(picks[0].tutor, 'big_brother')
  assert.equal(picks[1].action.id, 'big_brother')
  assert.equal(g.winner, 'corp')
})

test('Atlas needs two counters to fetch both the tags and the lethal hit before spending either click', () => {
  for (const charges of [1, 2]) {
    const g = fixture('nbn_making_news')
    g.active = 'corp'
    const atlas = put(g, 'project_atlas', 'new')
    atlas.counters.advancement = 3 + charges
    play(g.score(atlas))
    g.runner.tags = 1
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    g.corp.clicks = 2
    g.corp.credits = 2
    add(g, 'big_brother', 'deck')
    add(g, 'high_profile_target', 'deck')
    const picks = turn(g, { hedge_fund: 8, project_atlas: 1, big_brother: 1, high_profile_target: 1 })
    const fetches = (p: Pick) => p.sequence?.filter(s => s.startsWith('fetch ')) ?? []
    if (charges === 1) {
      assert.ok(picks.every(p => fetches(p).length < 2))
      assert.notEqual(g.winner, 'corp')
      continue
    }
    const searches = fetches(picks[0])
    assert.deepEqual([...searches].sort(), ['fetch big_brother', 'fetch high_profile_target'])
    assert.equal(searches[0], 'fetch ' + picks[0].tutor)
    assert.deepEqual(picks[0].sequence!.slice(-2), ['big_brother', 'high_profile_target'])
    assert.equal(atlas.counters.agenda ?? 0, 0)
    assert.equal(g.winner, 'corp')
  }
})

test('Fast Track must take the winning agenda so the Atlas counter can take the click source', () => {
  const g = fixture()
  g.active = 'corp'
  const atlas = put(g, 'project_atlas', 'new')
  atlas.counters.advancement = 4
  play(g.score(atlas))
  g.corp.extraPoints = g.goal - 3
  g.check()
  g.corp.clicks = 3
  g.corp.credits = 6
  add(g, 'fast_track')
  add(g, 'biotic_labor', 'deck')
  add(g, 'clone_retirement', 'deck')
  const picks = turn(g, { hedge_fund: 8, project_atlas: 1, fast_track: 1, biotic_labor: 1, clone_retirement: 1 })
  assert.deepEqual(picks.filter(p => p.tutor).map(p => [p.action.id, p.tutor]).sort(), [
    ['fast_track', 'clone_retirement'], ['project_atlas', 'biotic_labor'],
  ])
  assert.equal(picks[0].sequence?.at(-1), 'score clone_retirement')
  assert.equal(g.winner, 'corp')
})

test('An icebreaker search combines with a spare click and a second install for a winning steal', () => {
  const g = fixture(), prize = put(g, 'ikawah_project', 'new')
  prize.faceup = true
  rez(g, 'ice_wall', prize.server)
  rez(g, 'enigma', prize.server)
  g.runner.extraPoints = g.goal - 3
  g.check()
  put(g, 'all_nighter')
  add(g, 'special_order')
  add(g, 'gordian_blade')
  add(g, 'corroder', 'deck')
  add(g, 'mimic', 'deck')
  const picks = turn(g, { sure_gamble: 8, all_nighter: 1, special_order: 1, gordian_blade: 1, corroder: 1, mimic: 1 })
  assert.ok(picks.some(p => p.tutor === 'corroder'))
  assert.equal(g.winner, 'runner')
})

test('An agenda search prefers the tag on score over a competing agenda it can also score', () => {
  const g = fixture('nbn_making_news')
  g.active = 'corp'
  const astro = put(g, 'astroscript_pilot_program', 'new')
  astro.counters.advancement = 3
  play(g.score(astro))
  g.corp.clicks = 3
  g.corp.credits = 7
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  add(g, 'fast_track')
  add(g, 'high_profile_target')
  add(g, 'biotic_labor')
  add(g, 'breaking_news', 'deck')
  add(g, 'project_beale', 'deck')
  const picks = turn(g, { hedge_fund: 8, astroscript_pilot_program: 1, fast_track: 1, high_profile_target: 1,
    biotic_labor: 1, breaking_news: 1, project_beale: 1 })
  assert.equal(picks[0].tutor, 'breaking_news')
  assert.equal(g.winner, 'corp')
})

test('A finish already in HQ preserves the search counter', () => {
  const g = fixture('nbn_making_news')
  g.active = 'corp'
  const atlas = put(g, 'project_atlas', 'new')
  atlas.counters.advancement = 4
  play(g.score(atlas))
  g.runner.tags = 1
  g.corp.clicks = 2
  g.corp.credits = 2
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  add(g, 'high_profile_target')
  add(g, 'big_brother')
  add(g, 'big_brother', 'deck')
  turn(g, { hedge_fund: 8, project_atlas: 1, high_profile_target: 1, big_brother: 2 })
  assert.equal(g.winner, 'corp')
  assert.equal(atlas.counters.agenda, 1)
})
