import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { heistLevel, nextHeist, planHeist, type Heist } from '../../heist/model.ts'
import { corps, type CorpKey } from '../../heist/plans.ts'
import { responseFor } from '../../heist/response.ts'
import { heistDeal, report } from '../../heist/setup.ts'

test('Reinforcements require a breach in each raid, even when one site was lost', () => {
  const seed = 'watch-a'
  const first = planHeist('swift', 3, 3)
  const target = responseFor(first)!.target
  const other = target === 'hq' ? 'rd' : 'hq'
  const firstOnly = nextHeist({ ...first, ...report(first, seed, [target, target]) })
  assert.deepEqual(responseFor(firstOnly), { target, first: true, triggered: false })
  assert.equal(responseFor(firstOnly, [target])!.triggered, true)
  const noRepeat = nextHeist({ ...firstOnly, ...report(firstOnly, seed, [other]) })
  assert.equal(responseFor(noRepeat)!.triggered, false)
  const missed = nextHeist({ ...first, ...report(first, seed, [other]) })
  const secondOnly = nextHeist({ ...missed, ...report(missed, seed, [target, target]) })
  assert.deepEqual(responseFor(secondOnly), { target, first: false, triggered: false })
  const both = nextHeist({ ...firstOnly, ...report(firstOnly, seed, [target]) })
  assert.equal(responseFor(both)!.triggered, true)
  assert.equal(both.loot.length, 0)
  assert.equal(responseFor({ ...both, edition: 6 }), undefined)
  assert.equal(responseFor({ ...both, security: 2 }), undefined)
})

test('A response moves exactly one real guard, keeping the same cards, faceup ice, and opening hand', () => {
  for (const corp of Object.keys(corps) as CorpKey[]) for (const attempt of [2, 3]) {
    for (const tier of [3, 4] as const) for (let i = 0; i < 9; i++) {
      const seed = 'bait/' + i
      const h = { ...planHeist('docklands_pass', tier, attempt), corp }
      const target = responseFor(h)!.target
      const next = nextHeist({ ...h, ...report(h, seed, [target]) })
      const finale = nextHeist({ ...next, ...report(next, seed, [target]) })
      function start(state: Heist) {
        const { corp, runner, setup } = heistDeal(state, seed)
        return new Match(seed, corp, runner, { heist: state, setup })
      }
      const live = start(finale)
      const old = start({ ...finale, response: 1 })
      const find = (g: Match, id: string) => g.servers.find(s => s.id === id)!
      const guards = (g: Match, id: string) => find(g, id).ice.map(p => [p.id, !!p.rezzed])
      assert.deepEqual(guards(live, target), [...guards(old, target), ...guards(old, 'remote1')])
      assert.deepEqual(guards(live, 'remote1'), [])
      assert.equal(guards(live, target).length > 0, true)
      assert.deepEqual(live.corp.hand.map(p => p.uid), old.corp.hand.map(p => p.uid))
      assert.deepEqual(live.corp.deck.map(p => p.uid), old.corp.deck.map(p => p.uid))
      const lit = live.servers.flatMap(s => s.ice).filter(p => p.rezzed)
      assert.equal(lit.length, tier === 4 ? 1 : 0)
    }
  }
})

test('First security changes its Corp budget and pilot in new finales only', () => {
  const start = planHeist('docklands_pass', 1, 1)
  assert.equal(heistDeal(start, 'first').setup.corp?.credits, 9)
  assert.equal(heistLevel(start), 1)
  const finale = nextHeist(nextHeist(start))
  const old = { ...finale, edition: 6 } as const
  assert.equal(heistLevel(old), 1)
  assert.equal(heistDeal(old, 'first').setup.corp?.credits, undefined)
  assert.equal(heistLevel(finale), 2)
  assert.equal(heistDeal(finale, 'first').setup.corp?.credits, 11)
})
