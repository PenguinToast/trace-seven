import { duringRun, type CardContext, type Definition, type Game, type Piece } from '../../api.ts'
import { activated, needCounter } from '../../activated.ts'
import { abilityOffer } from '../../actionTerms.ts'
import { needIce, needIceType } from '../../breakRequirements.ts'
import { ask, cardRule } from '../../effects.ts'
import { installFee } from '../../installPlan.ts'
import { counter } from '../../logMessages.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { needPayment, sourcedReason } from '../../requirements.ts'
import { central } from '../../state.ts'
import { addCounters } from '../shared/counters.ts'
import { canInstallFromDiscard } from '../shared/events.ts'
import { breaker, customBreak } from '../shared/ice.ts'
import { pay, paid } from '../shared/rig.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'

// The fee belongs to the individual breaker installation and applies only
// once per successful run, regardless of how many subroutines it broke.
function taxed(rate: Definition, amount: number): Definition {
  return {
    ai: { successfulBreakLoss: amount },
    breaker: {
      ...rate.breaker!,
      onBreak: function* (g, p) {
        g.run!.flags[p.uid] = 1
      },
    },
    when: { runEnd: (g, p) => !!g.run?.successful && !!g.run.flags[p.uid] },
    on: {
      runEnd: function* (g, p) {
        g.gain('runner', -Math.min(amount, g.runner.credits), p)
      },
    },
  }
}

// Each new installation has four independent opportunities. A pump spends
// one too. All subsequent activations in the same run remain legal.
const trail = (g: Game) => 'usedOn:' + (central(g.run!.server) ? g.run!.server : 'remote')
const blocked = (g: Game, p: Piece, key: string) =>
  !!p.marks[key] && !(duringRun(g) && g.run!.flags[key + p.uid])
const trailUse: Definition['programUse'] = {
  blocked: (g, p) => ['hq', 'rd', 'archives', 'remote'].filter(site => blocked(g, p, 'usedOn:' + site)),
  allowed: (g, p) => duringRun(g) && !blocked(g, p, trail(g)),
  used(g, p) {
    p.marks[trail(g)] = g.run!.flags[trail(g) + p.uid] = 1
  },
}

const virus = counter(1, 'virus')
const placeVirus = msg('Place {0}', virus)
function* infect({ g, p, ice }: CardContext & { ice: Piece }) {
  if (ice.zone === 'installed') addCounters(g, ice, 'virus', 1, p)
}
const moha = cardRule('reboot_moha', infect, { owns: child => child.paying })
const raga = cardRule('reboot_raga', infect, { owns: child => child.paying })
const dvesha = cardRule('reboot_dvesha', infect, { owns: child => child.paying })
function klesha(add: typeof moha, type: string, mark: number, pumpCost: number, pump: number): Definition {
  return {
    ...breaker(type, 0, 1, pumpCost, pump),
    ai: { infectToBreak: mark },
    breakTarget(g, p, ice) {
      const missing = needCounter(ice, 'virus')
      if (missing) return sourcedReason(g, missing, ice, p)
    },
    abilities: paid(
      publicQuote(g => ({
        cost: msg('{0}₡', mark),
        effect: g.run?.ice?.rezzed ? joinMessages([placeVirus, cardName(g.run.ice)]) : placeVirus,
      })),
      (g, p) => add.resolve({ g, p, ice: g.run!.ice! }, pay(g, p, mark)),
      (g, p, _side, phase) => needIce(g, phase) ?? needIceType(g, type) ?? needPayment(g, 'runner', mark, 'ability', p),
    ),
  }
}
const vipaka = optionalQuestion({ card: 'reboot_vipaka', choose: 'install' }, {
  ready: canInstallFromDiscard,
  offer: ({ g, p }) =>
    g.yes(
      'runner',
      {
        prompt: cardName(p),
        yesTerms: {
          effect: msg('Install'),
          cost: msg('{0}₡', installFee(g, p)),
        },
      },
      p,
    ),
  resolve: function* ({ g, p }, yes) {
    if (yes) return yield* g.install(p)
  },
})
const removeVipaka = abilityOffer({ effect: msg('Trash this card') }, 1)

const installed = (g: Game) => [...g.installed('runner'), ...g.installed('corp')]
const infected = (g: Game) => installed(g).filter(t => t.counters.virus > 0)
const p3triDiscount = ask(
  { card: 'reboot_p3tri', choose: 'install-discount' },
  ({ g, p, discount }: CardContext & { discount: number }) =>
    g.pick(
      'runner',
      joinMessages([msg('−{0}', virus), msg('Install with a discount of 2')]),
      infected(g),
      g.money('runner', 'install', p) >= installFee(g, p, discount - 2),
      p,
    ),
  function* ({ g, p, discount }, target) {
    p.marks.discount = target ? 2 : 0
    if (target) addCounters(g, target, 'virus', -1, p)
    return yield* g.install(p, undefined, discount)
  },
)
const place = ask(
  { card: 'reboot_p3tri', choose: 'virus' },
  ({ g, p }: CardContext) => g.pick('runner', placeVirus, installed(g), false, p),
  function* ({ g, p }, t) {
    if (t) addCounters(g, t, 'virus', 1, p)
  },
)
const afterTrash = cardRule('reboot_p3tri', place, { owns: child => child.trash })

export const runnerBreakers: Record<string, Definition> = {
  reboot_sniper: {
    ...breaker('sentry', 1, 1, 3, 1),
    ai: { eventStrength: 3 },
    strength: g => (duringRun(g) && g.run!.source?.card.type === 'event' && g.subtype(g.run!.source, 'run') ? 3 : 0),
  },
  reboot_walrus: {
    ...breaker('barrier', 3, 999, 1, 1),
    ai: { powerBreakTypes: { types: ['ap', 'destroyer'], initial: 2 } },
    install: function* (g, p) {
      g.loadCounters(p, 'power', 2, 'install')
    },
    pumpTarget: (g, p, ice) =>
      g.subtype(ice, 'barrier') || (p.counters.power > 0 && (g.subtype(ice, 'ap') || g.subtype(ice, 'destroyer'))),
    abilities: customBreak(
      g => needIceType(g, 'ap') && needIceType(g, 'destroyer'),
      1,
      (_g, p) => needCounter(p, 'power'),
      counter(1, 'power'),
      function* (g, p) {
        g.spendBreakCounter(p, 'power')
      },
    ),
  },
  reboot_gemon: taxed(breaker('barrier', 0, 1, 2, 3), 2),
  reboot_maron: taxed(breaker('code gate', 1, 1, 1, 2), 3),
  reboot_lamis: taxed(breaker('sentry', 1, 2, 1, 1), 2),
  reboot_trailblazer: { ...breaker('sentry', 1, 1, 1, 1), programUse: trailUse },
  reboot_moha: klesha(moha, 'code gate', 2, 2, 2),
  reboot_raga: klesha(raga, 'sentry', 4, 1, 2),
  reboot_dvesha: klesha(dvesha, 'barrier', 3, 1, 1),
  reboot_spite: {
    ai: { weakenInfected: true },
    mod: { mu: () => 1, strength: (_g, _p, ice) => (ice?.card.type === 'ice' ? -(ice.counters.virus || 0) : 0) },
    on: {
      purge: function* (g, p) {
        if (g.corp.credits) g.gain('corp', -1, p)
      },
    },
  },
  reboot_vipaka: {
    ai: { strengthenSubtype: 'klesha' },
    discardTriggers: ['score'],
    when: { score: (_g, p) => p.zone === 'discard' },
    on: { score: vipaka },
    mod: { strength: (g, _p, t) => +(!!t && g.subtype(t, 'icebreaker') && g.subtype(t, 'klesha')) },
    abilities: activated({ side: 'corp', clicks: 1, terms: removeVipaka.terms! }, (g, p) => [
      {
        kind: 'ability',
        ...removeVipaka,
        pickVerb: 'Trash',
        singleClick: true,
        exec: function* () {
          g.spendClicks('corp', 1, p)
          return yield* g.trash(p)
        },
      },
    ]),
  },
  reboot_p3tri: {
    ai: { trashToInfect: true },
    mod: { mu: () => 1 },
    cost: (g, p) => -(p.marks.discount ?? (infected(g).length ? 2 : 0)),
    installDiscount: (g, p, discount) =>
      p.marks.discount === undefined && infected(g).length ? p3triDiscount({ g, p, discount }) : undefined,
    abilities: paid(
      { cost: msg('Trash this card'), effect: placeVirus },
      (g, p) => afterTrash.resolve({ g, p }, g.trashAsCost(p)),
      (g, p) => (installed(g).some(t => t !== p) ? undefined : msg('No eligible installed card')),
    ),
  },
}
