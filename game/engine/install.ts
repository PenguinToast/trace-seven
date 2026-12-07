import { cardName, joinMessages, labeled, msg } from './messages.ts'
import * as L from './logMessages.ts'
import type { Flow, Piece, Site } from './api.ts'
import type { Match } from './match.ts'
import { affordableInstall, affordableHosts, conflicts, installFee, canHostOnIce } from './installPlan.ts'
import { def, printed, sub, title } from './pieces.ts'
import { hqVisible, isVisible } from './projection.ts'
import { bag } from './state.ts'

const installOrigin = (g: Match, p: Piece) => ({
  zone: p.zone, handUid: p.zone === 'hand' ? p.uid : undefined, source: g.resources.identitySource,
})

export function* installAndRez(g: Match, p: Piece, totalDiscount: number): Flow {
  const free = totalDiscount === Infinity
  yield* install(g, p, undefined, totalDiscount, undefined, !free)
  if (p.zone !== 'installed') return
  const additional = !free && !!g.abilitiesOf(p).additionalRezCost
  if (!additional || (yield* g.yes('corp', msg('Pay the additional rez cost?'), p)))
    yield* g.rez(p, free ? Infinity : p.marks.rezAllowance)
  if (p.zone === 'installed' && !p.rezzed) g.revealCards('corp', [p])
}

export function* install(
  g: Match,
  p: Piece,
  server?: string,
  discount = 0,
  position?: number,
  split = false,
): Flow {
  if (!g.canInstall(p, discount)) return
  if (p.owner === 'corp') yield* installCorp(g, p, server, discount, position, split)
  else yield* installRunner(g, p, discount)
}

function* installCorp(
  g: Match,
  p: Piece,
  server: string | undefined,
  discount: number,
  position: number | undefined,
  split: boolean,
): Flow {
  const d = def(p)
  if (!server) {
    server = yield* g.installDestination(
      p,
      msg('Where should {0} be installed?', cardName(title(p))),
      g.destinations(p),
      discount,
      split,
    )
  }
  if (!g.destinations(p).some((s) => s.id === server)) return
  if (p.zone === 'hand') g.flags.installedHQ = 1
  let site = g.servers.find((s) => s.id === server)
  if (!site) {
    const num = ++g.installs.lastRemote
    site = { id: 'remote' + num, label: 'Server ' + num, ice: [], root: [] }
    g.servers.push(site)
  }
  const ice = p.card.type === 'ice'
  const row = ice ? site.ice : site.root
  // An emptied server survives checkpoints during payment and nested installs.
  const nested = g.installs.pending.has(site)
  g.installs.pending.add(site)
  const replacing = yield* chooseReplacements(g, p, site, row, discount)
  if (replacing.length) {
    if (position !== undefined)
      position = row.slice(0, position).filter((t) => !replacing.includes(t)).length
    g.flags.installTrash = (g.flags.installTrash ?? 0) + 1
    yield* g.trashMany(replacing, 'corp')
    g.flags.installTrash--
  }
  if (!g.servers.includes(site)) g.servers.push(site)
  p.marks.fullCost = installFee(g, p, 0, site.id)
  if (split) discount = yield* splitDiscount(g, p, site, discount)
  yield* g.fund('corp', installFee(g, p, discount, site.id), { purpose: 'install', target: p })
  if (hqVisible(g, p)) g.log(L.corp(L.text('Corp installs {card} from {server}', { card: L.card(title(p)), server: L.msg('HQ') })))
  const origin = installOrigin(g, p)
  g.detach(p)
  p.server = site.id
  p.marks.notHQ = +(p.zone !== 'hand')
  p.zone = 'installed'
  p.faceup = !!d.faceup
  if (p.faceup) g.resources.publish(p, 'Install')
  p.rezzed = false
  p.uid = g.uid()
  row.splice(position ?? row.length, 0, p)
  if (!nested) g.installs.pending.delete(site)
  // CR 6.2.4-6. An empty current position still exists. A default
  // (outermost) install is outside even that empty position.
  if (ice && position !== undefined && g.run?.server === site.id && position < g.run.position)
    g.run.position++
  g.transcript.install(L.line('corp', ice ? 'ice' : 'other', L.text(ice ? 'Corp installs ice protecting {server}'
    : 'Corp installs a card in {server}', { server: L.server(site) })), p, origin)
  yield* finishInstall(g, p)
}

function* chooseReplacements(g: Match, p: Piece, site: Site, row: Piece[], discount: number): Flow<Piece[]> {
  // Consume only this installation's plan, before nested reactions can use it.
  const plan = g.installs.plan
  if (plan?.incoming === p.uid && plan.site === site) {
    g.installs.plan = undefined
    return plan.replacing
  }
  // CR 8.5.16c. Mandatory and voluntary replacements are trashed together.
  const replacing = conflicts(g, p, site.id)
  while (row.length > replacing.length) {
    const required = p.card.type === 'ice' &&
      installFee(g, p, discount, site.id) - replacing.length > g.money('corp', 'install', p)
    const discard = yield* g.pick(
      'corp',
      required ? msg('Trash ice to afford this install') : msg('Trash an existing card before installing?'),
      row.filter((t) => !replacing.includes(t)),
      !required,
      p,
      { purpose: 'replace' },
    )
    if (!discard) break
    replacing.push(discard)
  }
  return replacing
}

// CR 1.16.2f and 8.5.16d. Install and rez can use different funds.
function* splitDiscount(g: Match, p: Piece, site: Site, total: number): Flow<number> {
  const available = g.money('corp', 'install', p)
  const hosted = available - g.corp.credits
  let discount = Math.min(
    total,
    p.marks.fullCost,
    Math.max(p.marks.fullCost - hosted, total - (p.card.cost ?? 0), 0),
  )
  if (g.manualFunding.corp) {
    const choices = [discount]
    for (let i = 0; i <= total; i++)
      if (i !== discount && installFee(g, p, i, site.id) <= available) choices.push(i)
    const selected = yield* g.choose(
      'corp',
      msg('Divide the install and rez discount'),
      choices.map((i) => ({ value: i, mode: i, ...labeled(msg('{0} off install · {1} off rez', i, total - i)) })),
      p,
    )
    discount = choices[selected]
  }
  p.marks.rezAllowance = total - discount
  return discount
}

function* installRunner(g: Match, p: Piece, discount: number): Flow {
  const d = def(p)
  const origin = installOrigin(g, p)
  // CR 8.5.16a. Cost-paid reactions can do damage during a run.
  // The incoming card is out of the grip, but not yet active.
  if (p.zone === 'hosted') p.host = undefined
  g.detach(p)
  p.zone = 'installing'
  p.faceup = true
  g.runner.other.push(p)

  const hosts = affordableHosts(g, p, discount)
  if (hosts.length) {
    const h = yield* g.pick('runner', msg('Where do you want to install {0}?', cardName(title(p))), hosts, affordableInstall(g, p, discount), p, {
      purpose: 'host',
      visibleVerb: host => joinMessages([msg('Host here'), msg('{0}₡', installFee(g, p, discount + def(host).hostDiscount!(g, host, p)))]),
      declineLabel: msg('Install separately · {0}₡', installFee(g, p, discount)),
      hint: msg('If the host leaves play, its hosted cards are trashed.'),
    })
    if (h) {
      p.host = h
      discount += def(h).hostDiscount!(g, h, p)
    }
  }
  if (d.hostIce)
    p.host = yield* g.pick(
      'runner',
      msg('Choose ice to host {0}', cardName(title(p))),
      g.servers.flatMap((s) => s.ice.filter(canHostOnIce)),
      false, p, { purpose: 'hostOnIce' },
    )
  if (p.card.type === 'program') yield* makeRoomForProgram(g, p, discount)
  const fee = installFee(g, p, discount)
  yield* g.fund('runner', fee, { purpose: 'install', target: p })
  const replacing = conflicts(g, p)
  p.marks.installFee = fee
  g.detach(p)
  p.zone = 'installed'
  p.faceup = true
  g.rig.push(p)
  if (d.recurring) g.store(p, d.recurring - (p.counters.credit || 0))
  g.transcript.install(L.runner(L.text('Runner installs {card}', { card: L.card(title(p)) })), p, origin)
  yield* finishInstall(g, p, replacing)
}

// CR 8.5.6c / 8.5.16c. Full stops allow voluntary program trashing
// even when there is enough memory. Fast play assumes none.
function* makeRoomForProgram(g: Match, p: Piece, discount: number): Flow {
  const replacing: Piece[] = []
  let freed = 0
  while (true) {
    const required = g.memory() - freed + (p.card.memory ?? 0) > g.maxMemory()
    if (!required && !g.manualWindows.runner) break
    const old = yield* g.pick(
      'runner',
      required ? msg('Free memory · Trash a program') : msg('Trash a program before installing?'),
      g.rig.filter(
        (r) =>
          printed(r)?.type === 'program' &&
          r !== p.host &&
          !replacing.includes(r) &&
          affordableInstall(g, p, discount, [...replacing, r]),
      ),
      !required,
      p,
      { purpose: 'replace' },
    )
    if (!old) break
    replacing.push(old)
    freed += old.card.memory ?? 0
  }
  if (replacing.length) yield* g.trashMany(replacing, 'runner')
}

// CR 8.8.4b. Replace a card in place. There is no install cost or
// optional trash, but the incoming card still meets install triggers.
export function* swapCorpCard(g: Match, old: Piece, next: Piece, from?: 'hq'): Flow {
  const site = g.servers.find((s) => s.id === old.server)
  const origin = installOrigin(g, next)
  if (!site || (origin.zone !== 'hand' && origin.zone !== 'discard')) return
  const row = old.card.type === 'ice' ? site.ice : site.root
  const index = row.indexOf(old)
  if (index < 0) return
  const hosted = g.hosted(old)
  const r = g.run
  const position = r?.position
  if (hqVisible(g, next)) g.log(L.corp(L.text('Corp installs {card} from {server}', { card: L.card(title(next)), server: L.msg('HQ') })))
  // Only an ability that explicitly swaps with HQ announces the pile.
  // Mitra Aman can also choose from Archives without changing either count.
  g.move(old, origin.zone, old.owner, from === 'hq' ? 'hqSwap' : 'privateSwap')
  g.detach(next)
  next.uid = g.uid()
  next.zone = 'installed'
  next.server = site.id
  next.marks = bag()
  next.marks.notHQ = +(origin.zone !== 'hand')
  next.faceup = !!def(next).faceup
  next.rezzed = false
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
  g.transcript.install(L.corp(L.text('Corp swaps a card in {server}', { server: L.server(site) })), next, origin, true)
  yield* finishInstall(g, next, hosted)
}

function* finishInstall(g: Match, p: Piece, conflicts?: Piece[]): Flow {
  if (p.server && p.card.type !== 'ice') {
    const key = 'rootInstall:' + p.server
    g.flags[key] = (g.flags[key] || 0) + 1
  }
  if (sub(p, 'companion')) g.flags.companion = (g.flags.companion || 0) + 1
  p.installed = g.serial
  g.flags['install:' + p.card.type] = (g.flags['install:' + p.card.type] || 0) + 1
  if (p.owner === 'runner' && g.heistEffects) yield* g.heistEffects.runnerInstall(g, p)
  // CR 7.4.6a: decide before install reactions. This exclusion lasts
  // only for this breach, and the choice must not expose the new card.
  if (p.owner === 'corp' && p.card.type !== 'ice' && g.run?.flags['breaching:' + p.server]) {
    const name = isVisible('runner', p) ? cardName(title(p)) : msg('the newly installed root card')
    if (!(yield* g.yes('runner', msg('Include {0} in this breach?', name))))
      g.run.flags['excluded:' + p.uid] = g.flags['breach:' + p.server]
  }
  yield* g.triggers({ event: 'install', target: p, extra: g.abilitiesOf(p).install, conflicts })
}
