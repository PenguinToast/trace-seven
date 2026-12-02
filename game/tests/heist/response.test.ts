import assert from 'node:assert/strict'
import test from 'node:test'
import { toHeadquarters } from './finish.ts'
import { Match } from '../../engine.ts'
import { heistLevel, nextHeist, planHeist, type Heist } from '../../heist/model.ts'
import { corps, type CorpKey } from '../../heist/plans.ts'
import { responseFor } from '../../heist/response.ts'
import { commonIce, knownDefense, theftWarning } from '../../heist/reinforcement.ts'
import { heistDeal, report } from '../../heist/setup.ts'

test('Two separate raids trigger a response, including non-consecutive hits or the final two raids', () => {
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
  assert.deepEqual(responseFor(secondOnly), { target, first: true, triggered: false })
  assert.equal(responseFor(secondOnly, [target])!.triggered, true)
  const replay = { ...missed, ...report(missed, seed, [target]) }
  assert.equal(responseFor(replay, [target])!.triggered, false)
  const late = nextHeist({ ...secondOnly, ...report(secondOnly, seed, [target]) })
  const split = nextHeist({ ...noRepeat, ...report(noRepeat, seed, [target]) })
  for (const finale of [late, split]) {
    assert.equal(finale.job, 'hq')
    assert.equal(responseFor(finale)!.triggered, true)
  }
  const single = nextHeist({ ...secondOnly, ...report(secondOnly, seed, [other]) })
  assert.equal(responseFor(single)!.triggered, false)
  const both = nextHeist({ ...firstOnly, ...report(firstOnly, seed, [target]) })
  assert.equal(responseFor(both)!.triggered, true)
  assert.equal(both.loot.length, 0)
  assert.equal(responseFor(nextHeist(both))!.triggered, true)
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
      const finale = toHeadquarters({ ...next, ...report(next, seed, [target]) })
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
  const finale = toHeadquarters(start)
  const old = { ...finale, edition: 6 } as const
  assert.equal(heistLevel(old), 1)
  assert.equal(heistDeal(old, 'first').setup.corp?.credits, undefined)
  assert.equal(heistLevel(finale), 2)
  assert.equal(heistDeal({ ...finale, edition: 14 }, 'first').setup.corp?.credits, 11)
  for (const security of [1, 2, 3, 4] as const) {
    const board = { ...finale, security }
    assert.equal(heistLevel(board), 2)
    assert.equal(heistDeal(board, 'first').setup.corp?.credits, [3, 8, 11, 11][security - 1])
  }
})

test('Taking a power leaves Security I centrals open and reinforces only unguarded Security II lanes', () => {
  for (const corp of Object.keys(corps) as CorpKey[]) {
    for (const security of [1, 2] as const) {
      const first = { ...planHeist('docklands_pass', security, 2, 'lab'), corp }
      const seed = 'two-powers/' + corp + security
      const site = first.sites!.find(s => s.job === first.job)!
      const reportBoth = report(first, seed, ['hq', 'rd'])
      if (security === 1) {
        assert.equal(theftWarning(first, site), undefined)
        assert.match(theftWarning({ ...first, edition: 14 }, site)!, /barrier/)
      } else {
        assert.match(theftWarning(first, site)!, /if unguarded/)
        assert.equal(knownDefense(first, 'hq'), undefined)
      }
      const next = nextHeist({ ...first, ...reportBoth, bonus: true }, site.loot, undefined, 'warehouse')
      const pickup = next.sites!.find(s => s.job === next.job)!.loot
      const third = nextHeist({ ...next, bonus: true }, pickup)
      assert.equal(theftWarning(third, third.sites!.find(s => s.job === third.job)!), undefined)
      const h = nextHeist(third)
      const { setup, corp: deck, runner } = heistDeal(h, seed)
      for (const lane of ['hq', 'rd'] as const) {
        const base = reportBoth.scouts[lane]
        if (security === 1) {
          assert.equal(setup.servers!.some(s => s.id === lane && s.ice?.length), false)
          assert.equal(knownDefense(h, lane), null)
          const legacy = heistDeal({ ...h, edition: 14 }, seed).setup
          assert.deepEqual(legacy.servers!.find(s => s.id === lane)!.ice,
            [commonIce[corp][lane === 'hq' ? 'barrier' : 'code gate']])
          continue
        }
        const card = base || commonIce[corp][lane === 'hq' ? 'barrier' : 'code gate']
        assert.deepEqual(setup.servers!.find(s => s.id === lane)!.ice, [card])
        assert.equal(knownDefense(h, lane), card)
        assert.ok(deck.cards[card])
      }
      const m = new Match(seed + '/hq', deck, runner, { heist: h, setup })
      assert.equal(setup.runner!.hand!.includes('boomerang'), false)
      assert.equal(heistDeal({ ...h, edition: 13 }, seed).setup.runner!.hand!.includes('boomerang'), security === 1)
      assert.equal(m.runner.hand.length, 5)
      assert.equal(m.runner.hand.concat(m.runner.deck).filter(p => p.id === 'boomerang').length, 3)
      const old = { ...h, edition: 8 } as const
      const oldSetup = heistDeal(old, seed).setup
      assert.equal(oldSetup.servers!.filter(s => s.id === 'hq' || s.id === 'rd').length, security - 1)
      assert.equal(theftWarning({ ...first, edition: 8 }, site), undefined)
      assert.equal(oldSetup.runner!.hand!.includes('boomerang'), false)
    }
  }
})

test('The first Warehouse guard stays secret. Leaving safely and publishing an Audit add no guard', () => {
  const first = planHeist('docklands_pass', 1, 1)
  const start = heistDeal(first, 'gate')
  const m = new Match('gate/warehouse', start.corp, start.runner, { heist: first, setup: start.setup })
  const gate = m.project('runner').servers.find(s => s.id === 'remote1')!.ice[0]
  assert.equal(gate.id, undefined)
  assert.ok(!gate.rezzed)
  assert.equal(start.setup.corp?.credits, 9)
  const audit = planHeist('swift', 1, 5, 'evidence')
  const site = audit.sites!.find(s => s.job === 'evidence')!
  assert.ok(site.audit)
  const after = nextHeist({ ...audit, bonus: true, payload: 'publish' }, site.loot)
  const finale = toHeadquarters(nextHeist(after, after.sites!.find(s => s.job === after.job)!.loot))
  assert.equal(heistDeal(finale, 'skip').setup.servers!.some(s => s.id === 'hq' || s.id === 'rd'), false)
})
