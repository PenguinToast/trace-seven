import assert from 'node:assert/strict'
import test from 'node:test'
import { corpExpansion } from '../../puzzles/corpExpansion.ts'
import { move, start } from './play.ts'

const deal = (id: string) => start(corpExpansion.find(p => p.id === id)!)

test('Paid Overtime earns the fourth click only if Wage Workers sees the third advance', () => {
  for (const late of [false, true]) {
    const g = deal('paid-overtime')
    if (!late) move(g, 'rez', 'wage_workers')
    for (let i = 0; i < 3; i++) move(g, 'advance', 'offworld_office')
    if (late) move(g, 'rez', 'wage_workers')
    assert.equal(g.corp.clicks, late ? 0 : 1)
    if (late) move(g, 'end-turn')
    else {
      move(g, 'advance', 'offworld_office')
      move(g, 'score', 'offworld_office')
    }
    assert.equal(g.winner, late ? 'runner' : 'corp')
  }
})

test('Late Edition draws the kill operation with the tag that pays for it', () => {
  const g = deal('late-edition')
  move(g, 'advance', 'tomorrows_headline')
  move(g, 'advance', 'tomorrows_headline')
  move(g, 'score', 'tomorrows_headline')
  move(g, /^Draw 2/)
  assert.deepEqual([g.runner.tags, g.corp.credits, g.corp.clicks], [1, 3, 1])
  move(g, 'play', 'end_of_the_line')
  assert.deepEqual([g.winner, g.runner.tags], ['corp', 0])
})

test('Liquid Assets spends the third tag for a point before the terminal operation', () => {
  for (const all of [false, true]) {
    const g = deal('liquid-assets')
    move(g, 'play', 'bigger_picture')
    move(g, /^Remove tags/)
    move(g, all ? /^Remove 3/ : /^Remove 2/)
    assert.equal(g.corp.credits, 19)
    if (!all) move(g, 'play', 'backroom_machinations')
    move(g, 'play', 'big_deal')
    move(g, /^Yes$/)
    assert.deepEqual([g.winner, g.corp.points], all ? ['runner', 6] : ['corp', 7])
  }
})

test('Coverage Map needs ice on the exposed remote instead of a central', () => {
  for (const server of ['remote2', 'hq']) {
    const g = deal('coverage-map')
    move(g, 'play', 'key_performance_indicators')
    move(g, /^Install/)
    move(g, 'choice', undefined, server)
    move(g, /^Place 1/)
    move(g, 'play', 'flood_the_market')
    if (server === 'remote2') move(g, 'score', 'project_vacheron')
    else move(g, 'end-turn')
    assert.equal(g.winner, server === 'remote2' ? 'corp' : 'runner')
  }
})

test('Foregone Conclusion wins with exactly one credit on the Psi Game', () => {
  for (const bid of [1, 0, 2]) {
    const g = deal('foregone-conclusion')
    move(g, 'advance', 'see_how_they_run')
    move(g, 'score', 'see_how_they_run')
    move(g, new RegExp('^' + bid))
    assert.equal(g.runner.core, bid ? 1 : 0)
    if (bid === 2) move(g, 'credit')
    else move(g, 'advance', 'ontological_dependence')
    if (bid === 1) move(g, 'score', 'ontological_dependence')
    else move(g, 'end-turn')
    assert.equal(g.winner, bid === 1 ? 'corp' : 'runner')
  }
})

test('Third Strike empties the grip and unlocks Angelique in the same score', () => {
  const g = deal('third-strike')
  assert.ok(!g.project('corp').actions.some(a => a.kind === 'expend'))
  move(g, 'advance', 'sting')
  move(g, 'advance', 'sting')
  move(g, 'score', 'sting')
  assert.equal(g.runner.hand.length, 0)
  move(g, 'expend', 'angelique_garza_correa')
  assert.equal(g.winner, 'corp')
})

test('Mixed Media uses install, advance, expend and a paid action for four distinct actions', () => {
  const g = deal('mixed-media')
  move(g, 'play', 'send_a_message', 'remote1')
  move(g, /^Decline$/)
  move(g, 'advance', 'send_a_message')
  move(g, 'expend')
  move(g, /Take a different action/)
  assert.ok(!g.project('corp').actions.some(a => a.kind === 'advance'))
  move(g, 'ability', 'the_holo_man')
  move(g, 'select', 'send_a_message')
  move(g, 'score', 'send_a_message')
  assert.deepEqual([g.winner, g.corp.credits], ['corp', 0])
})

test('Forfeit Clause takes Greenmail without a score bonus, then pays for Plutus with it', () => {
  const g = deal('forfeit-clause')
  move(g, 'advance', 'kingmaking')
  move(g, 'score', 'kingmaking')
  move(g, /^2$/)
  move(g, 'select', 'greenmail')
  assert.deepEqual([g.corp.points, g.corp.credits], [6, 0])
  move(g, 'rez', 'plutus')
  move(g, 'select', 'greenmail')
  assert.deepEqual([g.corp.points, g.corp.credits], [5, 4])
  move(g, 'ability', 'the_holo_man')
  move(g, 'select', 'project_ingatan')
  move(g, 'score', 'project_ingatan')
  assert.equal(g.winner, 'corp')

  const overdraw = deal('forfeit-clause')
  move(overdraw, 'advance', 'kingmaking')
  move(overdraw, 'score', 'kingmaking')
  move(overdraw, /^3$/)
  assert.equal(overdraw.winner, 'runner')
})

test('Bad Press uses Grubber on a central to discount both copies of Regulatory Capture', () => {
  for (const server of ['hq', 'remote2']) {
    const g = deal('bad-press')
    move(g, 'advance', 'witch_hunt')
    move(g, 'score', 'witch_hunt')
    move(g, /^Yes$/)
    move(g, 'select', 'reanimation_protocol')
    move(g, 'play', 'reanimation_protocol')
    move(g, 'choice', undefined, server)
    if (server === 'hq') {
      assert.equal(g.corp.badPub, 2)
      move(g, 'score', 'regulatory_capture')
      move(g, 'score', 'regulatory_capture')
      assert.deepEqual([g.winner, g.corp.points], ['corp', 6])
    } else {
      assert.equal(g.corp.badPub, 1)
      move(g, 'end-turn')
      assert.equal(g.winner, 'runner')
    }
  }
})

test('Dead Drop sends the second agenda through facedown Archives to earn four credits', () => {
  const g = deal('dead-drop')
  move(g, 'play', 'seamless_launch')
  move(g, 'select', 'hybrid_release')
  move(g, /^Yes$/)
  assert.equal(g.corp.discard.find(c => c.id === 'stoke_the_embers')?.faceup, false)
  move(g, 'score', 'hybrid_release')
  move(g, 'select', 'stoke_the_embers')
  move(g, 'choice', undefined, 'remote2')
  move(g, /^Decline$/)
  move(g, /^Yes$/)
  move(g, 'select', 'stoke_the_embers')
  assert.equal(g.corp.credits, 4)
  move(g, 'rez', 'vladisibirsk_city_grid')
  move(g, 'ability', 'vladisibirsk_city_grid')
  move(g, 'advance', 'stoke_the_embers')
  move(g, 'score', 'stoke_the_embers')
  assert.deepEqual([g.winner, g.corp.credits], ['corp', 0])
})

test('Perfect Pitch leaves a Criminal card in the grip to charge Storgotic Resonator', () => {
  for (const events of [true, false]) {
    const g = deal('perfect-pitch')
    move(g, 'play', 'touch_ups')
    move(g, events ? /^event$/ : /^program$/)
    move(g, events ? /Sure Gamble/ : /Carmen/)
    move(g, events ? /Jailbreak/ : /Cleaver/)
    assert.equal(g.corp.credits, 5)
    move(g, 'rez', 'vera_ivanovna_shuyskaya')
    move(g, 'rez', 'storgotic_resonator')
    move(g, 'score', 'fujii_asset_retrieval')
    move(g, 'choice', 'vera_ivanovna_shuyskaya')
    move(g, /^Yes$/)
    move(g, events ? /Carmen/ : /Jailbreak/)
    assert.equal(g.runner.hand.length, 0)
    if (events) move(g, 'ability', 'storgotic_resonator')
    else {
      assert.ok(!g.project('corp').actions.some(a => a.id === 'storgotic_resonator'))
      move(g, 'credit')
      move(g, 'end-turn')
    }
    assert.equal(g.winner, events ? 'corp' : 'runner')
  }
})

test('Grand Opening scores twice at zero clicks and spends the new click on the third agenda', () => {
  for (const install of [true, false]) {
    const g = deal('grand-opening')
    move(g, 'rez', 'humanoid_resources')
    move(g, 'ability', 'humanoid_resources')
    move(g, 'select', 'melies_city_luxury_line')
    move(g, 'choice', undefined, 'remote1')
    move(g, /^Decline$/)
    move(g, /^Gain 2 credits$/)
    move(g, 'select', 'remastered_edition')
    move(g, 'choice', undefined, 'remote2')
    move(g, /^Decline$/)
    move(g, 'select', 'shipment_from_vladisibirsk')
    for (const id of ['melies_city_luxury_line', 'remastered_edition']) {
      move(g, 'select', id)
      move(g, 'select', id)
    }
    move(g, 'rez', 'vladisibirsk_city_grid')
    move(g, 'ability', 'vladisibirsk_city_grid')
    assert.equal(g.corp.clicks, 0)
    move(g, 'score', 'remastered_edition')
    move(g, 'choice', 'remastered_edition')
    if (install) {
      move(g, 'select', 'hype_machine')
      move(g, 'choice', undefined, 'remote1')
    }
    move(g, /^Decline$/)
    move(g, 'ability', 'remastered_edition')
    move(g, 'select', 'melies_city_luxury_line')
    move(g, 'rez', 'hype_machine')
    move(g, 'ability', 'hype_machine')
    if (install) {
      move(g, 'rez', 'hype_machine')
      move(g, 'ability', 'hype_machine')
      move(g, 'score', 'melies_city_luxury_line')
      move(g, 'choice', 'melies_city_luxury_line')
      move(g, /^Decline$/)
      assert.deepEqual([g.corp.points, g.corp.clicks], [5, 1])
      move(g, 'advance', 'offworld_office')
      move(g, 'score', 'offworld_office')
      assert.deepEqual([g.winner, g.corp.points], ['corp', 7])
    } else {
      move(g, 'end-turn')
      assert.equal(g.winner, 'runner')
    }
  }
})
