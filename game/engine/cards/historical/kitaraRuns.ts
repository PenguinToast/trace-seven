import { enforceMemory } from '../../memory.ts'
import { optionalWhen, type CardContext, type Definition, type Flow, type Game, type Piece, type Effect } from '../../api.ts'
import { activated, needUnused } from '../../activated.ts'
import { cardRule, ask } from '../../effects.ts'
import { cardName, msg, labeled, joinMessages } from '../../messages.ts'
import { counter, runner } from '../../logMessages.ts'
import { needPayment } from '../../requirements.ts'
import { central } from '../../state.ts'
import { immuneToTrash } from '../../pieces.ts'
import { redirectRun } from '../../run.ts'
import { abilityDisplay } from '../shared/abilityDisplay.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { C, R, ability } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts, remote } from '../shared/events.ts'
import { expose } from '../shared/expose.ts'
import { source } from '../shared/gateway.ts'
import { mayGain } from '../shared/optionalRewards.ts'
import { click } from '../shared/rig.ts'
import { runOn, replaceBreach } from '../shared/runs.ts'
import { stackSearch } from '../shared/stackSearch.ts'
import { viruses } from '../shared/viruses.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card'),
  noTarget = msg('No eligible card')
const activate = abilityDisplay(msg('Turn faceup'), 2)
const assimilate = ask(
  { card: 'assimilator', choose: 'faceup' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Turn faceup'),
      g.rig.filter(t => !t.faceup),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (!t) return
    t.faceup = true
    g.logBoard({ kind: 'flip', uid: t.uid }, runner(cardName(t)), p)
    if (t.card.type === 'event') return yield* g.trash(t)
    const conflicts = g.rig.filter(
      q =>
        q !== t &&
        q.faceup &&
        ((t.card.unique && q.id === t.id) || (g.subtype(t, 'console') && g.subtype(q, 'console'))),
    )
    if (conflicts.length) return yield* g.trashMany(conflicts, 'game')
  },
)
const wuRule = cardRule(
  'kabonesa_wu_netspace_thrillseeker',
  function* ({ g, p, t }: CardContext & { t?: Piece }): Flow {
    if (t) {
      if (t.zone === 'installed') t.marks.wu = g.serial
    } else if (g.rig.some(t => t.marks.wu === g.serial)) return yield* wuExpire({ g, p })
  },
  child => child.install || child.uninstall,
)
const wu = stackSearch(
  'kabonesa_wu_netspace_thrillseeker',
  ask(
    { card: 'kabonesa_wu_netspace_thrillseeker', choose: 'install' },
    ({ g, p }: CardContext) =>
      g.pick(
        R,
        msg('Install'),
        g.runner.deck.filter(t => t.card.type === 'program' && !g.subtype(t, 'virus') && g.canInstall(t, 1)),
        true,
        p,
        { installDiscount: 1 },
      ),
    function* ({ g, p }, t) {
      if (t) g.move(t, 'other')
      g.shuffle(R)
      if (t) return yield* wuRule.resolve({ g, p, t }, g.install(t, undefined, 1))
    },
  ),
)
const wuExpire = ask(
  { card: 'kabonesa_wu_netspace_thrillseeker', choose: 'remove' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Remove from game'),
      g.rig.filter(t => t.marks.wu === g.serial),
      false,
      p,
    ),
  function* (d, t): Flow {
    if (t) return yield* wuRule.resolve(d, d.g.uninstall(t, 'removed'))
  },
)
const named = ['sentry', 'code gate', 'barrier']
const wariRule = cardRule(
  'wari',
  function* (d: CardContext & { t?: Piece; type?: string }): Flow {
    if (!d.t) return yield* wariType(d)
    if (d.g.flags['exposedBy:' + d.t.uid] === d.g.serial && d.g.subtype(d.t, d.type!))
      return yield* d.g.uninstall(d.t, 'hand')
  },
  child => child.trash || child.mechanic === 'expose' || child.event === 'expose',
)
const wariIce = ask(
  { card: 'wari', choose: 'ice' },
  ({ g, p }: CardContext & { type: string }) =>
    g.pick(
      R,
      msg('Expose'),
      g.servers.flatMap(s => s.ice.filter(t => !t.rezzed)),
      false,
      p,
    ),
  function* (d, t): Flow {
    if (t) {
      delete d.g.flags['exposedBy:' + t.uid]
      return yield* wariRule.resolve({ ...d, t }, expose(d.g, d.p, t))
    }
  },
)
const wariType = ask(
  { card: 'wari', choose: 'type' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [msg('Sentry'), msg('Code gate'), msg('Barrier')].map((m, i) => ({ ...labeled(m), value: named[i] })),
      p,
    ),
  function* (d, i): Flow {
    return yield* wariIce({ ...d, type: named[i] })
  },
)
const wari = ask(
  { card: 'wari', choose: 'use' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: cardName(p), yesTerms: { cost: trash, effect: msg('Expose') } }, p),
  function* (d, yes) {
    if (yes) return yield* wariRule.resolve(d, d.g.trashCosts([d.p]))
  },
)
const rng = ask(
  { card: 'rng_key', choose: 'number' },
  ({ g, p }: CardContext) =>
    g.choose(R, msg('Choose a number'), [
      ...amounts(25).map(o => ({ ...o, amountOffer: { value: o.mode, deliberate: true } })),
      { value: 'decline', ...labeled(msg('Decline')) },
    ], p),
  function* ({ g, p }, n) {
    if (n <= 25) g.run!.flags['rng:' + p.uid] = n + 1
  },
)
const key = ask(
  { card: 'rng_key', choose: 'prize' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'gain', ...labeled(msg('Gain {0} credits', 3)) },
        { value: 'draw', ...labeled(msg('Draw {0} cards', 2)) },
      ],
      p,
    ),
  function* ({ g, p }, i) {
    if (i) return yield* g.draw(R, 2)
    g.gain(R, 3, p)
  },
)
const reapproach = (g: Game, t: Piece) => {
  if (!t.server) return
  const r = g.run!,
    index = g.servers.find(s => s.id === t.server)!.ice.indexOf(t)
  if (index < 0) return
  r.position = index + 1
  r.flags.redirected = 1
  redirectRun(g, t.server, 'inside')
}
const replicateJack = ask(
  { card: 'code_replicator', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out'), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.jackOut()
  },
)
const repeat = cardRule(
  'code_replicator',
  function* ({ g, p, t }: Target) {
    if (t.server) {
      reapproach(g, t)
      return yield* replicateJack({ g, p })
    }
  },
  child => child.trash,
)
const replicate = ask(
  { card: 'code_replicator', choose: 'reapproach' },
  ({ g, p, t }: Target) =>
    g.yes(C, { prompt: cardName(p), yesTerms: { cost: trash, effect: msg('Approach {0}', cardName(t)) } }, p),
  function* (d, yes) {
    if (yes) return yield* repeat.resolve(d, d.g.trashCosts([d.p]))
  },
)
const toCentral = (g: Game) =>
  g.servers.flatMap(s => (central(s.id) ? s.ice.slice(g.run!.position - 1, g.run!.position) : []))
const slide = cardRule(
  'slipstream',
  function* ({ g, p, t }: Target) {
    if (t.server) {
      reapproach(g, t)
      return yield* slipJack({ g, p })
    }
  },
  child => child.trash,
)
const slipJack = ask(
  { card: 'slipstream', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out'), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.jackOut()
  },
)
const slip = ask(
  { card: 'slipstream', choose: 'redirect' },
  ({ g, p }: CardContext) => g.pick(R, joinMessages([trash, msg('Choose ice')]), toCentral(g), true, p),
  function* ({ g, p }, t) {
    if (t) return yield* slide.resolve({ g, p, t }, g.trashCosts([p]))
  },
)
const mtiJack = ask(
  { card: 'mti_mwekundu_life_improved', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out'), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.jackOut()
  },
)
const mti = cardRule(
  'mti_mwekundu_life_improved',
  function* ({ g, p, t }: Target) {
    if (t.server) {
      reapproach(g, t)
      if (g.run!.flags.approached) return yield* mtiJack({ g, p })
    }
  },
  { owns: child => child.install },
)
const guard = ask(
  { card: 'mti_mwekundu_life_improved', choose: 'install-ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Install'),
      g.corp.hand.filter(t => t.card.type === 'ice' && g.canInstall(t, Infinity)),
      true,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) {
      p.marks.used = g.serial
      return yield* mti.resolve({ g, p, t }, g.install(t, g.run!.server, Infinity, 0))
    }
  },
)
const trading = abilityDisplay(joinMessages([msg('Take {0} credits', 6), msg('Take 1 tag')]), 2)
const traded = cardRule(
  'rogue_trading',
  function* ({ g, p }: CardContext) {
    if (!p.counters.credit) return yield* g.trash(p)
  },
  child => child.mechanic === 'tag' || child.event === 'tag',
)
const flush = cardRule(
  'because_i_can',
  function* (d: CardContext & { list: Piece[] }): Flow {
    const t = d.list.shift()
    if (t) return yield* flush.resolve(d, d.g.uninstall(t, 'deck'))
    d.g.shuffle(C)
  },
  child => child.uninstall,
)
const reset = ask(
  { card: 'because_i_can', choose: 'shuffle' },
  ({ g, p }: CardContext) => g.yes(R, msg('Shuffle into R&D'), p),
  function* ({ g, p }, yes) {
    if (yes) {
      replaceBreach(g, p)
      const [t, ...list] = g.servers.find(s => s.id === g.run!.server)!.root
      if (t) return yield* flush.resolve({ g, p, list }, g.uninstall(t, 'deck'))
      g.shuffle(C)
    }
  },
)
const malia = ask(
  { card: 'malia_z0l0k4', choose: 'suppress' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Resource'),
      g.rig.filter(t => t.faceup && t.card.type === 'resource' && !g.subtype(t, 'virtual')),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) {
      p.marks['malia:' + t.uid] = 1
      t.marks.suppressHost = (t.marks.suppressHost || 0) + 1
      // A temporary loss of memory or link still requires a checkpoint
      // before other pending rez reactions can restore the resource.
      if (!g.legacyChoices) return yield* enforceMemory(g)
    }
  },
)
const anyVirus = (g: Game) => [...g.rig, ...g.installed(C), g.runner.identity, g.corp.identity].filter(t => t.counters.virus > 0)
const freedom = ask(
  { card: 'freedom_khumalo_crypto_anarchist', choose: 'virus' },
  ({ g, p }: Target & { n: number }) => g.pick(R, msg('Spend virus counter'), anyVirus(g), false, p),
  function* (d, q): Flow {
    if (q) {
      addCounters(d.g, q, 'virus', -1, d.p)
      if (d.n > 1) return yield* freedom({ ...d, n: d.n - 1 })
      return yield* d.g.trash(d.t, true)
    }
  },
)
const weak = (g: Game, p: Piece) =>
  p.faceup &&
  !!p.host &&
  viruses(g, p) >= 5 &&
  !immuneToTrash(p.host) &&
  !g.mod('cannotTrash', p.host) &&
  !g.mod('trashGrip', p.host)
const grow = ask(
  { card: 'trypano', choose: 'virus' },
  ({ g, p }: CardContext) => g.yes(R, msg('+{0}', counter(1, 'virus')), p),
  function* ({ g, p }, yes) {
    if (yes) {
      addCounters(g, p, 'virus')
      if (weak(g, p)) return yield* g.trash(p.host!)
    }
  },
)
const hosts = (g: Game, p: Piece) =>
  g.rig.filter(t => t !== p.host && t.faceup && g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai'))
const geb = ask(
  { card: 'gebrselassie', choose: 'host' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose a new host'), hosts(g, p), false, p),
  function* ({ g, p }, t) {
    if (!t) return
    // A pump extended by the hardware expires when the hardware moves.
    // A separately granted turn-long strength modifier keeps its duration.
    const old = p.host
    if (!g.mod('turnPump', t)) delete t.marks.boostTurn
    g.rehost(t, p)
    if (old && !g.mod('turnPump', old)) delete old.marks.boostTurn
  },
)
const compileRule = cardRule(
  'compile',
  function* ({ g, p, t, returning }: Target & { returning?: true }) {
    if (returning) {
      const deck = g.runner.deck,
        i = deck.indexOf(t)
      if (i >= 0) deck.push(...deck.splice(i, 1))
    } else if (t.zone === 'installed') g.run!.flags['compiled:' + p.uid + ':' + t.uid] = 1
  },
  child => child.install || child.uninstall,
)
const findCode = stackSearch(
  'compile',
  ask(
    { card: 'compile', choose: 'program' },
    ({ g, p, stack }: CardContext & { stack: boolean }) =>
      g.pick(
        R,
        msg('Install'),
        (stack ? g.runner.deck : g.runner.discard).filter(t => t.card.type === 'program' && g.canInstall(t, Infinity)),
        true,
        p,
        { installDiscount: Infinity },
      ),
    function* ({ g, p, stack }, t) {
      if (stack) {
        if (t) g.move(t, 'other')
        g.shuffle(R)
      }
      if (t) return yield* compileRule.resolve({ g, p, t }, g.install(t, undefined, Infinity))
    },
  ),
)
const compile = ask(
  { card: 'compile', choose: 'pile' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Install'),
      [msg('Stack'), msg('Heap'), msg('Decline')].map((m, i) => ({ value: i, ...labeled(m) })),
      p,
    ),
  function* (d, i) {
    if (i !== 2) return yield* findCode({ ...d, stack: !i })
  },
)
const bank = ask(
  { card: 'jackpot', choose: 'store' },
  ({ g, p }: CardContext) => g.yes(R, msg('+{0}', msg('{0}₡', 1)), p),
  function* ({ g, p }, yes) {
    if (yes) g.store(p, 1)
  },
)
const prize = ask(
  { card: 'jackpot', choose: 'claim' },
  ({ g, p }: CardContext) => {
    const max = p.counters.credit || 0
    const offers = suggestAmount(amounts(max), max, n => joinMessages([msg('Take {0}₡', n), trash]))
    return g.choose(R, trash, [...offers, { value: 'decline', ...labeled(msg('Decline')) }], p)
  },
  function* ({ g, p }, n) {
    if (n <= (p.counters.credit || 0)) {
      g.withdraw(p, n)
      return yield* g.trash(p)
    }
  },
)
const oversee = cardRule(
  'overseer_matrix',
  ({ g, p }: CardContext) => g.tag(1, false, p),
  child => child.paying,
)
const matrix = ask(
  { card: 'overseer_matrix', choose: 'tag' },
  ({ g, p }: CardContext) =>
    g.yes(C, { prompt: cardName(p), yesTerms: { effect: msg('Give 1 tag'), cost: msg('Pay {0}₡', 1) } }, p),
  function* (d, yes) {
    if (yes) return yield* oversee.resolve(d, d.g.fund(C, 1))
  },
)
const pad = cardRule(
  'pad_tap',
  ({ g, p }: CardContext) => g.trashMany([p], C),
  child => child.paying,
)
function scoreKasi(g: Game, p: Piece) {
  if (p.counters.power >= 4) g.addToScore(p, R, 1)
}
const kasi = ask(
  { card: 'kasi_string', choose: 'power' },
  ({ g, p }: CardContext) => g.yes(R, msg('+{0}', counter(1, 'power')), p),
  function* ({ g, p }, yes) {
    if (yes) {
      addCounters(g, p, 'power')
      scoreKasi(g, p)
    }
  },
)
const runnerTurn = (g: Game) => g.active === R
const firstCentral = (g: Game) =>
  ['rd', 'hq'].includes(g.run!.server) && (g.flags['success:rd'] || 0) + (g.flags['success:hq'] || 0) === 1
const onSteal: Effect = (g, p) => prize({ g, p })
export const kitaraRuns: Record<string, Definition> = {
  assimilator: {
    abilities: activated(
      { ...activate.action, need: g => (g.rig.some(t => !t.faceup) ? undefined : noTarget) },
      (g, p) => [
        {
          kind: 'ability',
          ...activate.offer(g, p),
          exec: function* () {
            g.spendClicks(R, 2, p)
            return yield* assimilate({ g, p })
          },
        },
      ],
    ),
  },
  wari: {
    when: { success: g => g.run?.server === 'hq' && g.flags['success:hq'] === 1 },
    on: { success: (g, p) => wari({ g, p }) },
  },
  kabonesa_wu_netspace_thrillseeker: {
    abilities: click(msg('Install'), undefined, (g, p) => wu({ g, p })),
    when: { turnEnd: g => runnerTurn(g) && g.rig.some(t => t.marks.wu === g.serial) },
    on: { turnEnd: (g, p) => wuExpire({ g, p }) },
  },
  rng_key: {
    runnerPayoff: { draw: true, credits: true },
    when: { success: firstCentral, access: (g, p) => !!g.run?.flags['rng:' + p.uid] },
    on: {
      success: (g, p) => rng({ g, p }),
      access: function* (g, p, t) {
        const k = 'rng:' + p.uid,
          n = g.run!.flags[k] - 1
        delete g.run!.flags[k]
        g.revealCards(C, [t!], { by: p })
        if ((t!.card.advancement ?? t!.card.cost) === n) return yield* key({ g, p })
      },
    },
  },
  marathon: {
    play: runOn('marathon', remote),
    when: { runEnd: source },
    on: {
      runEnd: function* (g, p) {
        g.flags['noRun:' + g.run!.server] = 1
        if (g.run!.successful) {
          g.changeClicks(R, 1, p)
          g.move(p, 'hand')
        }
      },
    },
  },
  code_replicator: {
    when: { passIce: (_g, p, t) => !!t?.rezzed && t.server === p.server },
    on: { passIce: (g, p, t) => replicate({ g, p, t: t! }) },
  },
  rogue_trading: {
    runnerPayoff: { credits: true },
    install: function* (g, p) {
      g.store(p, 18, 'install')
    },
    abilities: activated(trading.action, (g, p) => [
      {
        kind: 'ability',
        ...trading.offer(g, p),
        exec: function* () {
          g.spendClicks(R, 2, p)
          g.withdraw(p, 6)
          return yield* traded.resolve({ g, p }, g.tag(1, false, p))
        },
      },
    ]),
  },
  because_i_can: {
    play: runOn('because_i_can', remote),
    when: { replaceBreach: (g, p) => source(g, p) && !central(g.run!.server) && !g.run!.flags.noBreach },
    on: { replaceBreach: (g, p) => reset({ g, p }) },
  },
  malia_z0l0k4: {
    rez: (g, p) => malia({ g, p }),
    releaseTarget: (g, p) => {
      for (const t of g.rig)
        if (p.marks['malia:' + t.uid]) {
          delete p.marks['malia:' + t.uid]
          t.marks.suppressHost--
        }
    },
  },
  freedom_khumalo_crypto_anarchist: {
    accessAbilities: (g, p, t) => {
      const n = t.card.cost || 0
      if (t.card.type === 'agenda' || needUnused(g, p) || anyVirus(g).reduce((sum, q) => sum + q.counters.virus, 0) < n)
        return []
      return [
        {
          kind: 'choice',
          ...labeled(joinMessages([trash, counter(n, 'virus')])),
          pickVerb: 'Trash',
          exec: function* () {
            p.marks.used = g.serial
            return yield* n ? freedom({ g, p, t, n }) : g.trash(t, true)
          },
        },
      ]
    },
  },
  trypano: {
    hostIce: true,
    when: { weakHost: weak, turnStart: runnerTurn },
    on: { weakHost: (g, p) => g.trash(p.host!), turnStart: (g, p) => grow({ g, p }) },
  },
  slipstream: {
    when: { passIce: (g, _p, t) => !!t?.rezzed && toCentral(g).length > 0 },
    on: { passIce: (g, p) => slip({ g, p }) },
  },
  gebrselassie: {
    mod: { turnPump: (_g, p, t) => +(!!p.host && p.host === t) },
    abilities: click(
      msg('Choose a new host'),
      undefined,
      (g, p) => geb({ g, p }),
      (g, p) => (hosts(g, p).length ? undefined : noTarget),
    ),
  },
  compile: {
    play: runOn('compile'),
    when: { encounter: (g, p) => source(g, p) && g.run!.flags.encounters === 1, runEnd: source },
    on: {
      encounter: (g, p) => compile({ g, p }),
      runEnd: function* (g, p) {
        const t = g.rig.find(t => g.run!.flags['compiled:' + p.uid + ':' + t.uid])
        if (t) return yield* compileRule.resolve({ g, p, t, returning: true }, g.uninstall(t, 'deck'))
      },
    },
  },
  jackpot: {
    when: { turnStart: runnerTurn },
    on: { turnStart: (g, p) => bank({ g, p }), steal: onSteal, runnerAddedAgenda: onSteal },
  },
  mwanza_city_grid: {
    location: s => s === 'rd' || s === 'hq',
    when: { breach: (g, p) => !!g.run?.flags['breaching:' + p.server] },
    on: {
      breach: function* (g, p) {
        const run = g.run!
        run.extra += 3
        // NASX needs the income source even after the grid leaves play.
        const due = run.deferred ??= []
        due.push(p.snapshot({ marks: { mwanza: run.accessed + 1 } }))
      },
    },
    settleBreach: (g, run, server) => {
      const source = run.deferred?.find(p => p.server === server && p.marks.mwanza)
      // Older pending breaches saved only the index of the first access.
      const first = source?.marks.mwanza ?? run.flags['mwanza:' + server]
      if (!first) return
      if (source) run.deferred!.splice(run.deferred!.indexOf(source), 1)
      else delete run.flags['mwanza:' + server]
      g.gain(C, 2 * (run.accessed - first + 1), source ?? 'Mwanza City Grid')
    },
  },
  overseer_matrix: {
    persistent: { on: ['trash'] },
    declineRest: { timing: 'trash', since: 6 },
    when: {
      trash: (g, p, t) =>
        !!t?.marks.runnerTrash &&
        ((g.cardPoolVersion ?? 4) >= 6 || g.money(C) > 0) &&
        !!(
          g.flags['trashedRoot:' + p.server + ':' + t.uid] === t.marks.trashBatch ||
          (p.server === 'hq' && t.marks.fromHand) ||
          (p.server === 'rd' && t.marks.fromDeck)
        ),
    },
    on: { trash: optionalWhen(g => (g.cardPoolVersion ?? 4) < 6 || g.money(C) > 0, (g, p) => matrix({ g, p })) },
  },
  pad_tap: {
    runnerPayoff: { credits: true },
    when: { firstCorpIncome: () => true },
    on: { firstCorpIncome: mayGain('credit') },
    abilities: ability(
      { effect: trash, cost: msg('Pay {0}₡', 3) },
      trash,
      1,
      (g, p) => pad.resolve({ g, p }, g.fund(C, 3)),
      (g, p) => needPayment(g, C, 3, 'ability', p),
    ),
  },
  flame_out: {
    programHost: (g, p, t) => t.card.type === 'program' && !g.hosted(p).length,
    tracksCreditUsed: true,
    hosts: { side: R, installed: true, limit: 1, accepts: t => t.type === 'program' },
    install: function* (g, p) {
      g.store(p, 9, 'install')
    },
    creditFor: (_g, p, purpose, t) => t?.host === p && ['ability', 'stealth', 'break', 'pump'].includes(purpose),
    when: { turnEnd: (g, p) => p.marks.creditUsed === g.serial },
    on: { turnEnd: (g, p) => g.trashMany(g.hosted(p), R) },
  },
  kasi_string: {
    when: {
      runEnd: g =>
        !!g.run?.successful &&
        !central(g.run.server) &&
        g.flags.successfulRemoteEnds === 1 &&
        !!g.run.flags.completedBreach &&
        !g.run.flags.agendaTaken,
      powerAdded: (_g, p, t) => t === p && p.counters.power >= 4,
    },
    on: {
      runEnd: (g, p) => kasi({ g, p }),
      powerAdded: function* (g, p) { scoreKasi(g, p) },
    },
  },
  mti_mwekundu_life_improved: {
    when: { approachServer: (g, p) => !needUnused(g, p) && g.corp.hand.some(t => t.card.type === 'ice') },
    on: { approachServer: (g, p) => guard({ g, p }) },
  },
}
