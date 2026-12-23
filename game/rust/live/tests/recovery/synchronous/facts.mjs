// Independent consequences omitted from the archive's compact material summary.
import assert from 'node:assert/strict'

export function extraFact(index, state) {
  const {g,p,q,t} = state
  switch(index) {
    case 764:
      assert.equal(t.marks.strengthTurn,g.serial)
      assert.equal(t.marks.turnStrength,state.amount)
      return { TurnBoost:{target:t.uid,amount:state.amount} }
    case 515: {
      const [copy]=g.run.deferred
      assert.equal(copy.uid,p.uid)
      assert.equal(copy.marks.returnCopy,1)
      return { SuccessCopy:p.uid }
    }
    case 547:{
      const amount=g.run.flags['strength:'+t.uid]
      assert.equal(amount,3)
      assert.equal(p.marks.used,g.serial)
      return { Strength:{source:p.uid,ice:t.uid,amount} }
    }
    case 556:
      assert.equal(t.host,p)
      assert.ok(t.faceup)
      return { Hosted:{source:p.uid,target:t.uid} }
    case 1630:
      assert.equal(t.marks.wu,g.serial)
      return { RemoveProgram:{source:p.uid,target:t.uid} }
    case 1649:
      assert.equal(g.run.flags['compiled:'+p.uid+':'+t.uid],1)
      return { ReturnProgram:{source:p.uid,target:t.uid} }
    case 1807:
      assert.equal(g.flags['lockSteal:'+p.id],1)
      return { DenyTitle:p.uid }
    case 523:
      assert.ok(p.counters.power>0)
      assert.equal(p.zone,'installed')
      return { Power:{copy:p.uid,amount:p.counters.power} }
    case 565:{
      const event=g.transcript.project('runner').events.at(-1)
      assert.equal(event.kind,'prevent')
      assert.equal(event.uid,p.uid)
      assert.equal(event.effectMessage.args.damage.args.n,4)
      return { PreventedHit:{source:p.uid,count:4} }
    }
    case 567:
      assert.ok(g.run.freeStealTitles.has(q.id))
      return { FreeSteal:{source:p.uid,title:q.id} }
    case 579:
      assert.equal(p.marks['ice:rd'],0)
      return { LeaseExpired:{source:p.uid,server:'rd'} }
    case 1034:
      assert.equal(t.rezzed,true)
      assert.ok(!g.run)
      return { RunDenied:{ice:t.uid,server:t.server} }
    case 1680:
    case 1699:
      assert.ok(state.left.every(c=>!c.rezzed))
      return { NoRezzedTargets:state.left.map(c=>c.uid) }
    case 1805:
      assert.equal(state.remaining,0)
      assert.equal(p.zone,'scored')
      return { CompletedModes:p.uid }
    case 518:
      assert.equal(q.marks.arissana,1)
      assert.ok(g.run.deferred.some(x=>x.uid===p.uid && x.marks.trashProgram ===1))
      return { DelayedTrash:{ source:p.uid,target:q.uid } }
    case 1614:
      assert.equal(g.run.flags['hunt:'+t.uid],1)
      return { DelayedTrash:{ source:p.uid,target:t.uid } }
    case 534:
      assert.equal(g.corp.discard.filter(c=>c.card.type==='agenda').length,0)
      return 'NoAgenda'
    case 552:
      assert.equal(q.marks.noScore,g.serial)
      return { ScoreLock:{target:q.uid} }
    case 553:
      assert.equal(g.run.boosts['printedLimit:'+p.uid],0)
      return { ProtectedRows:{ice:p.uid} }
    case 1054:
      assert.ok(g.corp.discard.every(p=>p.faceup))
      return 'ArchivesRevealed'
    case 1594: {
      const e=g.transcript.project('runner').events.at(-1)
      assert.equal(e.kind,'look')
      assert.deepEqual(e.ids,[g.corp.deck[0].id])
      return { Look:{print:e.ids[0]} }
    }
    case 1595:
      assert.ok(g.rig.length && g.rig.every(c=>!c.faceup))
      return { Facedown:g.rig.map(c=>c.uid) }
    case 1637:
      assert.ok(g.runner.hand.length<state.n)
      return { TooFew:state.n }
    case 1660:
      assert.ok(p.counters.credit>0)
      return { Remaining:{source:p.uid,count:p.counters.credit} }
    case 1808:
      assert.equal(p.marks.face,1)
      return { Flipped:{source:p.uid} }
  }
}
