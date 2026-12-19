import { duringRun, registry, type Game, type Piece } from './api.ts'
import { sides } from './state.ts'
import { sub } from './pieces.ts'
import { isRunEvent } from './turnLimits.ts'

export function noteInstall(g: Game, p: Piece) {
  if (p.server && p.card.type !== 'ice') {
    const key = 'rootInstall:' + p.server
    g.flags[key] = (g.flags[key] || 0) + 1
  }
  if (sub(p, 'companion')) g.flags.companion = (g.flags.companion || 0) + 1
  p.installed = g.serial
  g.flags['install:' + p.card.type] = (g.flags['install:' + p.card.type] || 0) + 1
}

// Ordinals belong to the whole turn, even if the card asking for the first
// occurrence was inactive, reinstalled, or still in the stack at the time.
// Count each occurrence before testing it against the active abilities.
export function noteOccurrence(g: Game, event: string, target?: Piece) {
  const f = g.flags
  switch (event) {
    case 'fullBreak': {
      const r = g.run
      f.fullyBroken = (f.fullyBroken || 0) + 1
      if (r?.ice && !r.flags.offRun && g.servers.find(s => s.id === r.server)?.ice.at(-1) === r.ice)
        f.fullyBrokenOuter = (f.fullyBrokenOuter || 0) + 1
      break
    }
    case 'purge':
      f.purges = (f.purges || 0) + 1
      break
    case 'agendaOpCredit':
      f.agendaOpCredit = (f.agendaOpCredit || 0) + 1
      break
    case 'install':
      if (target?.card.type === 'program' && g.subtype(target, 'virus'))
        f.installedVirus = (f.installedVirus || 0) + 1
      if (target?.owner === 'corp' && target.server && target.card.type !== 'ice')
        f.installedRoot = (f.installedRoot || 0) + 1
      break
    case 'played':
      if (isRunEvent(target?.card))
        f.playedRunEvent = (f.playedRunEvent || 0) + 1
      break
    case 'trash':
      if (!f.equipmentTrashed && target && ['program','hardware'].includes(target.card.type)) {
        f.equipmentTrashed = 1
        f['firstEquipment:' + target.uid] = target.marks.trashBatch
      }
      if (target?.card.type === 'event') f.trashedEvents = (f.trashedEvents || 0) + 1
      // Buffer Drive may rescue any card from the first qualifying batch,
      // even if a reaction has already moved the first card elsewhere.
      if (target?.owner === 'runner' && target.marks.trashedFromHandOrDeck)
        f.firstStackOrGripTrash ??= target.marks.trashBatch
      break
    case 'action':
      if (g.active === 'runner' && f.resourceAction) f.resourceActions = (f.resourceActions || 0) + 1
      break
    case 'steal':
      if (g.run) g.run.flags.agendaTaken = 1
      break
    case 'avoidedTag': case 'removeTag':
      if (event === 'avoidedTag' || !f.corpRemovedTag) f.tagEscapes = (f.tagEscapes || 0) + 1
      break
    case 'runEnd':
      if (g.run?.successful && g.run.server === 'rd')
        f.successfulRDEnds = (f.successfulRDEnds || 0) + 1
      if (g.run?.successful && !['rd', 'hq', 'archives'].includes(g.run.server))
        f.successfulRemoteEnds = (f.successfulRemoteEnds || 0) + 1
      if (g.run && f['mark:' + g.run.server]) f.endedOnMark = (f.endedOnMark || 0) + 1
      break
    case 'wouldEndRun':
      // CR 9.9.5a. Count the imminent effect even when another
      // interrupt prevents it before an ordinal ability can resolve.
      if (g.run && !g.run.flags.runnerEnd)
        g.run.flags.corpEndAttempts = (g.run.flags.corpEndAttempts || 0) + 1
      break
    case 'usedHardware':
      if (duringRun(g)) f.hardwareUsesInRun = (f.hardwareUsesInRun || 0) + 1
      break
    case 'break':
      if (g.run?.ice) {
        // Boosts already have the correct lifetime across nested encounters.
        const b = g.run.boosts
        b.breaks = (b.breaks || 0) + 1
        b.firstWeakBreak = +(!f.brokeWeakIce && g.strength(g.run.ice) <= 0)
        if (b.firstWeakBreak) f.brokeWeakIce = 1
      }
  }
  // A blank identity can't trigger, but its first opportunity can pass
  // (CR 9.6.5b). Voluntary once-per-turn uses stay available.
  if (f.blank) {
    for (const side of sides) {
      const p = g[side].identity
      const d = registry[p.id]
      if (d.firstTrigger === event && d.when?.[event]?.(g, p, target)) p.marks.used = g.serial
    }
  }
}
