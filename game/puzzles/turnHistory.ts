import { centralIds } from '../engine/state.ts'
import { openingSerial, type Puzzle, type Slot } from './types.ts'
import type { Side } from '../types.ts'

// These are the counts in a saved position. A completed basic action and
// an occurrence have different lifetimes: e.g. a card can start a run
// without the Runner taking the basic run action.
type Fact = { key: string; label: string; detail?: string; server?: string; side?: Side; once?: boolean }
export const actionHistory: Fact[] = [
  { key: 'action:credit', label: 'Gain 1 credit' },
  { key: 'action:draw', label: 'Draw 1 card' },
  { key: 'action:install', label: 'Install' },
  { key: 'action:run', label: 'Run', side: 'runner' },
  { key: 'resourceActions', label: 'Ability', detail: 'Resource', side: 'runner' },
  { key: 'action:event', label: 'Play', detail: 'Event', side: 'runner' },
  { key: 'action:remove-tag', label: 'Remove tag', side: 'runner' },
  { key: 'action:operation', label: 'Play', detail: 'Operation', side: 'corp' },
  { key: 'action:advance', label: 'Advance', side: 'corp' },
  { key: 'action:expend', label: 'Expend', side: 'corp' },
  { key: 'action:purge', label: 'Purge', side: 'corp' },
  { key: 'action:trash-resource', label: 'Trash resource', side: 'corp' },
]
export function turnHistory(sites: string[]): { current: Fact[]; previous: Fact[] } {
  const at = (kind: string, label: string) => sites.map(server => ({ key: kind + ':' + server, label, server }))
  return {
    current: [
      { key: 'spendInstalled', label: 'Paid from an installed card' },
      { key: 'companion', label: 'Installed or paid from a companion' },
      { key: 'hardwareUsesInRun', label: 'Used hardware during a run' },
      { key: 'agendaOpCredit', label: 'Gained credits from an agenda or operation' },
      { key: 'gainedRunClick', label: 'Gained a click during a run' },
      { key: 'score', label: 'Score' },
      { key: 'scoredPoints', label: 'Score', detail: 'Agenda points' },
      { key: 'steal', label: 'Steal' },
      { key: 'runnerTrash', label: 'Trashed a Corp card' },
      { key: 'firstInstalledCorpTrash', label: 'Trashed an installed Corp card', once: true },
      { key: 'firstFactionTrash', label: 'Corp trashed a card of the Runner’s faction', once: true },
      { key: 'firstStackOrGripTrash', label: 'Trashed from grip or stack', once: true },
      { key: 'accessed', label: 'Access', once: true },
      { key: 'accessTrash', label: 'Trash', detail: 'Access' },
      { key: 'trashedEvents', label: 'Trash', detail: 'Event' },
      { key: 'tagged', label: 'Tag' },
      { key: 'removedTags', label: 'Remove tag' },
      { key: 'purges', label: 'Purge' },
      { key: 'install:program', label: 'Install', detail: 'Program' },
      { key: 'install:hardware', label: 'Install', detail: 'Hardware' },
      { key: 'installedVirus', label: 'Install', detail: 'Virus' },
      { key: 'played:event', label: 'Play', detail: 'Event' },
      { key: 'playedRunEvent', label: 'Play', detail: 'Run event' },
      { key: 'double', label: 'Play', detail: 'Double subtype', once: true },
      { key: 'revealed', label: 'Reveal', once: true },
      { key: 'played:operation', label: 'Play', detail: 'Operation' },
      { key: 'iceRezzed', label: 'Rez', detail: 'Ice' },
      { key: 'encounters', label: 'Encounter ice' },
      { key: 'breakOuter', label: 'Broke all subroutines on outermost ice' },
      { key: 'brokeWeakIce', label: 'Broke a subroutine on ice with 0 or less strength', once: true },
      { key: 'runs', label: 'Run', detail: 'Any server' },
      { key: 'success', label: 'Successful run', detail: 'Any server' },
      ...at('rootInstall', 'Install').map(f => ({ ...f, detail: 'Root' })),
      ...at('ran', 'Run'), ...at('success', 'Successful run'), ...at('breach', 'Breach'),
    ],
    previous: [
      { key: 'lastSteal', label: 'Steal' },
      { key: 'lastTrash', label: 'Trashed a Corp card' },
      { key: 'lastSuccess', label: 'Successful run', detail: 'Any server' },
      ...at('lastSuccess', 'Successful run'),
    ],
  }
}

type Flags = Record<string, number>
const counted = (f: Flags) => actionHistory.map(({ key }) => f[key] ?? 0).filter(Boolean)
const sum = (counts: number[]) => counts.reduce((total, n) => total + n, 0)
export function otherActions(f: Flags) {
  return Math.max(0, (f.actions || f.acted || 0) - sum(counted(f)))
}
export function countActions(f: Flags, other: number) {
  const counts = counted(f)
  if (other) counts.push(other)
  if (counts.length) {
    f.acted = 1
    f.actions = sum(counts)
    f.distinct = counts.length
  } else {
    delete f.acted
    delete f.actions
    delete f.distinct
  }
}

// Explicit counts may include events caused by other cards. Fill in the
// minimum implied by the position without playing actions or firing effects.
export function openingFlags(f: Flags, active: Side) {
  const atLeast = (key: string, n?: number) => {
    if (n && !(f[key] >= n)) f[key] = n
  }
  const counts = counted(f)
  atLeast('actions', Math.max(sum(counts), Number(!!f.acted)))
  atLeast('acted', Number(!!f.actions))
  atLeast('distinct', counts.length + Number(!!otherActions(f)))
  atLeast('basicDraw', f['action:draw'])
  atLeast('draw:' + active, f.basicDraw)
  atLeast('played:event', f['action:event'])
  atLeast('played:event', f.playedRunEvent)
  atLeast('played:operation', f['action:operation'])
  atLeast('purges', f['action:purge'])
  atLeast('removedTags', f['action:remove-tag'])
  atLeast('runnerTrash', f.accessTrash)
  atLeast('runnerTrash', Number(!!f.firstInstalledCorpTrash))
  atLeast('accessed', Number(!!f.accessTrash))
  atLeast('encounters', Math.max(f.breakOuter ?? 0, f.brokeWeakIce ?? 0))
  atLeast('install:program', f.installedVirus)
  atLeast('runs', f['action:run'])
  atLeast('lastSuccess:hq', f.lastHQ)
  atLeast('lastHQ', f['lastSuccess:hq'])
  for (const [key, n] of Object.entries(f)) {
    if (key.startsWith('success:')) atLeast('ran:' + key.slice(8), n)
  }
  for (const [kind, total] of [['ran', 'runs'], ['success', 'success'], ['lastSuccess', 'lastSuccess'], ['rootInstall', 'installedRoot']]) {
    const sites = Object.keys(f).filter(key => key.startsWith(kind + ':'))
    atLeast(total, sum(sites.map(key => f[key])))
  }
  atLeast('runs', f.success)
  const mark = centralIds.find(id => f['mark:' + id])
  if (mark) {
    atLeast('markSuccess', f['success:' + mark])
    atLeast('endedOnMark', f['ran:' + mark])
  }
}

// Preserve "this turn" when switching which seat opens the puzzle.
export function changeOpening(p: Puzzle, next: Puzzle): Puzzle {
  const serial = openingSerial(next)
  if (openingSerial(p) === serial) return next
  const update = (s: Slot): Slot => typeof s === 'string' ? s : {
    ...s,
    ...(s.installed !== undefined && { installed: serial }),
    ...(s.marks && { marks: Object.fromEntries(Object.keys(s.marks).map(k => [k, serial])) }),
    ...(s.hosted && { hosted: s.hosted.map(update) }),
  }
  const seat = (s: Puzzle['corp']) => ({ ...s, identity: update(s.identity), scored: s.scored?.map(update) })
  return { ...next, corp: seat(next.corp), runner: seat(next.runner), rig: next.rig?.map(update),
    servers: next.servers?.map(s => ({ ...s, ice: s.ice?.map(update), root: s.root?.map(update) })) }
}
