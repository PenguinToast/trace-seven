// Match forks whose inner question may interrupt a payment, encounter,
// or play. Keep every original action and the visibility check on each step.
import { decision as open } from '../../../../tests/recovery/continuation.mjs'
import assert from 'node:assert/strict'

export function later({ visibility, continuation, fixtures }) {
  function match(i) {
    visibility.add(i)
    const row = continuation(i)
    const g = open(fixtures[i])
    const { selection: s, active } = g.decisionState()
    assert(row.paths.length)
    const trigger = (event, options = {}) => {
      row.stage = { source: s.p.uid, instruction: { Trigger: event }, ...options }
      if (g.run) row.stage.parent = 'Run'
    }
    const resume = (kind, fields = {}) => ({ ...row, later: { kind, ...fields } })
    const effect = pending => resume('instruction', { pending })
    switch (i) {
      case 280: return resume('after-hit')
      case 281: return resume('stealth', { source: s.p.uid, cost: s.stealthCost })
      case 311: {
        const key = Object.keys(g.run.boosts).find(k => k.startsWith('cardType:' + g.run.ice.uid + ':'))
        assert.equal(g.run.boosts[key], 1)
        return resume('ice', { prior: [], kindChosen: key.split(':')[2] })
      }
      case 319:
        assert.equal(g.run.ice.id, 'winchester')
        return resume('ice', { prior: [{ bid: 0 }, { bid: 0 }] })
      case 585:
        assert.equal(s.targets.length, 1)
        return resume('ice', { prior: [], target: s.targets[0].uid })
      case 287: case 316: case 317: return resume('ice', { prior: [] })
      case 284: case 294:
        trigger('HqBreach')
        return resume('quota', { quota: 1 })
      case 286: {
        trigger('FirstTag')
        const { p, step } = active.find(f => f.owner.mechanic === 'access-card').state
        assert.equal(p.id, 'byte')
        return resume('access', { access: p.uid, quota: step.breach.remaining,
          pending: { source: p.uid, action: 'net', amount: 3 } })
      }
      case 291: case 306: {
        const { p, step, method, tool } = active.find(f => f.owner.mechanic === 'access').state
        const remaining = { access: p.uid, quota: step.breach.remaining }
        if (i === 291) {
          trigger('OutsideSpent')
          assert.equal(method, 'steal')
          return resume('access', { ...remaining, pending: { source: p.uid, action: 'steal' } })
        }
        trigger('FirstInstalledCorpTrash')
        assert.equal(tool.id, 'gourmand')
        return resume('consumed', { ...remaining, pending: { source: tool.uid, action: 'draw' } })
      }
      case 298:
        trigger('FirstTag')
        return resume('finish')
      case 309:
        trigger('WonApproachContest')
        return resume('reached')
      case 310:
        trigger('FirstTag')
        assert(active.some(f => f.owner.card === 'rotary' && f.state.cost === 'tag'))
        return resume('quota', { quota: 2 })
      case 315:
        for (const [answer] of row.paths) answer.later = { payload: row.actions[answer.pick].mode }
        return resume('audit')
      case 318:
        trigger('DiscardEnded', { parent: 'EndTurn' })
        return row
      case 324: {
        trigger('FirstTag', { finish: true })
        const frame = active.find(f => f.owner.card === 'transfer_of_wealth')
        return effect({ source: active[0].state.p.uid, action: 'return', amount: frame.state.amount })
      }
      case 341:
        row.stage = { source: s.p.uid, instruction: { Ability: 0 }, parent: 'Run' }
        return resume('instruction')
      case 1142:
        row.stage = { source: s.p.uid, instruction: 'Play', selected: s.t.uid }
        assert.deepEqual(row.actions.map(action => action.answer), [true, false])
        // Two named modes carry a boolean value on the wire, preserving
        // the original choice regardless of how the captions are localized.
        for (const action of row.actions) {
          action.value = action.answer
          delete action.answer
        }
        return row
      case 1739:
        assert.equal(s.order.length, 0)
        assert.equal(s.top.length, 3)
        row.stage = { source: s.source.uid, instruction: 'Play', finish: true,
          prior: [{ corpChoice: { Mode: 'Arrange' } }] }
        return row
      case 356:
        trigger('RezzedAgainstThisServer')
        return resume('instruction')
      case 1130:
        trigger('Uninstalled')
        return effect({ source: s.p.uid, action: 'draw' })
      case 1144:
        trigger('FirstEquipmentTrashed', { finish: true })
        assert.equal(active[0].state.p.id, 'guinea_pig')
        return effect({ source: active[0].state.p.uid, action: 'return', amount: 10 })
      case 290: {
        const { p, taken } = active.find(f => f.owner.mechanic === 'card-modes').state
        assert.deepEqual(taken, ['install-a-resource'])
        row.stage = { source: p.uid, instruction: { Trigger: 'OwnTagApplied' }, parent: 'Run',
          finish: true, prior: [{ runner: { mode: { InstallFromHeap: 'resource' } } }] }
        return resume('replace')
      }
      case 292: {
        const { p, step } = active.find(f => f.owner.mechanic === 'access-card').state
        trigger('FirstGripOrStackTrash')
        assert.equal(g.corp.identity.id, 'bangun_when_disaster_strikes')
        return resume('access', { access: p.uid, quota: step.breach.remaining,
          recent: row.actions.flatMap(action => action.card ? [action.card] : []),
          pending: { source: g.corp.identity.uid, action: 'tag' } })
      }
      case 300: {
        const sources = g.corp.discard.filter(card => card.id === 'letheia_nisei')
        assert.equal(sources.length, 1)
        return resume('declared', { source: sources[0].uid })
      }
      case 320: return resume('other-root', { finish: s.p.uid })
      case 325:
        // Release 183 physically moved each selection before the group
        // was final. Live choices reserve the same copies until commit.
        assert.equal(s.targets.length, 0)
        assert.equal(s.count, 2)
        row.stage = { source: s.p.uid, instruction: 'Play', completed: 1, finish: true }
        for (const [answer] of row.paths) {
          assert.deepEqual(Object.keys(answer.delta).sort(), ['corp.deck', 'corp.hand'])
          answer.later = { selected: row.actions[answer.pick].card, sequential: answer.delta }
          answer.delta = {}
        }
        return row
      case 332: return resume('advance', { source: s.p.uid, target: s.q.uid })
      case 334: case 1132: return resume('toll', { source: s.source?.uid, site: s.site.id })
      case 344: {
        const rest = active.at(-1).state.remaining.list
        assert.equal(rest.length, 1)
        assert.equal(rest[0].card.id, 'cayambe_grid')
        trigger('TurnStarted', { parent: 'MandatoryDraw',
          remaining: [{ source: rest[0].card.uid, trigger: 'TurnStarted', completed: 0 }] })
        return row
      }
      case 587:
        assert.equal(s.p.id, 'data_hound')
        assert.equal(s.remaining.length, 3)
        return resume('ice', { prior: [{ bid: 1 }, { bid: 0 }], paid: 1 })
      case 773: {
        const agenda = g.corp.scored.at(-1)
        assert.equal(agenda.id, 'hostile_takeover')
        assert.equal(active.find(f => f.owner.mechanic === 'bad-publicity').state.n, 1)
        return resume('publicity', { source: agenda.uid })
      }
      case 776:
        assert(g.run.flags.noAccess && g.run.flags.noBreach && g.run.flags.blockAttackedBreach)
        row.movement = true
        return resume('ice', { prior: [], blocked: true })
      case 1131:
        const decline = row.actions.find(a => a.mode === 'decline')
        delete decline.mode
        decline.answer = false
        trigger('ServerReached')
        return resume('reached', { approached: !!g.run.flags.approached })
      case 1748: {
        trigger('TrashedRezzed')
        const { p, tool, step } = active.find(f => f.owner.mechanic === 'access').state
        assert.equal(tool.marks['name:' + p.id], 1)
        return resume('consumed', { access: p.uid, quota: step.breach.remaining,
          named: [tool.uid, p.id], pending: { source: tool.uid, action: 'power' } })
      }
      case 327: return resume('resource', { source: s.p.uid })
      case 330:
        row.stage = { source: g.corp.identity.uid, instruction: { Trigger: 'OperationOrExpend' } }
        return row
      case 347: return resume('reachedAbility', { source: s.p.uid })
      case 350: return resume('search', { source: s.p.uid, target: s.t.uid, finish: s.p.uid })
      case 1127:
        // Current Financial Collapse requires a cost. Verify every payment
        // and authenticate the old Fall Guy prevention branch separately.
        assert.equal(s.p.id, 'financial_collapse')
        return { ...row, retiredLater: true }
      case 1718: {
        const { p } = active.find(f => f.owner.mechanic === 'access-card').state
        return resume('paired', { source: s.p.uid, access: p.uid })
      }
      case 1721: return resume('break')
      case 1742: {
        trigger('FirstEquipmentTrashed')
        const { p } = active.find(f => f.owner.card === 'reboot_p3tri').state
        return resume('after-trash', { source: p.uid })
      }
      case 279: return resume('ice', { prior: [] })
      case 304: {
        assert(active.some(f => f.owner.card === 'stick_and_poke'))
        const grants = g.rig.filter(p => p.id === 'stick_and_poke')
        assert.equal(grants.length, 1)
        return resume('recycle', {
          source: s.p.uid, grant: grants[0].uid,
          recent: row.actions.flatMap(action => action.card ? [action.card] : []),
        })
      }
      case 308: {
        assert(active.some(f => f.owner.mechanic === 'backup'))
        const { p, method } = active.find(f => f.owner.mechanic === 'access').state
        assert.equal(method, 'steal')
        return resume('siege', { access: p.uid })
      }
      case 314: {
        trigger('AccessedOutsideArchives')
        const { p, step } = active.find(f => f.owner.mechanic === 'access-card').state
        return resume('access', { access: p.uid, quota: step.breach.remaining })
      }
      case 343:
        assert(s.split && s.discount === 10)
        return resume('deal', { source: active[0].state.p.uid, target: s.p.uid, site: s.site.id })
      case 583: {
        const slot = g.run.subs.findIndex(sub => sub.broken)
        assert(slot >= 0)
        const pass = row.actions.find(action => action.value === 'decline')
        pass.value = false
        return resume('break', { paid: slot })
      }
      case 774:
        row.movement = true
        return resume('ice', { prior: [] })
      case 1135: case 1731: {
        const work = active.find(f => f.owner.card === 'patchwork')?.state
        row.reservedGrip = (work?.t ?? s.p).uid
        row.gripIndex = g.runner.hand.findIndex(p => p.uid === row.reservedGrip)
        assert(row.gripIndex >= 0)
        if (i === 1731) return resume('virus', { source: s.p.uid })
        trigger('GripOrDeckTrash')
        const [accept, decline] = row.paths
        assert.equal(row.actions[accept[0].pick].answer, true)
        assert.equal(row.actions[decline[0].pick].answer, false)
        const remaining = accept[1].next[2].filter((_, option) => option !== accept[2].pick)
        assert.equal(remaining.length, 1)
        accept[2].laterSettle = { lastTrash: remaining[0].id }
        // With no additional cards, the play fails and the reservation
        // returns to its original position in the grip.
        assert.deepEqual(decline[0].delta, {})
        decline[0].delta['runner.hand'] = g.runner.hand.map(card => card.id)
        return resume('after-discount', { source: work.p.uid, target: work.t.uid })
      }
      case 1726:
        trigger('OpeningStack')
        row.hosted = true
        assert(g.publicFormat.startsWith('mixed:'))
        return resume('opening', { format: g.publicFormat.slice('mixed:'.length) })
      default: throw Error('Unknown match interruption ' + i)
    }
  }
  return [
    ['later-payments', [327, 330, 347, 350, 1127, 1718, 1721, 1742].map(match)],
    ['later-interruptions', [314, 1135].map(match)],
    ['later-windows', [279, 304, 308, 343, 583, 774, 1726, 1731].map(match)],
    ['later-breaches', [281, 284, 286, 291, 294, 306, 310, 324].map(match)],
    ['later-reactions', [280, 287, 298, 309, 315, 316, 318, 356, 1130, 1144].map(match)],
    ['later-targets', [311, 317, 319, 341, 585, 1142, 1739].map(match)],
    ['later-commitments', [290, 292, 300, 320, 325, 332, 334, 344, 587, 773, 776, 1131, 1132, 1748].map(match)],
  ]
}
