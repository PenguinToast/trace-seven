import { duringRun, type CardContext, type Flow } from '../../api.ts'
import { psiAward, type PsiQuestion, type PsiRule } from '../../nativeCards.ts'
import { addCounters } from './counters.ts'

// Execute a printed psi result on the actual source, including an ice
// copying another card. A pending reaction belongs to the engine operation.
export function psiEffect(rule: PsiRule, printed = 1) {
  return function* ({ g, p }: CardContext, different: boolean): Flow {
    const { effect, amount } = psiAward(rule, different, printed, g.runner.credits, g.runner.hand.length)
    switch (effect) {
      case 'none': return
      case 'endRun': g.endRun(); return
      case 'draw': return yield* g.draw('runner', amount)
      case 'lose': g.gain('runner', -amount); return
      case 'net':
      case 'core': return yield* g.damage(amount, effect, p)
      case 'only':
        if (g.run) {
          g.run.flags.onlyAccess = 1
          g.run.flags['only:' + p.uid] = 1
        }
        return
      case 'skip': if (g.run) g.run.flags['skip:' + p.uid] = 1; return
      case 'preventSteal': p.marks.failedPsi = 1; return
      case 'selectHQ': if (g.run) g.run.flags.corpChoosesHQ = 1; return
      case 'extraAccess': if (g.run) g.run.extra += amount; return
      case 'power': addCounters(g, p, 'power', amount); return
    }
  }
}

// Some consequences open a card-specific choice. Recheck the live source
// and run after the bids resolve, before entering the registered question.
export function psiChoice(ask: (data: CardContext) => Flow, condition: PsiQuestion = 'question') {
  return function* (data: CardContext, different: boolean): Flow {
    const { g, p } = data
    const { effect } = psiAward(condition, different, 0, 0, 0, p.zone === 'installed', duringRun(g))
    if (effect === 'ask') return yield* ask(data)
  }
}
