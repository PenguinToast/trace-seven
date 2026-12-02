import test from 'node:test'
import assert from 'node:assert/strict'
import { runnerExpert } from '../../puzzles/runnerExpert.ts'
import { start, move } from './play.ts'

const attempt = (id: string) => start(runnerExpert.find((p) => p.id === id)!)

function wetPaint(sacrifice: 'cleaver' | 'sipa') {
  const g = attempt('wet-paint')
  const flyswatter = (server: string) =>
    move(g, (a, v) => v.servers.find((s) => s.id === server)!.ice.some((f) => f.uid === a.card), 'flyswatter')

  move(g, 'play', 'pichacao')
  move(g, 'select', 'palisade')
  move(g, 'run', undefined, 'hq')
  move(g, 'dynamic-ability', 'cleaver')
  move(g, /Pichação/)
  move(g, /^Yes$/)
  flyswatter('hq')
  move(g, 'continue')
  move(g, 'dynamic-ability', 'cleaver')
  move(g, /^Yes$/)
  move(g, 'continue')
  move(g, /Pass priority/)
  move(g, /Steal/)
  assert.deepEqual([g.runner.clicks, g.runner.hand.length], [2, 2])
  move(g, 'select', 'palisade')
  flyswatter('rd')
  move(g, 'run', undefined, 'rd')
  move(g, 'dynamic-ability', 'cleaver')
  move(g, 'continue')
  move(g, /Pass priority/)
  move(g, /Steal/)
  move(g, 'select', sacrifice)
  move(g, 'select', 'palisade')
  flyswatter('remote1')
  move(g, 'ability', 'simulchip')
  move(g, 'select', 'rising_tide')
  move(g, 'run', undefined, 'remote1')
  return g
}

test('Wet Paint passes one wall four times, paying for Daniela with the returned Pichação', () => {
  const g = wetPaint('cleaver')
  move(g, 'dynamic-ability', 'rising_tide')
  move(g, 'continue')
  move(g, (a) => !!a.cardPick && !a.id)
  move(g, /Steal/)
  assert.deepEqual([g.runner.points, g.runner.credits, g.runner.clicks, g.runner.hand.length], [7, 0, 0, 0])
  assert.equal(g.winner, 'runner')
})

test('Wet Paint falls short on strength if SDS takes the spent Sipa instead of a fracter', () => {
  const g = wetPaint('sipa')
  assert.equal(g.project('runner').actions.some((a) => a.kind === 'dynamic-ability'), false)
  move(g, /Resolve remaining/)
  move(g, /End turn/)
  assert.equal(g.runner.points, 5)
  assert.equal(g.winner, 'corp')
})

function serviceEntrance(fundFailedRun: boolean) {
  const g = attempt('service-entrance')
  move(g, 'play', 'always_have_a_backup_plan')
  move(g, /^Archives$/)
  if (fundFailedRun) move(g, 'select', 'mu_safecracker')
  else move(g, /Decline/)
  move(g, /Resolve remaining/)
  move(g, /^Yes$/)
  move(g, 'select', 'lucky_charm')
  move(g, /^Yes$/)
  move(g, 'continue')
  move(g, /Steal Vulnerability Audit/)
  move(g, 'play', 'privileged_access')
  move(g, 'select', 'boomerang')
  move(g, 'continue')
  move(g, /Install a resource/)
  move(g, 'select', 'eru_ayase_pessoa')
  move(g, 'select', 'baker')
  move(g, 'ability', 'baker')
  move(g, 'select', 'docklands_pass')
  move(g, 'continue')
  move(g, /^HQ$/)
  return g
}

function stealFalseLead(g: ReturnType<typeof start>) {
  move(g, 'ability', 'eru_ayase_pessoa')
  if (g.runner.hand.length) move(g, 'select', 'mu_safecracker')
  move(g, 'continue')
  move(g, /Next card from R&D/)
  move(g, /Leave/)
  move(g, /Next card from R&D/)
  move(g, /Steal False Lead/)
}

test('Service Entrance switches runs to hit the mark, then switches breaches to evade Flagship', () => {
  const g = serviceEntrance(true)
  move(g, /Steal Bellona/)
  assert.deepEqual([g.runner.clicks, g.runner.credits], [1, 0])
  stealFalseLead(g)
  assert.deepEqual([g.runner.points, g.runner.clicks, g.runner.tags], [7, 0, 2])
  assert.equal(g.winner, 'runner')
})

test('Service Entrance needs the failed run to fund Bellona before Eru takes the last click', () => {
  const g = serviceEntrance(false)
  assert.equal(g.project('runner').actions.some((a) => /Steal/.test(a.label)), false)
  move(g, /Leave/)
  stealFalseLead(g)
  move(g, /Leave/) // Flagship
  move(g, /End turn/)
  assert.equal(g.runner.points, 4)
  assert.equal(g.winner, 'corp')
})

function treeLine() {
  const g = attempt('scar-tissue')
  move(g, 'play', 'finality')
  move(g, /^Strike Fund/)
  move(g, /^Yes/)
  move(g, /^Buffer Drive/)
  move(g, 'select', 'strike_fund')
  move(g, /^Yes/) // Esâ draws Steelskin Scarring and clears both Hedge Funds.
  move(g, /^Trash 1 grip/, 'audrey_v2')
  assert.deepEqual(g.runner.hand.map(p => p.id), ['steelskin_scarring'])
  move(g, 'select', 'steelskin_scarring')
  move(g, /^Yes/)
  return g
}

test('Scar Tissue draws a third time from two copies of Steelskin and funds four steals through Thule', () => {
  const g = treeLine()
  move(g, /^Remove Buffer Drive/)
  for (let i = 0; i < 2; i++) {
    move(g, /^Trash 1 grip/, 'audrey_v2')
    move(g, 'select', 'steelskin_scarring')
    move(g, /^Yes/)
  }
  move(g, /^Break/, 'audrey_v2')
  move(g, /^Approach/)
  assert.deepEqual(g.runner.hand.map((p) => p.id), ['sure_gamble', 'sure_gamble', 'strike_fund'])
  assert.equal(g.runner.credits, 10)
  for (let i = 0; i < 3; i++) {
    move(g, /^Steal/)
    if (g.project('runner').focus?.id === 'strike_fund') move(g, /^Yes/)
  }
  assert.deepEqual([g.runner.hand.length, g.runner.credits], [0, 3])
  move(g, /^Steal/)
  assert.equal(g.winner, 'runner')
  assert.equal(g.runner.credits, 0)
})

test('Scar Tissue can afford every steal by feeding Strike Fund to Audrey, but flatlines one steal early', () => {
  const g = treeLine()
  for (const card of ['steelskin_scarring', 'strike_fund']) {
    move(g, /^Trash 1 grip/, 'audrey_v2')
    move(g, 'select', card)
    move(g, /^Yes/)
  }
  move(g, /^Break/, 'audrey_v2')
  move(g, /^Approach/)
  assert.deepEqual([g.runner.hand.length, g.runner.credits], [2, 12])
  for (let i = 0; i < 3; i++) move(g, /^Steal/)
  assert.equal(g.winner, 'corp')
  assert.equal(g.project('runner').reason, 'Flatline')
})

function breakTithe(host: 'tithe' | 'palisade') {
  const g = attempt('leapfrog')
  move(g, 'play', 'into_the_depths')
  move(g, /^R&D$/)
  move(g, /^Install a program during the run/)
  move(g, 'select', host)
  move(g, /^Spend a virus/, 'pelangi')
  move(g, /^barrier$/)
  move(g, 'dynamic-ability', 'curupira')
  return g
}

test('Leapfrog chains two full breaks into a bypass, three rewards and a fourth access', () => {
  const g = breakTithe('palisade')
  move(g, /^Approach/)
  move(g, 'dynamic-ability', 'curupira')
  move(g, /^Flux Capacitor/) // Either order works once Curupira has its first counter.
  move(g, 'select', 'curupira')
  move(g, /^Approach/)
  move(g, /^Yes/)
  move(g, /^Approach/)
  move(g, /^Gain 4/)
  move(g, /^Charge/)
  assert.equal(g.rig.find(p => p.id === 'the_twinning')!.counters.power, 2)
  move(g, 'select', 'devadatta_drone')
  move(g, /^The Twinning/)
  move(g, a => a.mode === 2)
  move(g, /^Spend 1/)
  move(g, /^Steal Next Big Thing/)
  assert.equal(g.rig.find(p => p.id === 'fencer_fueno')!.counters.credit, 1)
  assert.equal(g.rig.find(p => p.id === 'trickster_taka')!.counters.credit, 1)
  move(g, /^Leave/)
  move(g, /^Leave/)
  move(g, /^Steal Bellona/)
  assert.equal(g.winner, 'runner')
  assert.equal(g.runner.credits, 0)
})

test('Leapfrog loses the bypass when Flux Capacitor triggers a subroutine too early', () => {
  const g = breakTithe('tithe')
  assert.equal(g.project('runner').actions.some((a) => a.id === 'curupira'), false)
  move(g, 'select', 'the_twinning')
  move(g, /^Approach/)
  move(g, 'dynamic-ability', 'curupira')
  move(g, /^Approach/)
  assert.equal(g.rig.find((p) => p.id === 'curupira')?.counters.power, 2)
  move(g, /^Resolve remaining/)
  move(g, /^End turn/)
  assert.equal(g.winner, 'corp')
})
