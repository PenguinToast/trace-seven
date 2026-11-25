import assert from 'node:assert/strict'
import { test } from 'node:test'
import { corpExpert } from '../../puzzles/corpExpert.ts'
import { move, start } from './play.ts'

function closingBell() {
  const g = start(corpExpert.find((p) => p.id === 'closing-bell')!)
  move(g, 'rez', 'tranquility_home_grid')
  move(g, 'play', 'sudden_commandment')
  move(g, 'select', 'kakurenbo')
  move(g, 'select', 'send_a_message') // Trash from HQ.
  move(g, 'select', 'send_a_message') // Install from Archives.
  move(g, 'choice', undefined, 'remote2')
  move(g, /^Decline$/)
  move(g, /^Gain 2 credits$/)
  move(g, /^Yes$/)
  move(g, 'rez', 'the_holo_man')
  move(g, 'ability', 'the_holo_man')
  move(g, 'select', 'send_a_message')
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.credits, 0)
  return g
}

test('Closing Bell scores both agendas at zero clicks, then wins with Myōshu through the scoring lock', () => {
  for (const ice of ['ansel_1_0', 'ansel_2_0']) {
    const g = closingBell()
    move(g, 'score', 'send_a_message')
    move(g, 'choice', 'send_a_message')
    move(g, 'select', ice)
    move(g, 'select', 'realloc')
    move(g, 'score', 'luminal_transubstantiation')
    move(g, 'choice', 'luminal_transubstantiation')
    move(g, 'select', 'myoshu')
    assert.equal(g.corp.points, 5)
    move(g, 'play', 'realloc')
    move(g, 'select', 'whitespace')
    assert.equal(g.corp.clicks, 1)
    if (ice === 'ansel_1_0') {
      assert.equal(g.corp.credits, 8)
      assert.ok(!g.project('corp').actions.some((a) => a.kind === 'play' && a.id === 'myoshu'))
    } else {
      assert.equal(g.corp.credits, 10)
      move(g, 'play', 'myoshu')
      assert.equal(g.corp.points, 7)
      assert.equal(g.winner, 'corp')
    }
  }
})

test('Scoring Luminal first locks out even a fully advanced Send a Message', () => {
  const g = closingBell()
  move(g, 'score', 'luminal_transubstantiation')
  move(g, 'choice', 'luminal_transubstantiation')
  move(g, 'select', 'myoshu')
  assert.equal(g.corp.clicks, 3)
  assert.ok(!g.project('corp').actions.some((a) => a.kind === 'score'))
})

function geometricSeries() {
  const g = start(corpExpert.find((p) => p.id === 'geometric-series')!)
  move(g, 'play', 'shipment_from_vladisibirsk')
  for (let n = 0; n < 3; n++) move(g, 'select', 'drago_ivanov')
  move(g, 'select', 'charlotte_cacador')
  move(g, 'rez', 'drago_ivanov')
  move(g, 'ability', 'drago_ivanov')
  move(g, 'ability', 'drago_ivanov')
  move(g, 'rez', 'charlotte_cacador')
  move(g, 'ability', 'charlotte_cacador')
  move(g, 'rez', 'malapert_data_vault')
  assert.equal(g.runner.tags, 4)
  return g
}

function fetchVicsek(g: ReturnType<typeof start>) {
  move(g, 'score', 'freedom_of_information')
  move(g, /^Yes$/)
  move(g, 'select', 'vicsek')
}

test('Geometric Series installs the second Vicsek while paying for Unleash, then deals 3 and 5 net damage', () => {
  const g = geometricSeries()
  fetchVicsek(g)
  move(g, 'play', 'unleash')
  move(g, 'select', 'vicsek')
  move(g, 'choice', undefined, 'rd')
  move(g, 'select', 'vicsek')
  move(g, /^Do X net damage/)
  assert.equal(g.runner.hand.length, 4)
  assert.equal(g.runner.tags, 6)
  move(g, 'play', 'unleash')
  assert.equal(g.runner.tags, 5)
  move(g, /^Do X net damage/)
  assert.equal(g.winner, 'corp')
})

test('Firing the first Vicsek before scoring wastes the only free install', () => {
  const g = geometricSeries()
  move(g, 'play', 'unleash')
  move(g, /^Do X net damage/)
  fetchVicsek(g)
  move(g, 'play', 'unleash')
  assert.equal(g.runner.hand.length, 4)
  move(g, 'end-turn')
  assert.equal(g.winner, 'runner')
})
