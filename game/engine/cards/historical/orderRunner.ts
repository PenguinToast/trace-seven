import { type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { boardCosts, preventDamage, trashOneBadge } from '../../actionTerms.ts'
import { activated, needCounter } from '../../activated.ts'
import { cardName, joinMessages, labeled, msg, opaque } from '../../messages.ts'
import { pointValue } from '../../playerStats.ts'
import { unusedMemory } from '../../memory.ts'
import { addCounters } from '../shared/counters.ts'
import { needVirus, useVirus, viruses } from '../shared/viruses.ts'
import { R, C } from '../shared/events.ts'
import { click, gain, ownerTurn, source } from '../shared/gateway.ts'
import { place, turn } from '../shared/rig.ts'
import { replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { abilityDisplay } from '../shared/abilityDisplay.ts'

const draw: Effect = g => g.draw(R, 1)
const drawThree: Effect = g => g.draw(R, 3)
const trash = msg('Trash this card')
const maxx = cardRule('maxx_maximum_punk_rock', ({ g }: CardContext) => g.draw(R, 1), child => child.trash)
const destroy = ask({ card: 'wanton_destruction', choose: 'spend-clicks' },
  ({ g, p }: CardContext) => g.choose(R, msg('Trash from HQ'), [
    { value: -1, ...labeled(msg('Breach HQ')) },
    ...Array.from({ length: g.runner.clicks + 1 }, (_, n) => {
      const count = Math.min(n, g.corp.hand.length)
      const preview = count ? msg('{0}[click] · Trash {1} at random', n, count)
        : joinMessages([msg('{0}', opaque(n + '[click]')), msg('Trash {0} from HQ', 0)])
      return {
        value: n, ...labeled(n === 1 ? msg('{0} click', n) : msg('{0} clicks', n)),
        amountOffer: { value: n, preferred: n === Math.min(g.runner.clicks, g.corp.hand.length), preview, replaces: true },
      }
    }),
  ], p),
  function* ({ g, p }, i) {
    if (!i) return
    replaceBreach(g, p)
    const n = i - 1
    g.spendClicks(R, n, p)
    const hand = [...g.corp.hand], chosen: Piece[] = []
    while (chosen.length < n && hand.length) chosen.push(...hand.splice(g.random(hand.length), 1))
    return yield* g.trashMany(chosen, C)
  })
const cutlery = (id: string, type: string): Definition => ({
  play: runOn(id),
  when: { fullBreak: (g, p) => source(g, p) && !g.run!.flags.cutlery && g.subtype(g.run!.ice!, type) },
  on: { fullBreak: function* (g) {
    g.run!.flags.cutlery = 1
    const ice = g.run!.ice!
    if (ice.zone === 'installed') return yield* g.trash(ice)
  } },
})
const archivesKey = (g: Game) => g.serial * 10000 + g.flags['breach:archives']
const exclude = ask({ card: 'archives_interface', choose: 'remove-instead' },
  ({ g, p, t }: CardContext & { t: Piece }) => g.yes(R, {
    prompt: msg('Remove {0} from the game?', t.faceup ? cardName(t) : msg('a facedown card')),
    knownTarget: t.faceup ? t.id : undefined,
  }, p),
  function* ({ g, p, t }, yes) {
    if (!yes) return
    const key = archivesKey(g)
    if (p.id === 'reboot_archives_interface')
      p.marks.removed = p.marks.breach === key ? p.marks.removed + 1 : 1
    p.marks.breach = key
    g.removeFromGame(t)
  })
const chopBonus = ask({ card: 'chop_bot_3000', choose: 'bonus' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), [
    { value: 'draw', ...labeled(msg('Draw 1 card')) }, { value: 'remove', ...labeled(msg('Remove 1 tag')) },
  ], p), ({ g, p }, i) => i ? g.removeTags(1, p) : g.draw(R, 1))
const chop = cardRule('chop_bot_3000', chopBonus, child => child.trash)
const chopCard = ask({ card: 'chop_bot_3000', choose: 'sacrifice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash'), g.rig.filter(t => t !== p), true, p, { purpose: 'trash' }),
  function* ({ g, p }, t) { if (t) return yield* chop.resolve({ g, p }, g.trashAsCost(t)) })
const human: Effect = function* (g, p, t) { if (t) g.gain(R, Math.max(0, pointValue(g, t)), p) }
const badPub = abilityDisplay({ effect: msg('{0} bad publicity', 1), cost: trash }, 4)
const report = cardRule('investigative_journalism', ({ g }: CardContext) => g.badPublicity(1), child => child.trash)
const damage = (g: Game) => ['net', 'meat', 'core'].map(type => 'damage:' + type).find(k => g.flags[k] > 0)
const clone = cardRule('sacrificial_clone', function* ({ g, p, key, lose }: CardContext & { key: string; lose: boolean }): Flow {
  if (lose) {
    g.gain(R, -g.runner.credits, p)
    return yield* g.removeTags(g.runner.tags, p)
  }
  g.flags[key] = 0
  const rig = g.rig.filter(t => t.faceup && (t.card.type === 'hardware' || t.card.type === 'resource' && !g.subtype(t, 'virtual')))
  return yield* clone.resolve({ g, p, key, lose: true }, g.trashMany([...rig, ...g.runner.hand], R))
}, child => child.trash)
const cloneShield = ask({ card: 'sacrificial_clone', choose: 'prevent-all' },
  ({ g, p, key }: CardContext & { key: string }) => g.yes(R, { prompt: cardName(p),
    yesTerms: preventDamage(g.flags[key], { cost: trash, detail: msg('Lose your grip, hardware, non-virtual resources, credits and tags') }),
  }, p, 'preventDamage'),
  function* ({ g, p, key }, yes) { if (yes) return yield* clone.resolve({ g, p, key, lose: false }, g.trashAsCost(p)) })
const breed = ask({ card: 'virus_breeding_ground', choose: 'move-counter' },
  ({ g, p }: CardContext) => g.pick(R, msg('Move virus counters'),
    [...g.rig, ...g.installed(C), g.runner.identity, g.corp.identity].filter(t => t !== p && viruses(g, t) > 0), false, p),
  function* ({ g, p }, t) { if (t) { addCounters(g, p, 'virus', -1); addCounters(g, t, 'virus', 1, p) } })
const recover = ask({ card: 'uninstall', choose: 'return-to-grip' },
  ({ g, p }: CardContext) => g.pick(R, msg('Return a card to the grip'),
    g.rig.filter(t => t.faceup && (t.card.type === 'program' || t.card.type === 'hardware')), false, p),
  function* ({ g }, t) { if (t) return yield* g.uninstall(t, 'hand') })
const dodge = ask({ card: 'qianju_pt', choose: 'lose-click' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: cardName(p), yesTerms: { effect: msg('Prevent 1 tag'), cost: msg('Lose 1 click') } }, p),
  function* ({ g, p }, yes) {
    if (!yes) return
    g.changeClicks(R, -1, p)
    const marks = g.runner.identity.marks
    marks.shields = marks.preventNextTag === g.serial ? marks.shields + 1 : 1
    marks.preventNextTag = g.serial
  })

export const orderRunner: Record<string, Definition> = {
  edward_kim_humanitys_hammer: {
    when: { access: (g, p, t) => t?.card.type === 'operation' && p.marks.used !== g.serial },
    on: { access: function* (g, p, t) { p.marks.used = g.serial; if (t!.zone !== 'discard') return yield* g.trash(t!, true) } },
  },
  maxx_maximum_punk_rock: {
    runnerPayoff: { draw: true },
    ...turn((g, p) => maxx.resolve({ g, p }, g.trashMany(g.runner.deck.slice(0, 2), R))),
  },
  valencia_estevez_the_angel_of_cayambe: { on: { setup: g => g.badPublicity(1, 'initial') } },
  amped_up: { play: function* (g, p) { g.changeClicks(R, 3, p); return yield* g.damage(1, 'core', p, true) } },
  ive_had_worse: { play: drawThree, when: { selfTrash: (g, p) => p.zone === 'discard' && !!p.marks.damage && !g.flags.coreDamage }, trash: drawThree },
  itinerant_protesters: { mod: { opposingHandSize: g => -(g.corp.badPub + g.mod('extraBadPub')) } },
  showing_off: { play: runAt('rd'), mod: { accessBottom: (g, p) => +(source(g, p) && !!g.run?.successful) } },
  wanton_destruction: { play: runAt('hq'), when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'hq' },
    on: { replaceBreach: (g, p) => destroy({ g, p }) } },
  day_job: { extraPlayClicks: 3, play: gain(10) },
  forked: cutlery('forked', 'sentry'),
  knifed: cutlery('knifed', 'barrier'),
  spooned: cutlery('spooned', 'code gate'),
  gravedigger: {
    when: { trash: (_g, _p, t) => t?.owner === C && !!t.marks.fromInstalled }, on: { trash: place(1, 'virus') },
    abilities: click({ effect: msg('Trash the top card of R&D'), ...boardCosts.counter(1, 'virus') }, trashOneBadge(msg('R&D')),
      (g, p) => useVirus(g, p, 1), (g, p) => needVirus(g, p)),
    spentVirus: g => g.trashMany(g.corp.deck.slice(0, 1), C),
  },
  hivemind: { install: place(1, 'virus'), sharesViruses: true },
  progenitor: { freeHostedMemory: true, protectsVirus: true,
    hosts: { side: R, installed: true, limit: 1, accepts: t => t.type === 'program' && t.subtypes.includes('virus') },
    programHost: (g, p, t) => t.card.type === 'program' && g.subtype(t, 'virus') && !g.hosted(p).length },
  archives_interface: {
    declineRest: { timing: 'beforeArchivesAccess', since: 6, quick: { action: 'remove', question: 'remove-instead' } },
    when: { beforeArchivesAccess: (g, p, t) => !!t && (p.marks.breach !== archivesKey(g) ||
      p.id === 'reboot_archives_interface' && p.marks.removed < 3) },
    on: { beforeArchivesAccess: function* (g, p, t) { if (t?.zone === 'discard') return yield* exclude({ g, p, t }) } },
  },
  chop_bot_3000: {
    runnerPayoff: { draw: true },
    ...turn((g, p) => chopCard({ g, p })),
  },
  memstrips: { mod: { virusMemory: () => 3 } },
  vigil: {
    runnerPayoff: { draw: true },
    mod: { mu: () => 1 }, when: { turnStart: g => g.active === R && g.corp.hand.length === g.handSize(C) },
    on: { turnStart: draw },
  },
  human_first: { on: { score: human, steal: human } },
  investigative_journalism: { playRestriction: g => (g.corp.badPub + g.mod('extraBadPub')) ? undefined : msg('{0} bad publicity', 1),
    abilities: activated(badPub.action, (g, p) => [{ kind: 'ability', ...badPub.offer(g, p), exec: function* () {
      g.spendClicks(R, 4, p)
      return yield* report.resolve({ g, p }, g.trashAsCost(p))
    } }]) },
  sacrificial_clone: { paidPrevention: true, when: { beforeDamage: g => !!damage(g) },
    on: { beforeDamage: (g, p) => cloneShield({ g, p, key: damage(g)! }) } },
  stim_dealer: turn(function* (g, p) {
    if (p.counters.power >= 2) {
      addCounters(g, p, 'power', -p.counters.power)
      return yield* g.damage(1, 'core', p, true)
    }
    addCounters(g, p, 'power')
    g.changeClicks(R, 1, p)
  }),
  virus_breeding_ground: { ...turn(place(1, 'virus')),
    abilities: click(msg('Move virus counters'), msg('Move'), (g, p) => breed({ g, p }), (_g, p) => needCounter(p, 'virus')) },
  uninstall: { play: (g, p) => recover({ g, p }) },
  qianju_pt: { when: { turnStart: ownerTurn },
    on: { turnStart: function* (g, p) { if (g.runner.clicks) return yield* dodge({ g, p }) } } },
  data_folding: { when: { turnStart: g => g.active === R && unusedMemory(g) >= 2 }, on: { turnStart: gain(1) } },
}
