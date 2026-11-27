import { choiceValue, sourcePiece, type Flow, type Game, type Piece, type Option } from './api.ts'
import type { Match } from './match.ts'
import { def, modifierSources, title } from './pieces.ts'
import { isVisible } from './projection.ts'

export function* breachCards(g: Match, server: string): Flow {
  const r = g.run!,
    site = g.servers.find((s) => s.id === server)
  if (!site) return
  r.phase = 'breach'
  r.flags['breach:' + server] = 1
  g.flags['breach:' + server] = (g.flags['breach:' + server] || 0) + 1
  const mainBonus = server === 'hq' || server === 'rd' ? g.flags.nextMainAccess ?? 0 : 0
  if (mainBonus) {
    r.extra += mainBonus
    delete g.flags.nextMainAccess
  }
  yield* g.emit('breach')
  yield* g.emit('accessCount')
  let n = 1 + r.extra + g.mod('access', undefined, 'runner')
  const start = r.accessed
  const visited = new Set<string>()
  if (server === 'archives') {
    g.flags.archivesFlipped = g.corp.discard.filter((c) => !c.faceup).length
    for (const p of g.corp.discard) p.faceup = true
    if (g.flags.archivesFlipped) {
      g.disclosure++
      yield* g.emit('archivesFlipped')
    }
  }
  while (!r.ended) {
    const limited = modifierSources(g, 'oneOtherAccess', 'corp').find(t => def(t).mod?.oneOtherAccess?.(g, t))
    const newCard = (p: Piece) =>
      !visited.has(p.uid + ':' + p.zone) &&
      !r.flags['skip:' + p.uid] &&
      r.flags['excluded:' + p.uid] !== g.flags['breach:' + server] &&
      (!r.flags.onlyAccess || !!r.flags['only:' + p.uid]) &&
      (!limited || !r.flags.othersAccessed || limited.uid === p.uid)
    const visible = site.root.filter(newCard)
    if (server === 'archives') visible.push(...g.corp.discard.filter(newCard))
    const hidden =
      n <= 0
        ? []
        : server === 'hq'
        ? g.corp.hand.filter(newCard)
        : server === 'rd'
        ? g.corp.deck.filter(newCard)
        : []
    if (!hidden.length && !visible.length) break
    // Every remaining candidate is public. If none can create a decision,
    // resolve the final batch together, still counting the accesses.
    if (
      server === 'archives' &&
      !limited &&
      !r.flags.accessLimit &&
      !g.manualWindows.runner &&
      visible.every(
        (t) => t.faceup && t.zone === 'discard' && t.card.type !== 'agenda' && !def(t).access,
      ) &&
      !g.activeCards().some(
        (t) => def(t).on?.beforeArchivesAccess || def(t).on?.access || def(t).nonTrashAccess,
      )
    ) {
      r.accessed += visible.length
      g.flags.accessed = 1
      g.report(
        { kind: 'run', side: 'runner' },
        'Access ' + visible.length + ' remaining card' + (visible.length === 1 ? '' : 's') + ' in Archives',
      )
      break
    }
    let i = 0
    if (visible.length + Number(!!hidden.length) > 1) {
      // Root cards have public board slots even while unrezzed. Central
      // contents have neither a known identity nor a selectable slot.
      const options: Option[] = visible.map((p) => ({
        kind: 'choice',
        cardPick: true,
        pickPurpose: 'access',
        card: p.uid,
        ...(isVisible('runner', p) ? { label: title(p), id: p.id } : { label: g.hiddenName(p) }),
      }))
      if (hidden.length)
        options.push({
          kind: 'choice',
          pickPurpose: 'access',
          label: server === 'hq' ? 'Random card from HQ' : 'Next card from R&D',
          [choiceValue]: 'central/' + server,
        })
      i = yield { side: 'runner', phase: 'choice', prompt: 'Choose the next card to access', options }
    }
    // Count only this breach. Re-evaluate the available accesses each
    // time, as effects can change the server or end the breach early.
    const accessed = r.accessed - start
    const total = limited || r.flags.accessLimit || server === 'archives'
      ? undefined
      : accessed + visible.length + Math.min(hidden.length, Math.max(n, 0))
    let p = visible[i]
    if (!p) {
      p = hidden[server === 'hq' ? g.random(hidden.length) : 0]
      n--
    }
    visited.add(p.uid + ':' + p.zone)
    if (limited?.uid !== p.uid) r.flags.othersAccessed = 1
    yield* g.access(p, accessed + 1, total)
  }
}
export function payGrip(g: Game, n: number) {
  while (n-- > 0 && g.runner.hand.length) {
    const t = g.runner.hand[g.random(g.runner.hand.length)]
    g.move(t, 'deck')
    g.runner.deck.push(g.runner.deck.shift()!)
  }
}

const describeGrip = (n: number) => n ? ' · return ' + n + ' random grip cards' : ''

function basicAccess(access: 'leave' | 'steal' | 'trash') {
  return { kind: 'choice', access, [choiceValue]: access }
}

// A free steal is mandatory. Offer a decline only when there is an
// additional cost. Card abilities can still replace the normal access.
function stealOptions(g: Match, p: Piece): Option[] {
  const leave: Option = { ...basicAccess('leave'), label: 'Leave card' }
  if (p.card.type !== 'agenda' || g.protectedFromRunner(p) || g.run?.flags.noSteal) return [leave]
  const d = g.abilitiesOf(p)
  const grip = g.mod('stealGrip', p)
  const printed = d.stealFee?.(g, p) ?? 0
  const fees = printed ? [p] : []
  const fee = printed + g.mod('stealCost', p, undefined, fees)
  if (grip > g.runner.hand.length || g.money('runner') < fee || d.canSteal?.(g, p) === false)
    return [leave]
  const steal: Option = {
    ...basicAccess('steal'),
    creditCost: fee,
    label: 'Steal ' + title(p) + describeGrip(grip) + (d.stealLabel ?? '') + (fee ? ' · ' + fee + ' cr' : ''),
    exec: function* () {
      payGrip(g, grip)
      yield* g.payFee(fee, fees, 'steal')
      yield* g.agenda(p, 'runner')
    },
  }
  return fee || grip || d.beforeSteal ? [steal, leave] : [steal]
}

function offerAccessAbilities(g: Match, p: Piece, options: Option[]) {
  const r = g.run
  const grip = g.mod('trashGrip', p)
  const canTrash = p.zone !== 'discard' && grip <= g.runner.hand.length && !g.mod('cannotTrash', p)
  if (canTrash && p.card.trash != null) {
    const cost = Math.max(0, p.card.trash + g.mod('trashCost', p))
    const bonus = Math.min(cost, r?.flags.trashCredits || 0)
    if (g.money('runner', 'trash', p) >= cost - bonus)
      options.push({
        ...basicAccess('trash'),
        creditCost: cost - bonus,
        label: 'Trash · ' + cost + ' cr' + describeGrip(grip),
        exec: function* () {
          payGrip(g, grip)
          if (bonus && r) r.flags.trashCredits -= bonus
          yield* g.fund('runner', cost - bonus, 'trash', p)
          yield* g.trash(p, true)
          if (p.faceup) g.resources.publish(p, 'Access')
        },
      })
  }
  for (const tool of g.activeCards('runner')) {
    const d = def(tool)
    if (!d.accessAbilities || (!canTrash && !d.nonTrashAccess)) continue
    const cost = d.nonTrashAccess ? 0 : grip
    for (const option of d.accessAbilities(g, tool, p)) {
      const use = option.exec
      if (!use) continue
      options.push({
        ...option,
        access: d.nonTrashAccess ? 'ability' : 'trash',
        accessSource: tool.id,
        [sourcePiece]: tool,
        [choiceValue]: JSON.stringify(['use', tool.uid, option[choiceValue]]),
        label: option.label + describeGrip(cost),
        exec: () => {
          payGrip(g, cost)
          if (tool.card.type === 'hardware') g.payments.note('usedHardware')
          return use()
        },
      })
    }
  }
}

export function* accessDecision(g: Match, p: Piece): Flow {
  const options = stealOptions(g, p)
  offerAccessAbilities(g, p, options)
  if (p.zone === 'discard' && options.length === 1 && !options[0].exec && !g.manualWindows.runner)
    return
  const i = yield { phase: 'access', side: 'runner', prompt: 'Access · ' + title(p), focus: p, options }
  const chosen = options[i]
  if (!chosen.exec) return
  // Keep the originating effect's attribution when paying an imposed fee.
  // Other access abilities and the ordinary trash are Runner instructions.
  if (chosen[choiceValue] === 'steal') return yield* chosen.exec()
  const from = p.zone
  yield* g.controlled('runner', chosen.exec, chosen[sourcePiece] ?? p)
  if (from !== 'discard' && p.zone === 'discard') {
    g.flags.accessTrash = (g.flags.accessTrash || 0) + 1
    yield* g.emit('accessTrash', p)
  }
}
