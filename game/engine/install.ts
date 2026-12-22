import { nativeActions } from './native.ts'
import { nativeDiscount, nativeProgramPlan } from './nativeActions.ts'
import { reply, ask, domainQuestion, mechanic, publish, positionAt } from './effects.ts'
import { cardName, joinMessages, labeled, msg } from './messages.ts'
import * as L from './logMessages.ts'
import { choiceValue, type Decision, type Flow, type Option, type Piece, type Site } from './api.ts'
import type { Match } from './match.ts'
import { programInstallTotals } from '../programInstall.ts'
import { programMemory } from './memory.ts'
import { installKey } from './installLocation.ts'
import { iceHost, affordableInstall, affordableHosts, affordableSite, canFundRootInstall, conflicts, installFee, quoteInstallFee, canHostOnIce, InvalidInstall, programInstallQuote, programTrashChoices } from './installPlan.ts'
import { noteInstall } from './turnHistory.ts'
import { immuneToTrash, def, installsFaceup, trashDiscount } from './pieces.ts'
import { hqVisible, isVisible } from './projection.ts'
import { grantedAdjustment, recordPrice, type Price, type PricePart } from './priceDetails.ts'
import { bag } from './state.ts'
import { suggestAmount } from './amounts.ts'

const installOrigin = (g: Match, p: Piece) => ({
  zone: p.zone, handUid: p.zone === 'hand' ? p.uid : undefined, source: g.resources.grantedBy(p)?.id,
})

function recordInstall(g: Match, p: Piece, caption: L.StructuredLog, origin: ReturnType<typeof installOrigin> & { clickCost?: number }, price?: Price) {
  // Hosting clears marks, so record the original zone after either placement.
  if (p.owner === 'corp') p.marks.notHQ = +(origin.zone !== 'hand')
  const entry = g.transcript.install(caption, p, origin)
  if (price) recordPrice(g, entry, price)
  g.transcript.resolving(entry, g.resources.publicOrigin())
  g.resources.claim(entry, 'install', p)
  g.resources.anchor(p, 'install', entry)
}

type Install = { g: Match; p: Piece }
type RezOffer = Install & { source?: 'agenda' }
type InstallAndRez = RezOffer & { free: boolean }

export function* installAndRez(g: Match, p: Piece, totalDiscount: number, source?: 'agenda', destination?: string): Flow {
  const free = totalDiscount === Infinity
  return yield* combined.resolve({ g, p, free, source, installed: false }, install(g, p, destination, totalDiscount, undefined, free ? undefined : 'split'))
}

type CombinedInstall = (InstallAndRez & { installed: boolean }) | (RezOffer & { rezAccepted: true })

const combined = mechanic('install-and-rez', function* (data: CombinedInstall): Flow {
  if ('rezAccepted' in data) return yield* revealUnrezzed(data)
  const { g, p, free, source, installed } = data
  if (!installed || p.zone !== 'installed') return
  if (!free && g.abilitiesOf(p).additionalRezCost)
    return yield* confirmRez({ g, p, free, source })
  return yield* rezChoice({ g, p, free, source }, true)
}, (child, state) =>
  'rezAccepted' in state ? child.rez : state.installed ? child.placed : child.installing, undefined, (data, event) => {
  if (event.kind === 'installed' && 'installed' in data && event.card === data.p)
    data.installed = true
})

const rezChoice = reply(function* (data: InstallAndRez, accepted: boolean): Flow {
  const { g, p, free } = data
  if (accepted) return yield* combined.resolve({ g, p, source: data.source, rezAccepted: true }, g.rez(p, free ? Infinity : p.marks.rezAllowance))
  return yield* revealUnrezzed(data)
})

const confirmRez = ask({ choose: 'additional-rez-cost' },
  ({ g, p }: InstallAndRez) => g.yes('corp', msg('Pay the additional rez cost?'), p), rezChoice)

function* revealUnrezzed({ g, p, source }: RezOffer): Flow {
  if (p.zone !== 'installed' || p.rezzed) return
  if (source === 'agenda') g.log(L.event(L.msg('Cannot rez')))
  g.revealCards('corp', [p])
}

type CorpInstall = Install & { discount: number; position?: number; split: boolean; faceup: boolean; revealed?: true }
type AtSite = CorpInstall & { site: Site; nested: boolean }
type Replacements = AtSite & { replacing: Piece[] }

export function* install(
  g: Match,
  p: Piece,
  server?: string,
  discount = 0,
  position?: number,
  mode?: 'split' | 'revealed',
): Flow {
  if (!g.canInstall(p, discount)) return
  if (p.owner === 'runner') {
    const interrupt = Number.isFinite(discount) && trashDiscount(g, p)
    if (interrupt) return yield* interrupt.rule.offer(g, interrupt.source, p, discount)
    const offer = Number.isFinite(discount) && def(p).installDiscount?.(g, p, discount)
    if (offer) return yield* offer
    delete p.marks.declinedTrashDiscount
    return yield* installRunner(g, p, discount)
  }
  const data: CorpInstall = { g, p, discount, position, split: mode === 'split', faceup: installsFaceup(p) || !!p.marks.installFaceup }
  if (mode === 'revealed') data.revealed = true
  if (server !== undefined) return yield* reserveSite(data, server)
  return yield* chooseSite(data)
}

function* reserveSite(data: CorpInstall, server: string): Flow {
  const { g, p } = data
  if (!g.destinations(p).some(s => installKey(s) === server) || !affordableSite(g, p, server, data.discount)) return
  if (p.zone === 'hand') g.flags.installedHQ = 1
  const host = iceHost(g, server)
  if (host) {
    const origin = { ...installOrigin(g, p), clickCost: g.takeCardClicks(p) }
    const caption = g.placeOnHost(host, p, data.faceup, 'installed')
    recordInstall(g, p, caption, origin)
    if (data.split) p.marks.rezAllowance = data.discount
    return yield* finishInstall(g, p)
  }
  let site = g.servers.find((s) => s.id === server)
  if (!site) {
    const num = ++g.installs.lastRemote
    site = { id: 'remote' + num, label: 'Server ' + num, ice: [], root: [] }
    g.servers.push(site)
    if (def(g.corp.identity).tracksNewRemote || g.deckIncludes('corp', d => !!d.tracksNewRemote) || g.rig.some(t => def(t).tracksNewRemote))
      p.marks.createdRemote = g.flags.remotesCreated = (g.flags.remotesCreated || 0) + 1
  }
  // An emptied server survives checkpoints during payment and nested installs.
  if (p.card.type === 'ice' && site.root.some(t => def(t).fundsLocalInstall))
    p.marks['installing:' + site.id] = 1
  const nested = g.installs.pending.has(site)
  g.installs.pending.add(site)
  // Consume only this installation's plan, before nested reactions can use it.
  const plan = g.installs.plan
  if (plan?.incoming === p.uid && plan.site === site) {
    g.installs.plan = undefined
    return yield* replaceCards({ ...data, site, nested, replacing: plan.replacing })
  }
  // CR 8.5.16c. Mandatory and voluntary replacements are trashed together.
  return yield* chooseReplacements({ ...data, site, nested, replacing: conflicts(g, p, site.id) })
}
const siteChosen = reply(reserveSite)

const chooseSite = ask({ choose: 'install-destination' }, (data: CorpInstall) => {
  const { g, p, discount, split } = data
  return g.installDestination(
    p, msg('Where should {0} be installed?', cardName(p)), g.destinations(p), discount, split,
  )
}, siteChosen)

function* chooseReplacements(data: Replacements): Flow {
  const { p, site, replacing } = data
  const row = p.card.type === 'ice' ? site.ice : site.root
  if (row.every(t => replacing.includes(t) || immuneToTrash(t))) return yield* replaceCards(data)
  return yield* askReplacement(data)
}

const selectedReplacement = reply((data: Replacements, discard?: Piece) => {
  if (!discard) return replaceCards(data)
  data.replacing.push(discard)
  return chooseReplacements(data)
})

const askReplacement = ask({ choose: 'install-replacement' }, (data: Replacements) => {
  const { g, p, site, replacing } = data
  const ice = p.card.type === 'ice'
  const row = ice ? site.ice : site.root
  const fee = installFee(g, p, data.discount, site.id)
  const required = ice && fee - replacing.length > g.money('corp', 'install', p)
  return g.pick(
    'corp',
    required ? msg('Trash ice to afford this install') : msg('Trash an existing card before installing?'),
    row.filter(t => !replacing.includes(t) && !immuneToTrash(t) &&
      (ice || canFundRootInstall(g, p, fee, [...replacing, t]))),
    !required,
    p,
    { purpose: 'replace' },
  )
}, selectedReplacement)

function* replaceCards({ replacing, ...data }: Replacements): Flow {
  const { g, p, site, position } = data
  if (!replacing.length) return yield* prepareCost(data)
  if (position !== undefined) {
    const row = p.card.type === 'ice' ? site.ice : site.root
    data.position = row.slice(0, position).filter(t => !replacing.includes(t)).length
  }
  g.flags.installTrash = (g.flags.installTrash ?? 0) + 1
  return yield* placement.resolve({ ...data, cost: 'replacement' }, g.trashMany(replacing, 'corp', 'replace'))
}

// Until the cost has settled, the reserved server and incoming card
// belong to this installation. Once the fee is quoted we no longer need
// the discount policy, host candidates or replacement list.
type CorpPlacement = Pick<AtSite, 'g' | 'p' | 'site' | 'position' | 'faceup' | 'nested' | 'revealed'> & { price?: Price }
type RunnerPlacement = Pick<RunnerInstall, 'g' | 'p' | 'origin' | 'recurring'> & { fee: number; price?: Price }
type Installation =
  | (AtSite & { cost: 'replacement' })
  | (RunnerInstall & { cost: 'memory' })
  | (CorpPlacement & { cost: 'credits' })
  | (RunnerPlacement & { cost: 'credits' })
  | (Installed & { event: 'runnerInstall' })

const placement = mechanic('installation', function* (data: Installation): Flow {
  if ('event' in data) return yield* installTriggers(data)
  switch (data.cost) {
    case 'replacement': {
      const { cost, ...reservation } = data
      data.g.flags.installTrash--
      return yield* prepareCost(reservation)
    }
    case 'memory': return yield* fundRunnerInstall(data)
    case 'credits':
      if ('site' in data) return yield* placeCorpCard(data)
      return yield* placeRunnerCard(data)
  }
}, (child, state) =>
  'event' in state ? !!child.game.heistEffects && child.draw :
  state.cost === 'credits' ? child.pays(state.p.owner, state.p, 'fee' in state ? state.fee : state.price?.paid, 'install') : child.trash)

function* prepareCost(data: AtSite): Flow {
  const { g, p, site, discount, split } = data
  if (!g.servers.includes(site)) g.servers.push(site)
  if (data.position === 0) p.marks.innermostInstall = 1
  p.marks.fullCost = installFee(g, p, 0, site.id)
  if (!split) return yield* fundCorpInstall(data, discount)
  if (g.reviewPayments('corp')) return yield* divideDiscount(data)
  return yield* fundCorpInstall(data, installDiscount(data).preferred)
}

// CR 1.16.2f and 8.5.16d. Install and rez can use different funds.
function installDiscount({ g, p, site, discount: total }: AtSite) {
  const available = g.money('corp', 'install', p)
  const full = p.marks.fullCost
  const remaining = installFee(g, p, total, site.id)
  const protectAdditional = g.cardPoolVersion >= 6
  const rez = p.card.cost ?? 0
  if (nativeActions)
    return nativeDiscount(total, full, remaining, protectAdditional, available, g.corp.credits, rez)

  // Don't sacrifice part of the rez discount for an additional cost
  // that the install discount cannot reduce.
  const hosted = available - g.corp.credits
  const preferred = Math.min(total, full - (protectAdditional ? remaining : 0), Math.max(full - hosted, total - rez, 0))
  // Every extra credit of discount reduces the price by one until the
  // additional cost is reached. The preferred split is always shown first.
  const minimum = remaining > available ? total + 1 : Math.max(0, full - available)
  return { preferred, minimum }
}

function discounts(data: AtSite) {
  const { preferred, minimum } = installDiscount(data)
  const choices = [preferred]
  for (let i = minimum; i <= data.discount; i++) if (i !== preferred) choices.push(i)
  return choices
}

const discountChosen = reply(
  (data: AtSite, option: Option) => fundCorpInstall(data, Number(option[choiceValue])))
const divideDiscount = domainQuestion({ choose: 'divide-install-discount' }, (data: AtSite) => {
  const { g, p, discount: total } = data
  const choices = discounts(data)
  return g.choiceMenu(
    'corp',
    msg('Divide the install and rez discount'),
    suggestAmount(choices.map(i =>
      ({ value: i, mode: i, ...labeled(msg('{0} off install · {1} off rez', i, total - i)) })), choices[0]),
    p,
  )
}, discountChosen)

function* fundCorpInstall(data: AtSite, discount: number): Flow {
  const { g, p, site } = data
  if (data.split) p.marks.rezAllowance = data.discount - discount
  const price = quoteInstallFee(g, p, discount, site.id)
  const payment = g.fund('corp', price.paid, { purpose: 'install', target: p })
  const { position, faceup, nested, revealed } = data
  return yield* placement.resolve({ g, p, site, position, faceup, nested, revealed, price, cost: 'credits' }, payment)
}

function* placeCorpCard({ g, p, site, position, faceup, nested, revealed, price }: CorpPlacement): Flow {
  const ice = p.card.type === 'ice'
  const row = ice ? site.ice : site.root
  const seenInHQ = hqVisible(g, p)
  if (seenInHQ) g.log(L.corp(L.text('Corp installs {card} from {server}', { card: L.card(p), server: L.msg('HQ') })))
  const origin = { ...installOrigin(g, p), clickCost: g.takeCardClicks(p) }
  g.detach(p)
  p.server = site.id
  delete p.marks['installing:' + site.id]
  p.zone = 'installed'
  p.faceup = faceup
  if (p.faceup) g.resources.publish(p, 'install')
  p.uid = g.uid()
  delete p.marks.innermostInstall
  delete p.marks.runnerSeen
  if (revealed || seenInHQ) p.rememberInstalled()
  row.splice(position ?? row.length, 0, p)
  if (!nested) g.installs.pending.delete(site)
  // CR 6.2.4-6. An empty current position still exists. A default
  // (outermost) install is outside even that empty position.
  if (ice && position !== undefined && g.run?.server === site.id && position < g.run.position)
    g.run.position++
  recordInstall(g, p, L.line('corp', ice ? 'ice' : 'other', L.text(ice ? 'Corp installs ice protecting {server}'
    : 'Corp installs a card in {server}', { server: L.server(site) }), ...g.attribution(p)), origin, price)
  return yield* finishInstall(g, p)
}

type RunnerInstall = Install & {
  discount: number; origin: ReturnType<typeof installOrigin>; hostIce?: boolean; recurring?: number; hostPrice?: PricePart
}

function* installRunner(g: Match, p: Piece, discount: number): Flow {
  const d = def(p)
  const origin = installOrigin(g, p)
  // CR 8.5.16a. Cost-paid reactions can do damage during a run.
  // The incoming card is out of the grip, but not yet active.
  if (p.zone === 'hosted') p.host = undefined
  g.detach(p)
  if (origin.zone === 'discard' && (g.abilitiesOf(g.runner.identity).mod?.heapAsHand ||
      g.rig.some(t => def(t).mod?.totalInstallCost))) p.marks.heapInstall = 1
  p.zone = 'installing'
  p.faceup = true
  g.runner.other.push(p)

  const data = { g, p, discount, origin, hostIce: d.hostIce, recurring: d.recurring }
  const hosts = affordableHosts(g, p, discount)
  if (hosts.length) {
    return yield* chooseHost(data)
  }
  return yield* chooseHostIce(data)
}

const hostChosen = reply((data: RunnerInstall, h?: Piece) => {
  const { g, p } = data
  if (h) {
    p.host = h
    const reduction = def(h).hostDiscount?.(g, h, p) ?? 0
    data.discount += reduction
    data.hostPrice = grantedAdjustment(h, -reduction)
  }
  return chooseHostIce(data)
})

const chooseHost = ask({ choose: 'install-host' }, (data: RunnerInstall) => {
  const { g, p, discount } = data
  const hosts = affordableHosts(g, p, discount)
  return g.pick('runner', msg('Where do you want to install {0}?', cardName(p)), hosts, !def(p).requiresRigHost && affordableInstall(g, p, discount), p, {
    purpose: 'host',
    visibleVerb: { hostFor: p, discount },
    declineLabel: msg('Install separately · {0}₡', installFee(g, p, discount)),
    hint: msg('If the host leaves play, its hosted cards are trashed.'),
  })
}, hostChosen)

function* chooseHostIce(data: RunnerInstall): Flow {
  if (data.hostIce) {
    return yield* chooseIce(data)
  }
  return yield* prepareRunnerInstall(data)
}

const iceChosen = reply((data: RunnerInstall, ice?: Piece) => {
  data.p.host = ice
  return prepareRunnerInstall(data)
})

const chooseIce = ask({ choose: 'host-ice' }, (data: RunnerInstall) => {
  const { g, p } = data
  return g.pick(
    'runner',
    msg('Choose ice to host {0}', cardName(p)),
    g.servers.flatMap((s) => s.ice.filter(i => canHostOnIce(i, p))),
    false, p, { purpose: 'hostOnIce' },
  )
}, iceChosen)

function prepareRunnerInstall(data: RunnerInstall) {
  if (data.p.card.type !== 'program') return fundRunnerInstall(data)
  // Consume the request after host selection and before nested reactions.
  const review = data.g.installs.reviewPrograms || data.g.installs.programTarget?.incoming === data.p.uid
  delete data.g.installs.reviewPrograms
  const programs = { ...data, replacing: [] }
  return review ? chooseProgram(programs) : makeRoomForProgram(programs)
}

// CR 8.5.6c / 8.5.16c. Keep the individual replies for older menus and AI.
type Programs = RunnerInstall & { replacing: Piece[] }
function* makeRoomForProgram(data: Programs): Flow {
  if (!data.g.reviewProgramInstalls && !needsMemory(data)) return yield* trashPrograms(data)
  return yield* chooseProgram(data)
}

// A complete selection is validated before resuming the suspended install.
const programPlans = new WeakMap<Programs, Piece[]>()
export function planProgramInstall(d: Decision, option: Option, ids: string[]) {
  const invalid = () => { throw new InvalidInstall('Invalid install plan') }
  if (!d.programInstall || !Array.isArray(ids) || ids.length > d.options.length ||
      new Set(ids).size !== ids.length || (ids.length ? option.card !== ids[0] : option.mode !== 'decline'))
    return invalid()
  const { choice, selection } = positionAt(d)
  if (choice.choose !== 'trash-for-memory') return invalid()
  const data = selection as Programs
  const { g, p, discount } = data
  const selected: Piece[] = []
  for (const id of ids) {
    const program = g.rig.find(r => r.uid === id)
    if (!program || !d.options.some(o => o.card === id)) return invalid()
    selected.push(program)
  }
  const quote = programInstallQuote(g, p, discount)
  if (nativeActions) {
    if (!nativeProgramPlan(quote, ids, p.host?.uid)) return invalid()
  } else {
    const totals = programInstallTotals(quote, ids)
    if (!totals.valid || (p.host && totals.removed.has(p.host.uid))) return invalid()
  }
  programPlans.set(data, selected)
}

const selectedProgram = reply((data: Programs, old?: Piece) => {
  if (data.g.installs.programTarget?.incoming === data.p.uid) delete data.g.installs.programTarget
  const plan = programPlans.get(data)
  if (plan) {
    programPlans.delete(data)
    return trashPrograms({ ...data, replacing: plan })
  }
  if (!old) return trashPrograms(data)
  data.replacing.push(old)
  return makeRoomForProgram(data)
})

function needsMemory({ g, p, replacing }: Programs) {
  const freed = replacing.reduce((sum, r) => sum + programMemory(g, r), 0)
  return g.memory() - freed + programMemory(g, p) > g.maxMemory()
}

const chooseProgram = ask({ choose: 'trash-for-memory' }, (data: Programs) => {
  const { g, p, discount, replacing } = data
  const required = needsMemory(data)
  const eligible = programTrashChoices(g, p, discount, replacing)
  const pick = g.pick(
    'runner',
    required ? msg('Free memory · Trash a program') : msg('Trash a program before installing?'),
    eligible,
    !required,
    p,
    { purpose: 'replace' },
  )
  if (replacing.length) return pick
  return { ...pick, open: () => {
    const programInstall = programInstallQuote(g, p, discount)
    const intent = g.installs.programTarget
    if (intent?.incoming === p.uid && eligible.some(q => q.uid === intent.target))
      programInstall.target = intent.target
    return { ...pick.open(), programInstall }
  } }
}, selectedProgram)

function* trashPrograms({ replacing, ...data }: Programs): Flow {
  if (replacing.length) return yield* placement.resolve({ ...data, cost: 'memory' }, data.g.trashMany(replacing, 'runner', 'replace'))
  return yield* fundRunnerInstall(data)
}

const variableInstall = ask({ choose: 'variable-install-cost' },
  ({ g, p, discount }: RunnerInstall) => {
    const adjustment = g.mod('installCost', p) - discount
    const max = Math.max(0, g.money('runner', 'install', p) - adjustment)
    const { heading, zero, suggested } = def(p).variableInstall!
    // If the discount covers any positive X, keep the largest free choice.
    const preferred = adjustment >= 0 ? suggested?.(g, max) : undefined
    return g.choose('runner', cardName(p), Array.from({ length: max + 1 },
      (_, value) => {
        const pay = Math.max(0, value + adjustment)
        const preview = value === 0 && zero ? joinMessages([zero, msg('Pay {0}₡', pay)]) : undefined
        return { value, amountOffer: { value, pay, heading, preview, ...(value === preferred && { preferred: true }) },
          ...labeled(msg('{0}₡', value)) }
      }), p)
  }, function* (data, x): Flow {
    data.p.marks.x = x
    return yield* fundRunnerInstall(data)
  })

function* fundRunnerInstall(data: RunnerInstall): Flow {
  if (def(data.p).variableInstall && data.p.marks.x === undefined && Number.isFinite(data.discount))
    return yield* variableInstall(data)
  const { g, p, discount } = data
  const price = quoteInstallFee(g, p, discount, undefined, data.hostPrice)
  const fee = price.paid
  const payment = g.fund('runner', fee, { purpose: 'install', target: p })
  const { origin, recurring } = data
  return yield* placement.resolve({ g, p, fee, recurring, origin, price, cost: 'credits' }, payment)
}

function* placeRunnerCard({ g, p, fee, recurring, origin, price }: RunnerPlacement): Flow {
  const replacing = conflicts(g, p)
  p.marks.installFee = fee
  g.detach(p)
  p.zone = 'installed'
  p.faceup = true
  g.rig.push(p)
  if (origin.zone === 'hand' && p.card.type === 'hardware' && g.rig.some(t => def(t).tracksGripHardware))
    p.marks.gripHardware = 1
  if (origin.zone === 'hand' && p.card.type === 'program' && (g.rig.some(t => def(t).tracksGripPrograms) ||
      g.deckIncludes('runner', d => !!d.tracksGripPrograms)))
    p.marks.gripProgram = g.flags.gripPrograms = (g.flags.gripPrograms || 0) + 1
  if (origin.zone === 'discard' && (def(p).tracksHeapInstall || g.abilitiesOf(g.runner.identity).tracksHeapInstall || g.corp.scored.some(t => def(t).tracksHeapInstall)))
    p.marks.heapInstall = 1
  recordInstall(g, p, L.runner(L.text('Runner installs {card}', { card: L.card(p) }), ...g.attribution(p)),
    { ...origin, clickCost: g.takeCardClicks(p) }, price)
  recurring = def(p).recurringAmount?.(g, p) ?? recurring
  if (recurring) g.store(p, recurring - (p.counters.credit || 0), 'install')
  return yield* finishInstall(g, p, replacing)
}

// CR 8.8.4b. Replace a card in place. There is no install cost or
// optional trash, but the incoming card still meets install triggers.
export function* swapCorpCard(g: Match, old: Piece, next: Piece, from?: 'hq'): Flow {
  if (old.rezzed && def(old).noUninstall) return
  const site = g.servers.find((s) => s.id === old.server)
  const origin = installOrigin(g, next)
  if (!site || (origin.zone !== 'hand' && origin.zone !== 'discard')) return
  const row = old.card.type === 'ice' ? site.ice : site.root
  const index = row.indexOf(old)
  if (index < 0) return
  const hosted = g.hosted(old)
  const r = g.run
  const position = r?.position
  const seenInHQ = hqVisible(g, next)
  if (seenInHQ) g.log(L.corp(L.text('Corp installs {card} from {server}', { card: L.card(next), server: L.msg('HQ') })))
  // Only an ability that explicitly swaps with HQ announces the pile.
  // Mitra Aman can also choose from Archives without changing either count.
  const previousSlot = old.uid
  g.move(old, origin.zone, old.owner, from === 'hq' ? 'hqSwap' : 'privateSwap')
  g.detach(next)
  next.uid = g.uid()
  next.zone = 'installed'
  next.server = site.id
  next.marks = bag()
  next.marks.notHQ = +(origin.zone !== 'hand')
  next.faceup = installsFaceup(next)
  if (seenInHQ) next.rememberInstalled()
  if (origin.zone === 'hand') g.flags.installedHQ = 1
  row.splice(index, 0, next)
  if (r) {
    // Detaching an inner piece of ice usually removes a position. A swap
    // preserves it, and can replace the ice currently being approached.
    r.position = position!
    if (r.ice === old && r.phase === 'approach-ice') r.ice = next
    if (
      r.server === site.id &&
      old.card.type === 'ice' &&
      index === r.position - 1 &&
      (r.phase === 'encounter-ice' || r.replacementIce === old)
    )
      r.replacementIce = next
  }
  const entry = g.transcript.install(L.corp(L.text('Corp swaps a card in {server}', { server: L.server(site) }),
    ...g.attribution(next)), next, origin, true)
  // Mirror the return event's audience. A private swap never publishes
  // a receipt for the old slot to the Runner or a spectator.
  g.transcript.detail(entry, { kind: 'move', uid: previousSlot }, from === 'hq' ? undefined : 'corp')
  return yield* finishInstall(g, next, hosted)
}

export function* finishInstall(g: Match, p: Piece, conflicts?: Piece[]): Flow {
  noteInstall(g, p)
  // Commit to the ability that installed this copy before its reactions
  // can move it or independently install another card.
  publish({ kind: 'installed', card: p })
  const data = { g, p, conflicts }
  if (p.owner === 'runner' && g.heistEffects)
    return yield* placement.resolve({ ...data, event: 'runnerInstall' }, g.heistEffects.runnerInstall(g, p))
  // CR 7.4.6a: decide before install reactions. This exclusion lasts
  // only for this breach, and the choice must not expose the new card.
  if (p.owner === 'corp' && p.card.type !== 'ice' && g.run?.flags['breaching:' + p.server]) {
    return yield* includeInBreach(data)
  }
  return yield* installTriggers(data)
}

type Installed = Install & { conflicts?: Piece[] }
const breachChoice = reply((data: Installed, include: boolean) => {
  const { g, p } = data
  if (!include) g.run!.flags['excluded:' + p.uid] = g.flags['breach:' + p.server]
  return installTriggers(data)
})

const includeInBreach = ask({ choose: 'include-in-breach' }, ({ g, p }: Installed) => {
  const name = isVisible('runner', p) ? cardName(p) : msg('the newly installed root card')
  // A forced encounter can reinstall the card that caused it. Once
  // stealing and trashing are locked, another access can repeat forever.
  return g.yes('runner', msg('Include {0} in this breach?', name), undefined, g.run?.accessLock ? 'accessLimit' : undefined)
}, breachChoice)

function installTriggers({ g, p, conflicts }: Installed) {
  return g.triggers({ event: 'install', target: p, intrinsic: g.abilitiesOf(p).install && true, conflicts })
}
