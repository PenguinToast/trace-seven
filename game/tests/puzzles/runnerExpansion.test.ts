import test from 'node:test'
import assert from 'node:assert/strict'
import { runnerExpansion } from '../../puzzles/runnerExpansion.ts'
import { start, move, leave, steal, yes } from './play.ts'

const attempt = (id: string) => start(runnerExpansion.find((p) => p.id === id)!)

test('Fresh Coat restores the install bonus by returning and reinstalling the same Gauss', () => {
  const g = attempt('fresh-coat')
  move(g, 'play', 'rejig')
  move(g, 'select', 'gauss')
  move(g, 'run', undefined, 'remote1')
  move(g, 'dynamic-ability', 'gauss')
  move(g, 'continue')
  move(g, steal, 'offworld_office')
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
  move(g, steal, 'project_vacheron')
  assert.deepEqual([g.winner, g.runner.points], ['runner', 7])

  const direct = attempt('express-delivery')
  move(direct, 'run', undefined, 'rd')
  move(direct, 'continue')
  move(direct, steal, 'project_vacheron')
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
    if (prevent) move(g, yes)
    move(g, leave)
    if (prevent) move(g, steal, 'orbital_superiority')
    else move(g, 'end-turn')
    assert.equal(g.winner, prevent ? 'runner' : 'corp')
  }
})

test('Cold Call turns Manegarm facedown and draws the second card required by Daniela', () => {
  const g = start(runnerExpansion.find(p => p.id === 'cold-call')!, true)
  const root = (viewer: 'runner' | 'corp' | 'spectator') =>
    g.project(viewer).servers.find(s => s.id === 'remote1')!.root
  const manegarm = root('runner').find(c => c.id === 'manegarm_skunkworks')!
  assert.ok(manegarm.rezzed)
  move(g, 'run', undefined, 'hq')
  move(g, 'continue')
  move(g, 'choice', 'maglectric_rapid_748_mod')
  move(g, yes)
  move(g, 'select', 'manegarm_skunkworks')
  for (const viewer of ['runner', 'spectator'] as const) {
    const cards = root(viewer)
    assert.deepEqual(cards.find(c => c.uid === manegarm.uid), viewer === 'runner'
      ? { uid: manegarm.uid, seenId: manegarm.id } : { uid: manegarm.uid })
    assert.ok(cards.find(c => c.id === 'daniela_jorge_inacio')?.rezzed)
  }
  assert.ok(root('corp').find(c => c.id === manegarm.id)?.facedown)
  move(g, leave)
  assert.equal(g.runner.hand.length, 2)
  move(g, 'run', undefined, 'remote1')
  move(g, 'continue')
  move(g, a => !!a.cardPick && !a.id)
  move(g, steal, 'project_ingatan')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.winner, 'runner')
})

test('Inside Job installs Manuel on the tag before the breach and leaves Palisade unaffordable', () => {
  const g = attempt('inside-job')
  move(g, 'play', 'transfer_of_wealth')
  move(g, 'continue')
  move(g, 'select', 'manuel_lattes_de_moura')
  move(g, steal)
  move(g, steal)
  assert.deepEqual([g.runner.points, g.runner.tags, g.runner.credits, g.corp.credits], [4, 1, 6, 2])
  move(g, 'run', undefined, 'remote1')
  move(g, 'continue')
  move(g, steal, 'bellona')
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
    move(g, steal)
    if (safe) move(g, steal, 'fujii_asset_retrieval')
    assert.equal(g.winner, safe ? 'runner' : 'corp')
    if (!safe) assert.equal(g.project('runner').reason, 'Flatline')
  }
})

test('Return to Sender moves both remotes into reach of a three-card HQ breach', () => {
  const g = attempt('return-to-sender')
  move(g, 'run', undefined, 'rd')
  move(g, 'continue')
  move(g, /^No$/)
  move(g, steal, 'above_the_law')
  move(g, /^Server 1/)
  move(g, 'play', 'reprise')
  move(g, /^Server 2/)
  move(g, yes)
  move(g, /^HQ$/)
  move(g, 'continue')
  move(g, yes)
  for (let i = 0; i < 3; i++) move(g, a => steal(a) || leave(a))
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
  move(g, leave)
  move(g, 'play', 't400_memory_diamond')
  move(g, /^Gain/)
  assert.equal(g.runner.credits, 3)
  move(g, 'play', 'khusyuk')
  move(g, 'continue')
  move(g, /Set aside 6/)
  move(g, 'select', 'orbital_superiority')
  move(g, steal)
  assert.equal(g.winner, 'runner')
})

test('Some Assembly Required pays Manegarm down to zero and waives the cost of Bellona', () => {
  const g = attempt('some-assembly-required')
  move(g, 'play', 'the_price')
  move(g, 'choice', 'strike_fund')
  move(g, yes)
  move(g, yes)
  move(g, 'select', 'pantograph')
  move(g, 'play', 'trick_shot')
  for (let i = 0; i < 2; i++) {
    move(g, 'dynamic-ability', 'cleaver')
    move(g, 'continue')
  }
  move(g, steal, 'offworld_office')
  move(g, 'select', 'whistleblower')
  move(g, steal, 'sds_drone_deployment')
  move(g, 'select', 'cleaver')
  move(g, /Run Server 1/)
  move(g, 'continue')
  move(g, /Pay 5/)
  assert.deepEqual([g.runner.points, g.runner.clicks, g.runner.credits], [5, 0, 0])
  move(g, yes)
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
    move(g, steal, 'sds_drone_deployment')
    move(g, 'select', 'mayfly')
    move(g, 'run', undefined, 'rd')
    move(g, 'ability', 'endurance')
    move(g, /End the run/)
    move(g, /End the run/)
    move(g, 'continue')
    move(g, steal, 'greenmail')
    move(g, 'run', undefined, 'archives')
    move(g, 'continue')
    move(g, 'choice', 'superconducting_hub')
    move(g, steal)
    move(g, leave)
    assert.deepEqual([g.runner.points, g.runner.clicks, g.runner.credits], [5, 1, 0])
    move(g, 'ability', 'the_wizards_chest')
    move(g, /^resource$/)
    move(g, 'select', resource)
    if (resource === 'whistleblower') {
      move(g, 'run', undefined, 'remote1')
      move(g, 'continue')
      move(g, yes)
      move(g, 'choice', 'melies_city_luxury_line')
    } else {
      move(g, /regain 1 click/, resource)
      move(g, 'continue')
      move(g, steal, 'melies_city_luxury_line')
    }
    assert.deepEqual([g.winner, g.runner.scored.length, g.runner.clicks], ['runner', 4, 0])
  }
})
