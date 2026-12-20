import { needTag } from '../shared/events.ts'
import { needCredits } from '../../requirements.ts'
import { activated } from '../../activated.ts'
import { grantAccess } from '../shared/runs.ts'
import { ask, cardRule } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { abilityOffer } from '../../actionTerms.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { earn, is, mu, runCredit } from '../shared/rig.ts'

const credit: Effect = function* (g, p) {
  g.store(p, 1)
}

const firstEvent = (g: Game, p: Piece, t?: Piece) => is(t, 'event') && g.flags['played:event'] === 1
const rotaryCost = { clicks: 1, credits: 2 }

const rotaryOffer = abilityOffer({
  effect: msg('Trash this card'), cost: msg('{0}₡', rotaryCost.credits), cue: 'trash',
}, rotaryCost.clicks)

export const hardwareCards: Record<string, Definition> = {
  the_tungsten_tailor: {
    runnerPayoff: { credits: true },
    turnLimits: [turnLimit('Weak ice credit', g => g.flags.brokeWeakIce)],
    mod: { strength: (g, p, t) => (is(t, 'ice') ? -1 : 0) },
    when: { break: (g) => !!g.run?.boosts.firstWeakBreak },
    on: { break: earn(1) },
  },
  borrowed_goods: {
    mod: { mu },
    install: orderAs(g => g.runner.tags ? 'noTargets' : undefined, function* (g) {
      if (!g.runner.tags) yield* g.tag(1)
    }),
  },
  rotary: {
    ai: { optional: { kind: 'tag', benefit: 'access' }, access: { cards: 1 } },
    tagsBeforeAccess: () => true,
    accessBonus: () => 1,
    mod: { mu },
    when: { breach: (g) => !!(g.run?.flags['breaching:hq'] || g.run?.flags['breaching:rd']) },
    on: {
      breach: function* (g, p) {
        return yield* rotaryTag({ g, p })
      },
    },
    abilities: activated({
      terms: rotaryOffer.terms!,
      side: 'corp', clicks: rotaryCost.clicks,
      need: g => needTag(g) ?? needCredits(rotaryCost.credits, g.corp.credits),
    }, (g, p, s) => [
      {
        kind: 'ability',
        ...rotaryOffer,
        exec: function* () {
          return yield* rotaryRule.resolve({ cost: 'credits', g, p },
            g.fund(s, rotaryCost.credits, { clicks: rotaryCost.clicks, reason: 'trash' }))
        },
      },
    ]),
  },
  methuselah: {
    mod: { mu },
    creditFor: runCredit,
    on: {
      runStart: orderAs(g => g.runner.hand.length ? undefined : 'unavailable', function* (g, p) {
        return yield* methuselahHardware({ g, p })
      }),
    },
  },
  touchstone: {
    turnLimits: [turnLimit('Event credit', g => g.flags['played:event'])],
    creditFor: runCredit,
    when: { played: firstEvent },
    on: {
      played: orderAs('fixed', function* (g, p) {
        p.marks.used = g.serial
        yield* credit(g, p)
      }),
    },
  },
}

const rotaryTag = ask({ card: 'rotary', choose: 'take-tag-for-extra-access' },
  ({ g, p }: CardContext) => {
    // A redirected breach can be on a different server from the run.
    const r = g.run!
    const size = r.flags['breaching:hq'] ? g.corp.hand.length : g.corp.deck.length
    const full = size <= 1 + r.extra + g.mod('access', undefined, 'runner') || g.mod('oneOtherAccess', undefined, 'corp')
    return g.yes('runner', msg('Take 1 tag for an additional access?'), p, full || r.accessLock ? 'accessLimit' : 'optional')
  },
  function* ({ g }, answer): Flow {
    if (answer) {
      return yield* rotaryRule.resolve({ cost: 'tag', g }, g.tag(1))
    }
  })

type RotaryProgress =
  | { g: Game; p: Piece; cost: 'credits' }
  | { g: Game; cost: 'tag' }
const rotaryRule = cardRule('rotary', function* (state: RotaryProgress): Flow {
  switch (state.cost) {
    case 'credits': {
      const { g, p } = state
      yield* g.trash(p)
      return
    }
    case 'tag': {
      const { g } = state
      grantAccess(g)
      return
    }
  }
}, { owns: child =>
  child.paying ? { cost: 'credits' } :
  child.tag ? { cost: 'tag' } :
  false })

const methuselahHardware = ask({ card: 'methuselah', choose: 'trash-hardware-for-hosted-credits' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Trash a hardware from your grip for 2 hosted credits'),
    g.runner.hand.filter((q) => is(q, 'hardware')),
    true,
    p,
    { purpose: 'trash' },
  ),
  function* ({ g, p }, t): Flow {
    if (t) {
      return yield* methuselahRule.resolve({ g, p }, g.trash(t))
    }
  })

const methuselahRule = cardRule('methuselah', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  g.store(p, 2)
}, child => child.trash)
