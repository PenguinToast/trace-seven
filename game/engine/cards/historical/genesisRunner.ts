import { hostedCredits } from '../shared/hostedCredits.ts'
import { stackSearch } from '../shared/stackSearch.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { isTagged } from '../../requirements.ts'
import { viruses, useVirus } from '../shared/viruses.ts'
import { abilityMode, duringRun, historicalModes, optionalWhen, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { boardCosts, describe, preventDamage, trashOneBadge } from '../../actionTerms.ts'
import { needEncounter, needUnused } from '../../activated.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { addCounters } from '../shared/counters.ts'
import { defineRDOrder, needAllCentrals, R } from '../shared/events.ts'
import { click, gain, load, source } from '../shared/gateway.ts'
import { derez, money, paid, pay, place } from '../shared/rig.ts'
import { corpLossPreview, replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card')
const targetBreakers = (g: Game) => g.rig.filter(t => t.faceup && g.subtype(t, 'icebreaker'))
const helpful = ask({ card: 'the_helpful_ai', choose: 'breaker' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose a breaker'), targetBreakers(g), false, p),
  function* ({ g }, t) {
    if (!t) return
    const m = t.marks
    m.turnStrength = (m.strengthTurn === g.serial ? m.turnStrength : 0) + 2
    m.strengthTurn = g.serial
  })
const helpfulRule = cardRule('the_helpful_ai', helpful, child => child.trash)

const plates = ask({ card: 'plascrete_carapace', choose: 'prevent-meat' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), Array.from(
    { length: Math.min(p.counters.power, g.flags['damage:meat']) + 1 },
    (_, i) => ({ value: i, ...labeled(i ? msg('Prevent {0}', i) : msg('Decline')),
      ...(i > 0 && { terms: preventDamage(i, { cost: msg('{0} power', i),
        ...(p.counters.power === i && { detail: trash }) }) }),
    })), p, 'preventDamage'),
  function* ({ g, p }, i) {
    if (!i) return
    g.flags['damage:meat'] -= i
    if (!addCounters(g, p, 'power', -i)) return yield* g.trash(p)
  })
const disrupt = ask({ card: 'disrupter', choose: 'reduce-trace' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: msg('Trace {0}', g.flags.trace),
    yes: trash, yesTerms: { effect: msg('Trace {0}', 0), cost: trash } }, p),
  function* ({ g, p }, yes) {
    if (yes) {
      g.flags.trace = 0
      yield* g.trashAsCost(p)
    }
  })
const secondRun = runOn('doppelganger')
const again = ask({ card: 'doppelganger', choose: 'extra-run' },
  ({ g, p }: CardContext) => g.yes(R, msg('Run a server?'), p),
  function* ({ g, p }, yes) {
    if (yes) {
      p.marks.used = g.serial
      return yield* secondRun(g, p)
    }
  })
const allNight = cardRule('all_nighter', function* ({ g, p }: CardContext) { g.changeClicks(R, 2, p) }, child => child.trash)
const retrieve = ask({ card: 'retrieval_run', choose: 'replace-breach' },
  ({ g, p }: CardContext) => g.pick(R, msg('Install a program from your heap?'),
    g.runner.discard.filter(t => t.card.type === 'program' && g.canInstall(t, Infinity)), true, p, { installDiscount: Infinity }),
  function* ({ g, p }, t) {
    if (t) {
      replaceBreach(g, p)
      return yield* g.install(t, undefined, Infinity)
    }
  })
function replacement(server: string, choice: (data: CardContext) => Flow): Definition {
  return {
    play: runAt(server),
    when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === server && !g.run!.flags.noBreach },
    on: { replaceBreach: function* (g, p) {
      if (!g.run!.flags.noBreach) return yield* choice({ g, p })
    } },
  }
}

const index = defineRDOrder('indexing', R, { inPlace: true })
const indexReplace = ask({ card: 'indexing', choose: 'replace-breach' },
  ({ g, p }: CardContext) => g.yes(R, msg('Reorder R&D instead of breaching it'), p),
  function* ({ g, p }, yes) {
    if (!yes) return
    replaceBreach(g, p)
    const top = g.corp.deck.slice(0, 5)
    g.lookAtTop('corp', top, { side: R, publicCount: true })
    yield* index({ g, top, source: p })
  })
const vampDrain = cardRule('vamp', function* ({ g, p, amount }: CardContext & { amount: number }) {
  g.gain('corp', -amount, p)
  return yield* g.tag(1)
}, child => child.paying)
const vampReplace = ask({ card: 'vamp', choose: 'replace-breach' },
  ({ g, p }: CardContext) => {
    const max = money(g, p), useful = Math.min(max, g.corp.credits)
    return g.choose(R, cardName(p), [
      { value: 'breach', mode: 'breach', ...labeled(msg('Breach HQ')) },
      ...Array.from({ length: max + 1 }, (_, i) => ({
        value: i, mode: i, ...labeled(joinMessages([msg('{0}₡', i), msg('{0} tag', +!!i)])),
        amountOffer: {
          value: i, preferred: i === useful, replaces: true,
          preview: i ? joinMessages([msg('Pay {0}₡', i), corpLossPreview(g, i), msg('Take 1 tag')]) : msg('Pay {0}₡', 0),
        },
      })),
    ], p)
  },
  function* ({ g, p }, i) {
    if (!i) return
    replaceBreach(g, p)
    if (i > 1) return yield* vampDrain.resolve({ g, p, amount: i - 1 }, pay(g, p, i - 1))
  })
const deep = ask({ card: 'deep_thought', choose: 'look' },
  ({ g, p }: CardContext) => g.yes(R, msg('Look at the top card'), p),
  function* ({ g }, yes) { if (yes) g.lookAtTop('corp', g.corp.deck.slice(0, 1), { side: R }) })
const replicate = stackSearch('replicator', ask({ card: 'replicator', choose: 'copy' },
  ({ g, p, t }: Target) => g.pick(R, msg('Reveal {0} and add it to your grip?', cardName(t)),
    g.runner.deck.filter(q => q.id === t.id), true, p),
  function* ({ g, p }, q) {
    if (q) {
      g.revealCards(R, [q], { by: p })
      g.move(q, 'other')
    }
    g.shuffle(R)
    if (q) g.move(q, 'hand')
  }))
const replicateSearch = ask({ card: 'replicator', choose: 'search' },
  ({ g, p, t }: Target) => g.yes(R, msg('Search your stack for a {0}', cardName(t)), p),
  function* (data, yes) { if (yes) return yield* replicate(data) })
const crescentus = cardRule('crescentus', function* ({ g, t }: Target) {
  if (t.rezzed) return yield* derez(g, t)
}, child => child.trash)
type Networking = CardContext & { network: 'remove' | 'pay' }
const returnNetworking = ask({ card: 'networking', choose: 'return-to-grip' },
  ({ g, p }: CardContext) => g.yes(R, {
    prompt: msg('Return a card to the grip'), yes: msg('{0}₡', 1),
  }, p), function* ({ g, p }, yes): Flow {
    if (yes) return yield* networking.resolve({ g, p, network: 'pay' }, pay(g, p, 1))
  })
const networking = cardRule('networking', function* ({ g, p, network }: Networking): Flow {
  if (network === 'pay') g.move(p, 'hand')
  else if (money(g, p)) return yield* returnNetworking({ g, p })
}, child => child.paying || child.event === 'removeTag')
const hall = ask({ card: 'new_angeles_city_hall', choose: 'prevent-tags' },
  ({ g, p }: CardContext) => {
    const tags = g.flags.incomingTags
    const max = Math.min(tags, Math.floor(money(g, p) / 2))
    const choices = Array.from({ length: max }, (_, i) => {
      const n = i + 1
      return { value: n, mode: n, ...labeled(joinMessages([msg('Prevent {0}', n), msg('{0}₡', 2 * n)])) }
    })
    return g.choose(R, cardName(p), [
      { value: 0, mode: 0, ...labeled(msg('Decline')) },
      ...suggestAmount(choices, max === tags && !isTagged(g) ? tags : undefined),
    ], p)
  },
  function* ({ g, p }, amount) {
    g.flags.incomingTags -= amount
    if (amount) return yield* pay(g, p, amount * 2)
  })
const mill: Effect = function* (g) { return yield* g.trashMany(g.corp.deck.slice(0, 1), 'corp') }

export const genesisRunner: Record<string, Definition> = {
  whizzard_master_gamer: { recurring: 3, creditFor: (_g, _p, purpose) => purpose === 'trash' },
  spinal_modem: {
    recurring: 2, mod: { mu: () => 1 },
    creditFor: (g, _p, purpose, t) => purpose === 'ability' && !!t && g.subtype(t, 'icebreaker'),
    when: { successfulTrace: duringRun }, on: { successfulTrace: function* (g, p) { return yield* g.damage(1, 'core', p) } },
  },
  imp: {
    spentVirus: (g, _p, t) => g.trash(t!, true),
    install: place(2, 'virus'),
    accessAbilities: (g, p, t) => viruses(g, p) > 0 && !needUnused(g, p) ? [{
      kind: 'choice', ...labeled(joinMessages([msg('Trash this card'), msg('{0} virus', 1)])), pickVerb: 'Trash',
      exec: function* () {
        p.marks.used = g.serial
        return yield* useVirus(g, p, 1, t)
      },
    }] : [],
  },
  the_helpful_ai: {
    mod: { link: () => 1 },
    abilities: paid({ effect: msg('+2 breaker strength'), cost: trash },
      (g, p) => helpfulRule.resolve({ g, p }, g.trashAsCost(p)),
      g => targetBreakers(g).length ? undefined : msg('No eligible program')),
  },
  plascrete_carapace: {
    install: place(4), paidPrevention: true,
    when: { beforeDamage: (g, p) => g.flags['damage:meat'] > 0 && p.counters.power > 0 },
    on: { beforeDamage: (g, p) => plates({ g, p }) },
  },
  vamp: replacement('hq', vampReplace),
  compromised_employee: {
    recurring: 1, creditFor: (_g, _p, purpose) => purpose === 'trace',
    when: { rez: (_g, _p, t) => t?.card.type === 'ice' }, on: { rez: gain(1) },
  },
  notoriety: { playRestriction: needAllCentrals, play: function* (g, p) { g.addToScore(p, R, 1) } },
  muresh_bodysuit: {
    firstDamage: 'meat',
    when: { beforeDamage: g => g.flags['attempt:meat'] === 1 && g.flags['damage:meat'] > 0 },
    on: { beforeDamage: function* (g) { g.flags['damage:meat']-- } },
  },
  dinosaurus: {
    when: { install: (g, p) => g.hosted(p).some(t => g.subtype(t, 'ai')) },
    on: { install: (g, p) => g.trashMany(g.hosted(p), 'game') },
    freeHostedMemory: true,
    hosts: { side: R, installed: true, limit: 1, accepts: c => c.subtypes.includes('icebreaker') && !c.subtypes.includes('ai') },
    programHost: (g, p, t) => g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai') && !g.hosted(p).length,
    mod: { strength: (_g, p, t) => t?.host === p ? 2 : 0 },
  },
  disrupter: { on: { beforeTrace: (g, p) => disrupt({ g, p }) } },
  doppelganger: {
    mod: { mu: () => 1 },
    when: { runEnd: (g, p) => !!g.run?.successful && !needUnused(g, p) },
    on: { runEnd: function* (g, p) {
      // A nested run may already have spent this turn’s use.
      if (!needUnused(g, p)) return yield* again({ g, p })
    } },
  },
  crescentus: {
    abilities: paid({ effect: msg('Derez'), cost: trash },
      (g, p) => crescentus.resolve({ g, p, t: g.run!.ice! }, g.trashAsCost(p)),
      g => needEncounter(g) ?? (g.run!.ice?.rezzed && g.run!.subs.length && g.run!.subs.every(s => s.broken)
        ? undefined : msg('Break all subroutines'))),
  },
  all_nighter: { abilities: click(describe(msg('Trash · gain 2 clicks'), { effect: msg('Gain {0} clicks', 2), ...boardCosts.trash }), undefined,
    (g, p) => allNight.resolve({ g, p }, g.trashAsCost(p))) },
  andromeda_dispossessed_ristie: { mod: { openingHand: () => 4 } },
  networking: { play: (g, p) => networking.resolve({ g, p, network: 'remove' }, g.removeTags(1, p)) },
  pheromones: {
    ai: { virus: { onSuccess: 'hq' } },
    recurringAmount: (g, p) => viruses(g, p),
    creditFor: g => duringRun(g) && g.run!.server === 'hq',
    when: { success: g => g.run!.server === 'hq' }, on: { success: place(1, 'virus') },
  },
  replicator: {
    when: { install: (_g, _p, t) => t?.card.type === 'hardware' },
    on: { install: (g, p, t) => replicateSearch({ g, p, t: t! }) },
  },
  kati_jones: {
    turnLimits: [turnLimit('Payout')],
    abilities: historicalModes(
      abilityMode('load', click(joinMessages([msg('Load'), msg('{0}₡', 3)]), undefined, load(3, 'click'), needUnused)),
      abilityMode('take', click(publicQuote((_g, p) => ({ effect: msg('Take {0}₡', p.counters.credit || 0), creditGain: true })), undefined,
        (g, p) => hostedCredits(g, p, { kind: 'cashOut' }), needUnused)),
    ),
  },
  retrieval_run: replacement('archives', retrieve),
  data_leak_reversal: {
    playRestriction: g => ['rd', 'hq', 'archives'].some(s => g.flags['success:' + s]) ? undefined : msg('Successful run'),
    abilities: click(msg('Trash a card from R&D'), trashOneBadge(msg('R&D')), mill,
      g => isTagged(g) ? undefined : msg('The Runner must be tagged.')),
  },
  indexing: replacement('rd', indexReplace),
  deep_thought: {
    ai: { virus: { onSuccess: 'rd' } },
    when: { success: g => g.run!.server === 'rd', turnStart: (g, p) => g.active === R && viruses(g, p) >= 3 },
    on: { success: place(1, 'virus'), turnStart: (g, p) => deep({ g, p }) },
  },
  new_angeles_city_hall: {
    when: { beforeTag: g => g.flags.incomingTags > 0 },
    on: {
      beforeTag: optionalWhen((g, p) => g.flags.incomingTags > 0 && money(g, p) >= 2, (g, p) => hall({ g, p })),
      steal: (g, p) => g.trash(p),
    },
  },
}
