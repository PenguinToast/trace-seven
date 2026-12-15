import { useEffect, useMemo, useState } from 'react'
import type { LogPage, Snapshot } from '../../protocol.ts'
import { legacyLog } from '../../engine/legacyLog.ts'
import type { StructuredLog } from '../../engine/logMessages.ts'
import { logWindow } from '../../logEvents.ts'
import { rpc, spectatorSession } from '../client.ts'
import type { ChangeStep } from './changeSummary.ts'
import { projectLogPage } from './logHistory.ts'

export type LogStart = { step: number; opening?: StructuredLog[] }
type Loaded = {
  start: LogStart
  lines: StructuredLog[]
  history?: ChangeStep[]
  earlier?: number
  failed?: { session?: string }
}

const captions = (lines: (StructuredLog | string)[]) =>
  lines.map(line => typeof line === 'string' ? legacyLog(line) : line)

// The server fixes the audience at authorization. Old servers respond with
// captions alone. Keep live details in that case, including the latest one.
export function useLiveLog(snap: Snapshot, open: boolean, start: LogStart | undefined, added: StructuredLog[], observed: ChangeStep[], draftLog?: StructuredLog[]) {
  const [loaded, save] = useState<Loaded>()
  const current = loaded?.start === start ? loaded : undefined
  const { brief, perspective, admin, view } = snap
  const { id: match, branch } = brief
  const op = admin ? 'adminLog' : perspective ? 'spectatorLog' : 'log'
  const near = perspective === 'omni' || perspective === 'public' ? view.side : undefined
  const earlier = current?.earlier
  // Socket-bound reads cannot resume at hello. A new authorized board
  // retries the interrupted load once, even if its decision didn't change.
  const session = spectatorSession(brief)
  const failed = !!current?.failed && current.failed.session === session
  // A run of silent decisions can leave fewer than twelve new lines in
  // the tail. Finish that history before displaying ungrouped older lines.
  const fetch = !draftLog && !!start && !start.opening && !failed && (!current ||
    (earlier === undefined ? !!current.failed : open || current.lines.length + added.length < 12))
  useEffect(() => {
    if (!start || !fetch) return
    let active = true
    async function load(start: LogStart) {
      const request = (revision: number, after?: number) =>
        rpc<LogPage | (StructuredLog | string)[]>(op, { match, branch, revision, perspective, structured: true, details: true, after })
      if (earlier === undefined) {
        const page = await request(start.step)
        if (!active) return
        if (Array.isArray(page)) {
          save({ start, lines: captions(page) })
          return
        }
        save({ start, ...projectLogPage(page, near), earlier: page.previous?.step })
        return
      }
      let lines: StructuredLog[] = []
      const pages: ChangeStep[][] = []
      for (let after = -1; after < earlier;) {
        const page = await request(earlier, after)
        if (!active) return
        if (Array.isArray(page)) {
          // An older replica ignores the cursor and returns every caption
          // through the cutoff. Keep any details we already projected.
          lines = captions(page)
          break
        }
        const last = page.steps.at(-1)?.step
        if (last === undefined || last <= after || last > earlier || (page.previous?.step ?? -1) !== after)
          throw Error('Incomplete match log')
        const part = projectLogPage(page, near)
        lines.push(...part.lines)
        pages.push(part.history)
        after = last
      }
      save({ start, lines: lines.concat(current!.lines), history: current!.history!.concat(...pages.reverse()) })
    }
    load(start).catch(() => {
      if (active) save({ start, lines: [], ...current, failed: { session } })
    })
    return () => { active = false }
  }, [start, fetch, earlier, match, branch, perspective, op, near, session])
  const history = useMemo(() => current?.history
    ? observed.filter(b => b.step > current.start.step).concat(current.history) : observed, [current, observed])
  const initial = start?.opening ?? (current && !current.failed && earlier === undefined ? current.lines : undefined)
  const lines = useMemo(() => draftLog ?? (initial ? initial.concat(added) : logWindow(view)), [draftLog, initial, added, view])
  // A previous server can supply just the recent window for a draft.
  // No saved match exists to fetch earlier pages from, even on retry.
  const partial = draftLog ? (view.logCount ?? 0) > lines.length : !initial
  const retry = draftLog ? undefined : () => save(current?.history ? { ...current, failed: undefined } : undefined)
  return { history, lines, partial, failed, retry }
}
