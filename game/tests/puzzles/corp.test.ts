import test from 'node:test'
import assert from 'node:assert/strict'
import { corpPuzzles } from '../../puzzles/corp.ts'
import { move, start } from './play.ts'

const deal = (id: string) => start(corpPuzzles.find((p) => p.id === id)!)

test('Pocket Change needs the click refund on the copy in Archives', () => {
  for (const zone of ['hand', 'discard'] as const) {
    const g = deal('pocket-change')
    move(g, (a, v) => a.kind === 'play' && v.corp[zone].some((p) => p.uid === a.card), 'petty_cash')
    move(g, 'play', 'nanomanagement')
    move(g, 'play', 'project_ingatan', 'new')
    move(g, 'advance', 'project_ingatan')
    move(g, 'advance', 'project_ingatan')
    if (zone === 'hand') {
      move(g, 'end-turn')
      assert.equal(g.winner, 'runner')
    } else {
      move(g, 'advance', 'project_ingatan')
      move(g, 'score', 'project_ingatan')
      assert.equal(g.winner, 'corp')
    }
  }
})

test('Impulse Control trades damage for credits exactly once to make Neurospike lethal', () => {
  for (const preventLast of [true, false]) {
    const g = deal('impulse-control')
    move(g, 'advance', 'fujii_asset_retrieval')
    move(g, 'advance', 'fujii_asset_retrieval')
    move(g, 'score', 'fujii_asset_retrieval')
    move(g, a => a.answer === true)
    assert.equal(g.corp.credits, 3)
    move(g, 'play', 'neurospike')
    move(g, a => a.answer === preventLast)
    if (preventLast) move(g, 'end-turn')
    assert.equal(g.winner, preventLast ? 'runner' : 'corp')
  }
})

test('Replacement Cost uses a scoring cost to tutor and rez The Holo Man outside HQ', () => {
  const score = (sacrifice: string) => {
    const g = deal('replacement-cost')
    move(g, 'advance', 'azef_protocol')
    move(g, 'advance', 'azef_protocol')
    move(g, 'score', 'azef_protocol')
    move(g, 'select', sacrifice)
    move(g, /^Yes$/)
    return g
  }
  const cheap = score('tithe').project('corp')
  assert.ok(!cheap.actions.some((a) => a.id === 'the_holo_man'))
  const g = score('palisade')
  move(g, 'select', 'the_holo_man')
  move(g, /Server 2/)
  move(g, /Decline/)
  move(g, 'ability', 'the_holo_man')
  move(g, 'select', 'off_the_books')
  move(g, 'score', 'off_the_books')
  assert.equal(g.winner, 'corp')
})

test('Chain of Title scores the tag discount before spending the tags to recover Stoke the Embers', () => {
  const early = deal('chain-of-title')
  move(early, 'advance', 'freedom_of_information')
  move(early, 'play', 'ip_enforcement')
  move(early, /^2$/)
  move(early, /New remote/)
  move(early, /^Yes$/)
  move(early, 'select', 'stoke_the_embers')
  assert.ok(!early.project('corp').actions.some((a) => a.kind === 'score'))

  const g = deal('chain-of-title')
  move(g, 'advance', 'freedom_of_information')
  move(g, 'score', 'freedom_of_information')
  move(g, 'rez', 'hype_machine')
  move(g, 'play', 'ip_enforcement')
  move(g, /^2$/)
  move(g, /Server 1/)
  move(g, /Decline/)
  move(g, /^Yes$/)
  move(g, 'select', 'stoke_the_embers')
  move(g, 'ability', 'hype_machine')
  move(g, 'advance', 'stoke_the_embers')
  move(g, 'score', 'stoke_the_embers')
  assert.equal(g.winner, 'corp')
})

test('Low Tide earns both Issuaq discounts by placing counters and changing the size of the grip', () => {
  for (const split of [false, true]) {
    const g = deal('low-tide')
    move(g, 'rez', 'moon_pool')
    move(g, 'ability', 'moon_pool')
    for (let i = 0; i < 2; i++) {
      move(g, 'select', 'sericulture_expansion')
      move(g, 'select', 'send_a_message')
    }
    move(g, 'select', split ? 'blood_in_the_water' : 'fujii_asset_retrieval')
    move(g, 'select', 'fujii_asset_retrieval')
    move(g, 'play', 'business_as_usual')
    move(g, /^Place 1 advancement/)
    move(g, 'select', 'blood_in_the_water')
    move(g, 'select', 'fujii_asset_retrieval')
    move(g, 'play', 'seamless_launch')
    move(g, 'select', 'fujii_asset_retrieval')
    move(g, 'score', 'fujii_asset_retrieval')
    move(g, 'choice', 'fujii_asset_retrieval')
    if (split) {
      move(g, 'score', 'blood_in_the_water')
      assert.equal(g.corp.points, 5)
      assert.equal(g.winner, 'corp')
    } else {
      move(g, 'end-turn')
      assert.equal(g.winner, 'runner')
    }
  }
})
