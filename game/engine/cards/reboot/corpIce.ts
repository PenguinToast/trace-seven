import { flip } from './flip.ts'
import { type CardContext, type Definition, type Game, duringRun } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { abilityCost } from '../shared/abilityRules.ts'
import { risk } from '../../encounterData.ts'
import { ruleIndex } from '../../ruleIndex.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { needCards } from '../../activated.ts'
import { isTagged, tagCount } from '../../requirements.ts'
import { copySub } from '../historical/iceSanSan.ts'
import { forfeiture } from '../shared/forfeiture.ts'
import { traced } from '../historical/traced.ts'
import { atStart } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { adv, arrow, bounce, click, core, customBreak, defenses, end, eSubs, gain, gainThen, loss, mayDraw, net, payEnd, payOr, selfTrash, tag, when } from '../shared/ice.ts'

const installed = (g: Game, type: string) => g.installed('runner').some(p => p.faceup && g.subtype(p, type))

const bouncerSubs = [gain(2), end]
const vulcanPass = { flipIfFullyBroken: 'reboot_mind_maze' }
const bouncer = cardRule('reboot_bouncer', ({ g, p }: CardContext) =>
  g.fireSub(p, ruleIndex().printedRows(p.card, bouncerSubs)[1]), child => child.mechanic === 'subroutine')

const angler = cardRule('reboot_anglerfish', function* ({ g, p }: CardContext) {
  if (p.zone === 'installed') g.placeAdvancement(p, 1, p)
}, child => child.damage)
const snicker = cardRule('reboot_snickerdoodle', ({ g, p }: CardContext) => selfTrash(g, p), child => child.tag)
const grip = msg('Trash a card from the grip')
const thicket = ask({ card: 'reboot_thicket', choose: 'grip' },
  ({ g, p }: CardContext) => g.pick('runner', grip, g.runner.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t) { if (t) return yield* g.trashAsCost(t) })

const talent = ask({ card: 'reboot_talent_scout', choose: 'tag' },
  ({ g, p }: CardContext) => g.choose('runner', cardName(p), [
    { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
    { value: 'tag', ...labeled(msg('Take 1 tag')), subEffect: { tag: true } },
  ], p, 'mode'),
  function* ({ g, p }, i) {
    if (i) return yield* g.tag(1, true, p)
    g.endRun()
  })
const redCarpet = ask({ card: 'reboot_red_carpet', choose: 'toll' },
  ({ g, p, n }: CardContext & { n: number }) => g.choose('runner', cardName(p), [
    { value: 'pay', ...labeled(msg('Pay {0}₡', n)), creditCost: n },
    { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
  ], p, 'mode'),
  function* ({ g, n }, i) {
    if (!i) return yield* g.fund('runner', n)
    g.endRun()
  })
const signal = cardRule('reboot_almenara', ({ g, p }: CardContext) => g.tag(1, false, p), child => child.paying)
const tagCost = abilityCost(1)
const almenara = optionalQuestion({ card: 'reboot_almenara', choose: 'tag' }, {
  ready: d => d.p.counters.power > 0 && tagCost.ready(d),
  offer: ({ g, p }) => g.yes('corp', { prompt: cardName(p), yesTerms: {
    effect: msg('Give 1 tag'), cost: joinMessages([L.counter(1, 'power'), tagCost.cost]),
  } }, p),
  resolve: function* (d, yes) {
    if (!yes) return
    addCounters(d.g, d.p, 'power', -1)
    return yield* signal.resolve(d, tagCost.pay(d))
  },
})

export const rebootCorpIce: Record<string, Definition> = {
  reboot_waldemar_1_0: {
    iceBreakCost: -1, previewSubs: [end], printedSubs: [],
    subs: g => eSubs(Math.min(6, defenses(g).filter(t => t.rezzed && g.subtype(t, 'bioroid')).length)),
  },
  reboot_anglerfish: {
    ai: { advancedEncounterDamage: 1 },
    advanceable: true,
    encounter: function* (g, p) {
      if (!adv(p, g)) return
      if (adv(p)) addCounters(g, p, 'advancement', -adv(p))
      return yield* g.damage(1, 'net', p)
    },
    subs: [arrow(risk({ damage: 1 }, (g, p) => angler.resolve({ g, p }, g.damage(1, 'net', p))), child => !!child.card)],
  },
  reboot_snickerdoodle: {
    subs: [gainThen(3, mayDraw()), arrow(risk({ tag: true, selfTrash: true },
      (g, p) => snicker.resolve({ g, p }, g.tag(1, false, p))), child => !!child.card || child.trash)],
  },
  reboot_bouncer: {
    ai: { stopOnRezUnless: 'fracter' },
    rez: when(g => duringRun(g) && !installed(g, 'fracter'),
      (g, p) => bouncer.resolve({ g, p }, g.fireSub(p, ruleIndex().printedRows(p.card, bouncerSubs)[0]))),
    subs: bouncerSubs,
  },
  reboot_kwolek: {
    ai: { rezDiscountIfInstalled: { side: 'runner', subtype: 'fracter', amount: 4 }, strengthIfRig: { subtype: 'ai', amount: 4 } },
    noBypass: true, cost: g => installed(g, 'fracter') ? -4 : 0,
    strength: g => installed(g, 'ai') ? 4 : 0, subs: [end],
  },
  reboot_vulcan_1_0: {
    ai: { passIce: vulcanPass },
    iceBreakCost: -1, subs: [core(), core()],
    when: { passIce: (g, p, t) => t === p && g.run?.lastEncountered === p.marks &&
      !!g.run.subs.length && g.run.subs.every(s => s.broken) },
    on: { passIce: function* (g, p) { flip(g, p, vulcanPass.flipIfFullyBroken) } },
  },
  reboot_mind_maze: { front: 'reboot_vulcan_1_0', strength: g => -g.runner.hand.length, subs: [end] },
  reboot_caterpillar: {
    rez: function* (g, p) { g.loadCounters(p, 'power', 3, 'rez') },
    ...atStart(function* (g, p) {
      if (p.counters.power) addCounters(g, p, 'power', -1)
      if (!p.counters.power) flip(g, p, 'reboot_monarch')
    }), subs: [loss(1)],
  },
  reboot_monarch: { front: 'reboot_caterpillar', cannotLower: true, subs: [net(1), end, net(1)] },
  reboot_thicket: {
    ai: { gripPerBreak: 1 },
    abilities: customBreak('all', 1, {
      need: (g, p) => g.run?.ice !== p ? msg('Breaking is prevented.') : undefined,
      cost: g => needCards(g.runner.hand, msg('Grip')),
    }, grip, (g, p) => thicket({ g, p })),
    subs: [end, end],
  },
  reboot_talent_scout: {
    ai: { endOrTag: { clickSub: 1 } },
    when: { turnStart: g => g.active === 'corp' && isTagged(g) },
    on: { turnStart: function* (g, p) { flip(g, p, 'reboot_red_carpet') } },
    subs: [arrow(risk({ end: 'conditional', tag: true }, function* (g, p) {
      if (g.mod('preventTagCost')) g.endRun()
      else return yield* talent({ g, p })
    }), child => child.choice === 'tag' || child.tag), click],
  },
  reboot_red_carpet: {
    ai: { endOrTagCost: true },
    front: 'reboot_talent_scout',
    subs: [tag(), tag(), arrow(risk({ end: 'conditional' }, function* (g, p) {
      const n = tagCount(g)
      if (g.money('runner') < n) g.endRun()
      else return yield* redCarpet({ g, p, n })
    }), child => child.choice === 'toll' || child.paying)],
  },
  reboot_foxtrot: {
    ai: { eventIceFace: 'reboot_blockade' },
    when: { runStart: (g, p) => g.run?.server === p.server && g.run?.source?.card.type === 'event' && g.subtype(g.run.source, 'run') },
    on: { runStart: function* (g, p) { flip(g, p, 'reboot_blockade') } },
    ...traced('reboot_foxtrot',
      { base: 4, consequenceMessage: msg('Give 1 tag'), success: tag() },
      { base: 3, consequenceMessage: L.damage(2, 'meat'), success: risk({ damage: 2 }, (g, p) => g.damage(2, 'meat', p)) }),
  },
  reboot_blockade: { front: 'reboot_foxtrot', subs: [end, end, end] },
  reboot_kyuudoka: { ...forfeiture('reboot_kyuudoka'), ai: { forfeitToRez: true }, subs: [mayDraw(), net(1), net(1), end] },
  reboot_anklebiter: { rez: g => g.badPublicity(1), subs: [bounce, end] },
  reboot_curator: {
    ai: { loseClickOrEnd: true },
    encounter: function* (g) {
      if (duringRun(g)) g.run!.flags.assetTrashTax = (g.run!.flags.assetTrashTax || 0) + 2
    },
    subs: [risk({ end: 'conditional' }, function* (g, p) {
      if (g.runner.clicks) g.changeClicks('runner', -1, p)
      else g.endRun()
    })],
  },
  reboot_tenuki: { copySubtype: 'ap', subs: [copySub] },
  reboot_mastiff: { ai: { tollPerSub: 1 }, subs: [1, 2, 3].map(i => payOr('reboot_mastiff', i, 1, 'net1')) },
  reboot_tulpa: { ai: { strengthOnClickLoss: 2 }, tracksRunClickLoss: true, strength: g => g.run?.flags.clickLost ? 2 : 0, subs: [end] },
  reboot_almenara: {
    ai: { passPowerTagCost: tagCost.amount },
    rez: function* (g, p) { g.loadCounters(p, 'power', 1, 'rez') },
    when: { passIce: (_g, p, t) => p === t },
    on: { passIce: almenara }, subs: [end],
  },
  reboot_billboard: {
    ai: { rezDiscountIfInstalled: { side: 'corp', subtype: 'advertisement', amount: 2 } },
    cost: g => g.installed('corp').some(t => t.rezzed && g.subtype(t, 'advertisement')) ? -2 : 0,
    subs: [gainThen(1, end)],
  },
  reboot_doublespeak: {
    ai: { breakRequires: 'decoder' },
    rez: g => g.badPublicity(1), mod: { preventBreak: (g, p, t) => +(t === p && !installed(g, 'decoder')) },
    ...traced('reboot_doublespeak', { base: 6, consequenceMessage: msg('End the run'), success: end }),
  },
  reboot_bowstring: { ai: { tollPerSub: 3 }, replacesForfeit: true, subs: [payEnd('reboot_bowstring', 1, 3)] },
}
