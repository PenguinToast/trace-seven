import test from 'node:test'
import assert from 'node:assert/strict'
import { runnerExpansion } from '../../puzzles/runnerExpansion.ts'
import { start, move } from './play.ts'

const attempt = (id: string) => start(runnerExpansion.find((p) => p.id === id)!)

test('Fresh Coat restores the install bonus by returning and reinstalling the same Gauss', () => {
  const g = attempt('fresh-coat')
  move(g, 'play', 'rejig')
  move(g, 'select', 'gauss')
  move(g, 'run', undefined, 'remote1')
  move(g, 'dynamic-ability', 'gauss')
  move(g, 'continue')
  move(g, /Steal Offworld Office/)
  assert.equal(g.winner, 'runner')
  assert.equal(g.runner.credits, 0)
})

test('Express Delivery gives Project Vacheron full value only through Archives', () => {
  const g = attempt('express-delivery')
  move(g, 'ability', 'stargate')
  move(g, 'continue')
  move(g, 'choice', 'project_vacheron')
  move(g, 'run', undefined, 'archives')
  move(g, 'continue')
  move(g, /Steal Project Vacheron/)
  assert.deepEqual([g.winner, g.runner.points], ['runner', 7])

  const direct = attempt('express-delivery')
  move(direct, 'run', undefined, 'rd')
  move(direct, 'continue')
  move(direct, /Steal Project Vacheron/)
  assert.equal(direct.runner.scored.at(-1)?.counters.agenda, 4)
  move(direct, 'credit')
  move(direct, 'end-turn')
  assert.deepEqual([direct.winner, direct.runner.points], ['corp', 4])
})

test('Silent Running keeps the second access with Banner but loses it with a cheaper full break', () => {
  for (const prevent of [true, false]) {
    const g = attempt('silent-running')
    move(g, 'run', undefined, 'rd')
    if (prevent) {
      move(g, 'ability', 'banner')
      move(g, /Resolve remaining/)
    } else move(g, 'dynamic-ability', 'cleaver')
    move(g, 'continue')
    if (prevent) move(g, /^Yes$/)
    move(g, /Leave/)
    if (prevent) move(g, /Steal Orbital Superiority/)
    else move(g, 'end-turn')
    assert.equal(g.winner, prevent ? 'runner' : 'corp')
  }
})

test('Cold Call switches off Manegarm and draws the second card required by Daniela', () => {
  const g = attempt('cold-call')
  move(g, 'run', undefined, 'hq')
  move(g, 'continue')
  move(g, 'choice', 'maglectric_rapid_748_mod')
  move(g, /^Yes$/)
  move(g, 'select', 'manegarm_skunkworks')
  move(g, /^Leave/)
  assert.equal(g.runner.hand.length, 2)
  move(g, 'run', undefined, 'remote1')
  move(g, 'continue')
  move(g, a => !!a.cardPick && !a.id)
  move(g, /Steal Project Ingatan/)
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.winner, 'runner')
})

test('Inside Job installs Manuel on the tag before the breach and leaves Palisade unaffordable', () => {
  const g = attempt('inside-job')
  move(g, 'play', 'transfer_of_wealth')
  move(g, 'continue')
  move(g, 'select', 'manuel_lattes_de_moura')
  move(g, /Steal/)
  move(g, /Steal/)
  assert.deepEqual([g.runner.points, g.runner.tags, g.runner.credits, g.corp.credits], [4, 1, 6, 2])
  move(g, 'run', undefined, 'remote1')
  move(g, 'continue')
  move(g, /Steal Bellona/)
  assert.equal(g.winner, 'runner')
})

test('Last Word must put Fujii second to win before the damage resolves', () => {
  for (const safe of [true, false]) {
    const g = attempt('last-word')
    move(g, 'run', undefined, 'rd')
    move(g, 'dynamic-ability', 'cleaver')
    move(g, 'continue')
    move(g, /^Reorder/)
    const order = ['offworld_office', 'fujii_asset_retrieval']
    for (const id of safe ? order : order.reverse()) move(g, 'choice', id)
    move(g, 'choice', 'hedge_fund')
    move(g, 'ability', 'cataloguer')
    move(g, /^Spend 1/)
    move(g, /Steal/)
    if (safe) move(g, /Steal Fujii/)
    assert.equal(g.winner, safe ? 'runner' : 'corp')
    if (!safe) assert.equal(g.project('runner').reason, 'Flatline')
  }
})

test('Return to Sender moves both remotes into reach of a three-card HQ breach', () => {
  const g = attempt('return-to-sender')
  move(g, 'run', undefined, 'rd')
  move(g, 'continue')
  move(g, /^No$/)
  move(g, /Steal Above the Law/)
  move(g, /^Server 1/)
  move(g, 'play', 'reprise')
  move(g, /^Server 2/)
  move(g, /^Yes$/)
  move(g, /^HQ$/)
  move(g, 'continue')
  move(g, /^Yes$/)
  for (let i = 0; i < 3; i++) move(g, /^Steal|^Leave/)
  assert.deepEqual([g.winner, g.runner.points], ['runner', 7])
})

test('Six of a Kind counts full printed costs even when Illumination discounts three installs', () => {
  const g = attempt('six-of-a-kind')
  move(g, 'play', 'in_the_groove')
  move(g, 'play', 'illumination')
  move(g, 'continue')
  for (const card of ['docklands_pass', 'poison_vial']) {
    move(g, 'select', card)
    move(g, /^Draw/)
  }
  move(g, 'select', 'euler')
  move(g, /^Gain/)
  move(g, /^Leave/)
  move(g, 'play', 't400_memory_diamond')
  move(g, /^Gain/)
  assert.equal(g.runner.credits, 3)
  move(g, 'play', 'khusyuk')
  move(g, 'continue')
  move(g, /Set aside 6/)
  move(g, 'select', 'orbital_superiority')
  move(g, /Steal/)
  assert.equal(g.winner, 'runner')
})

test('Some Assembly Required pays Manegarm down to zero and waives the cost of Bellona', () => {
  const g = attempt('some-assembly-required')
  move(g, 'play', 'the_price')
  move(g, 'choice', 'strike_fund')
  move(g, /^Yes$/)
  move(g, /^Yes$/)
  move(g, 'select', 'pantograph')
  move(g, 'play', 'trick_shot')
  for (let i = 0; i < 2; i++) {
    move(g, 'dynamic-ability', 'cleaver')
    move(g, 'continue')
  }
  move(g, /Steal Offworld Office/)
  move(g, 'select', 'whistleblower')
  move(g, /Steal SDS/)
  move(g, 'select', 'cleaver')
  move(g, /Run Server 1/)
  move(g, 'continue')
  move(g, /Pay 5/)
  assert.deepEqual([g.runner.points, g.runner.clicks, g.runner.credits], [5, 0, 0])
  move(g, /^Yes$/)
  move(g, 'choice', 'bellona')
  move(g, a => !!a.cardPick && !a.id)
  assert.equal(g.winner, 'runner')
})

test('The Fourth Key accepts either a refunded click or a free steal on the final run', () => {
  for (const resource of ['hannah_wheels_pilintra', 'whistleblower']) {
    const g = attempt('the-fourth-key')
    move(g, 'run', undefined, 'hq')
    move(g, 'dynamic-ability', 'mayfly')
    move(g, 'continue')
    move(g, /Steal SDS/)
    move(g, 'select', 'mayfly')
    move(g, 'run', undefined, 'rd')
    move(g, 'ability', 'endurance')
    move(g, /End the run/)
    move(g, /End the run/)
    move(g, 'continue')
    move(g, /Steal Greenmail/)
    move(g, 'run', undefined, 'archives')
    move(g, 'continue')
    move(g, 'choice', 'superconducting_hub')
    move(g, /Steal/)
    move(g, /Leave/)
    assert.deepEqual([g.runner.points, g.runner.clicks, g.runner.credits], [5, 1, 0])
    move(g, 'ability', 'the_wizards_chest')
    move(g, /^resource$/)
    move(g, 'select', resource)
    if (resource === 'whistleblower') {
      move(g, 'run', undefined, 'remote1')
      move(g, 'continue')
      move(g, /^Yes$/)
      move(g, 'choice', 'melies_city_luxury_line')
    } else {
      move(g, /regain 1 click/, resource)
      move(g, 'continue')
      move(g, /Steal Méliès/)
    }
    assert.deepEqual([g.winner, g.runner.scored.length, g.runner.clicks], ['runner', 4, 0])
  }
})
