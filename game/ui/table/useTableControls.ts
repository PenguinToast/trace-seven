import { useState, useEffect, useRef, useMemo, useLayoutEffect, type ReactNode } from 'react'
import { choiceLinks } from './choiceLinks.ts'
import { pickDraft } from '../cards/pickDraft.ts'
import { identityChoice } from './choiceLabels.ts'
import { board, canKeepAll, cardChoices, discardPrompt, isCardPick } from './board.ts'
import { useActionPreview } from './actionPreview.ts'
import { useBreakSelection } from './Subroutines.tsx'
import type { Action, Face, Side } from '../../types.ts'
import { sides, type BoardPlan, type Snapshot, retiredChapter } from '../../protocol.ts'
import type { Chapter } from '../../story/index.ts'
import type { Boundary } from './matchBoundary.ts'
import { recommend } from '../../ai.ts'
import { title } from '../shared.tsx'
import { coach } from '../../story/coach.ts'
import { useStored } from '../storage.ts'
import type { LogReplay } from './matchLog.tsx'
import type { Review } from './Review.tsx'
import { centrals, describeBoard, discardName, guidePoint, pileOf, type GuidePoint } from './presentation.ts'
import { discardButton, focusServer, followLesson, followPlay, reveal, runTarget } from './focus.ts'
import { useTableMotion } from './motion.tsx'

export type TableProps = {
  boundary?: Boundary
  viewingControls?: ReactNode
  navigation?: { warning?: string; report?: () => void; afterAbandon?: () => void; render: (close: () => void, log: () => void) => ReactNode }
  puzzle?: import('../puzzles.tsx').PuzzleControls
  logReplay?: LogReplay
  snap: Snapshot
  chapter?: Chapter
  opponentOnline?: boolean
  waiting?: boolean
  command?: (key: string, plan?: BoardPlan) => Promise<unknown>
  retry?: () => void
  review?: Review
  result: ReactNode
}

// Keep one selection, command guard and lesson filter across the board,
// action list and discard dialogs. All three act on the same snapshot.
export function useTableControls({ snap, waiting, command, review, result }: TableProps) {
  const { view: v, brief: b } = snap
  const side = v.side
  const learning = b.runId === 'lessons'
  const [tutorial, setTutorial] = useStored(learning ? 'coaching' : 'campaign-tips', learning)
  const instruction = command && snap.instruction
  const scripted = command && b.lesson && !snap.independent
  const coaching = !retiredChapter(b) && (v.mission || learning)
  const tip = tutorial && command && !instruction && coaching ? coach(v) : undefined
  const [chosen, setChosen] = useState<Face>(),
    [zone, inspect] = useState<{ title: string; faces: Face[]; side?: Side; discard?: Side; detail?: Face; host?: Face; links?: string }>()
  const [more, setMore] = useState(false),
    [popup, open] = useState(''),
    [pending, setPending] = useState<string>()
  const [advice, setAdvice] = useState<ReturnType<typeof recommend>>()
  const [drag, setDrag] = useState('')
  const [quick, setQuick] = useStored('quickPlay', true)
  const [stackCopies, setStackCopies] = useStored('stackCopies', true)
  const [replace, setReplace] = useState<Action>()
  const keyboardMove = useRef(false)
  const focusAfter = useRef<number | undefined>(undefined)
  const allActions = useMemo(
    () => (!command ? [] : instruction ? v.actions.filter((a) => a.key === instruction.key) : v.actions),
    [v, !!command, instruction?.key],
  )
  const coachingDeck = learning && tutorial && side === 'runner' ? snap.decklist : undefined
  const discard = useMemo(() => {
    if (instruction && !instruction.keep) return
    const prompt = discardPrompt(v, allActions)
    return prompt && { ...prompt, coachingDeck, required: instruction?.keep }
  }, [allActions, instruction, v, coachingDeck])
  const actions = useMemo(() => discard ? allActions.filter(a => !a.discardCount) : allActions, [allActions, discard])
  const menu = useMemo(() => board(v, actions, chosen, !!instruction), [v, actions, chosen, !!instruction])
  const links = useMemo(() => choiceLinks(v), [v])
  const preview = useActionPreview(menu, drag)
  const picks = useMemo(() => instruction ? undefined : cardChoices(v, actions), [v, actions, instruction])
  const decisionId = b.id + ':' + b.branch + ':' + b.revision
  const busy = pending === decisionId
  // Effects with a fixed server have no destination button. Let the Corp
  // request a review on their next card pick, only for this decision.
  const [editDecision, setEditDecision] = useState<string>()
  const editInstall = editDecision === decisionId
  const setEditInstall = (edit: boolean) => setEditDecision(edit ? decisionId : undefined)
  const [draft, setDraft] = useState<{ decision: string; keys: string[] }>()
  const draftKeys = draft?.decision === decisionId ? draft.keys : undefined
  const editDraft = (keys: string[]) => setDraft({ decision: decisionId, keys })
  const selection = pickDraft(v, picks, draftKeys, editDraft)
  const [picker, setPicker] = useState<{ decision: string; shown: boolean }>()
  const showPicks = (shown: boolean) => setPicker({ decision: decisionId, shown })
  const picking = picks && !chosen && !zone && !popup && !snap.rewind &&
    (picker?.decision === decisionId ? picker.shown : picks.automatic)
  const taught = instruction ? allActions[0] : undefined
  const breaks = useBreakSelection(instruction ? [] : actions, chosen)
  const [returnZone, setReturnZone] = useState<typeof zone>()
  const cancel = () => {
    setReturnZone(undefined)
    breaks.clear()
    setChosen(undefined)
    setMore(false)
    setAdvice(undefined)
  }
  const back = () => {
    if (keyboardMove.current && chosen) {
      const s = sides.find((s) => v[s].discard.includes(chosen))
      const origin = s
        ? discardButton(s)
        : document.querySelector<HTMLElement>('.table [data-uid="' + CSS.escape(chosen.uid) + '"]')
      origin?.focus()
    }
    cancel()
    if (returnZone) inspect(returnZone)
  }
  const chooseInstall = (action: Action) => {
    if (!command || busy || waiting || snap.rewind || !action.serverInstall || !actions.includes(action)) return
    setReplace(action)
  }
  const pressed = (key: string, confirmed = false, plan: BoardPlan = {}, drop?: DOMRect) => {
    if (!command || busy || waiting || snap.rewind) return
    const a = allActions.find((a) => a.key === key)
    if (a && selection && isCardPick(a) && !plan.pickKeys) {
      selection.toggle(a)
      inspect(undefined)
      cancel()
      if (picks?.automatic) showPicks(true)
      return
    }
    if (a?.serverInstall && plan.trashInstalled === undefined) {
      if (!canKeepAll(a) || (editInstall && isCardPick(a))) return chooseInstall(a)
      // Includes selecting a card when an effect supplies the destination.
      plan = { ...plan, trashInstalled: [] }
    }
    if (!confirmed && a?.replaces?.length) {
      setReplace(a)
      return
    }
    setReplace(undefined)
    if (a && keyboardMove.current) focusAfter.current = b.revision
    motion.rememberPlay(a, plan.trashInstalled, drop)
    setPending(decisionId)
    // Hold the selected destination layout until its replacement arrives.
    // Clearing it here collapses New remote and the hand between frames.
    if (!a) cancel()
    inspect(undefined)
    if (popup !== 'timing') open('')
    command(key, plan).finally(() => setPending(id => id === decisionId ? undefined : id))
  }
  const breakSelected = (source: Action) => {
    const offer = breaks.sources.find(a => a === source)
    if (offer) pressed(offer.key, false, { breakPlan: { ice: offer.breakQuote.ice, subs: breaks.picked } })
  }
  const playAt = (a: Action, site?: string, drop?: DOMRect) => {
    if (site && a.runTargets && !a.runTargets.includes(site)) return
    pressed(a.key, false, site && a.runTargets ? { runServer: site } : {}, drop)
  }
  const select = (f: Face) => {
    inspect(undefined)
    cancel()
    if (zone) setReturnZone(zone)
    if (breaks.sources.some(a => a.card === f.uid)) breaks.pick(breaks.picked)
    setChosen(f)
  }
  const onMove = !snap.spectator && v.decision === side
  const covered = !!result && !review
  useLayoutEffect(() => {
    if (!covered) return
    open('')
    cancel()
    inspect(undefined)
    document.querySelector<HTMLElement>('.table .overlay')?.focus({ preventScroll: true })
  }, [covered])

  // Reset before React commits the new decision. Measuring it once with
  // the previous selection still active produces the wrong landing slots.
  const [selectionView, setSelectionView] = useState(v)
  if (selectionView !== v) {
    setSelectionView(v)
    setReplace(undefined)
    cancel()
    inspect(undefined)
  }
  const motion = useTableMotion(snap, review, stackCopies)
  const siteRow = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (
      !onMove ||
      busy ||
      waiting ||
      popup ||
      focusAfter.current === undefined ||
      b.revision <= focusAfter.current
    )
      return
    focusAfter.current = undefined
    if (keyboardMove.current && document.activeElement === document.body)
      document.querySelector<HTMLElement>('.discardHand, .task')?.focus({ preventScroll: true })
  }, [busy, waiting, onMove, b.revision, popup])
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (e.repeat && e.key === 'Enter' && (e.target as HTMLElement)?.closest('.table')) e.preventDefault()
      if (
        document.querySelector('dialog[open]') ||
        (e.key === 'Escape' && document.querySelector('.statTip:popover-open')) ||
        e.target instanceof HTMLInputElement ||
        e.metaKey ||
        e.ctrlKey ||
        e.altKey ||
        e.repeat
      )
        return
      keyboardMove.current = true
      if (e.key === 'l' && !covered && !(e.target instanceof HTMLSelectElement)) open('log')
      if (e.key === 'Escape') {
        if (breaks.picked.length) breaks.clear()
        else if (chosen || more || advice) back()
        else if ((e.target as HTMLElement)?.closest('.serverrow'))
          document.querySelector<HTMLElement>('.task')?.focus()
      }
      if (e.key === 'h' && command && !v.winner && !scripted) pressed('hold')
      if (e.key === 'r' && actions.some((a) => a.kind === 'run')) {
        cancel()
        requestAnimationFrame(() =>
          focusServer(
            siteRow.current?.querySelector<HTMLElement>('[data-site="hq"] .sitename[data-action]') ??
              siteRow.current?.querySelector<HTMLElement>('.sitename[data-action]'),
          ),
        )
      }
      if (e.key.startsWith('Arrow') && (e.target as HTMLElement)?.closest('.serverrow')) {
        const sites = [...siteRow.current!.querySelectorAll<HTMLElement>('.sitename[data-action], .addSite')]
        if (!sites.length) return
        e.preventDefault()
        const index = sites.indexOf(document.activeElement as HTMLElement)
        const next = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : -1
        focusServer(sites[index < 0 ? 0 : (index + next + sites.length) % sites.length])
      }
      if (['ArrowUp', 'ArrowDown'].includes(e.key) && (e.target as HTMLElement)?.closest('.task')) {
        if (e.target instanceof HTMLSelectElement) return
        const options = [...document.querySelectorAll<HTMLButtonElement>('.breakPicker button:enabled:not([popovertarget]), :is(.commands, .traceBid) [data-action]:enabled')]
        if (!options.length) return
        e.preventDefault()
        const index = options.indexOf(document.activeElement as HTMLButtonElement)
        const down = e.key === 'ArrowDown'
        options[
          index === -1
            ? down
              ? 0
              : options.length - 1
            : (index + (down ? 1 : -1) + options.length) % options.length
        ].focus()
      }
    }
    window.addEventListener('keydown', keys)
    return () => window.removeEventListener('keydown', keys)
  })
  useLayoutEffect(() => {
    const row = siteRow.current
    if (!row) return
    // When rejoining a wide board, start on the active run or near the centrals.
    const opening = v.turn === 0 && !review ? v.mission?.targets[0] : undefined
    const id = v.run?.server ?? opening ?? 'hq'
    const site = row.querySelector<HTMLElement>('[data-site="' + id + '"]')
    if (!site) return
    const rect = site.getBoundingClientRect(),
      bounds = row.getBoundingClientRect()
    if (rect.left < bounds.left || rect.right > bounds.right)
      row.scrollLeft += rect.left - bounds.left - (row.clientWidth - rect.width) / 2
  }, [])
  const site = taught && menu.targets.keys().next().value
  const guidedPile = pileOf(menu, taught)
  const guide: GuidePoint | undefined =
    taught &&
    (discard?.required && !chosen
      ? { hint: 'Mark ' + discard.count + (discard.count === 1 ? ' card' : ' cards') + ', then confirm.' }
      : guidedPile
      ? { card: taught.card, hint: 'Choose ' + title(menu.cards.get(taught)!) + ' in ' + discardName(guidedPile) }
      : guidePoint(v, taught, chosen, site))
  const control = (a?: Action) => ({
    'data-action': a?.key,
    'data-hint': a && a.key === advice?.action.key ? true : undefined,
  })
  useLayoutEffect(() => {
    if (!guide || drag || busy || waiting || document.querySelector('dialog[open]')) return
    const button = document.querySelector<HTMLElement>('.table button[data-guide], .discardHand[data-guide]')
    if (!button) return
    followLesson(button)
    if (document.activeElement === document.body || document.activeElement?.closest('.table'))
      button.focus({ preventScroll: true })
  }, [instruction?.number, taught?.key, chosen, busy, waiting, drag])

  // Some centrals are introduced between the learner's actions. On a
  // small mat the last decision can leave that end of the table offscreen.
  const newestCentral = snap.lessonBoard?.findLast(s => !!centrals[s])
  useLayoutEffect(() => {
    if (!newestCentral || !snap.lessonWatch || review) return
    const title = siteRow.current?.querySelector<HTMLElement>('[data-central="' + newestCentral + '"] .sitename')
    if (title) followPlay(title)
  }, [newestCentral])

  const signature = !instruction && (onMove || review) ? identityChoice(v) : undefined
  const decision = { ...describeBoard(v, menu, chosen), signature }
  // One arrival per resolving identity. Moving between the picker, board
  // and card details (or choosing a second target) keeps the header still.
  useLayoutEffect(() => {
    if (!signature || (review && !review.playback?.forward)) return
    const surface = picking ? '.pickSheet' : '.desk'
    document.querySelector('.table ' + surface + ' [data-identity-signature]')?.setAttribute('data-reveal', '')
  }, [b.id, signature?.uid])
  const { attention, choosingSite } = decision
  const requestHint = () => {
    cancel()
    const result = recommend({ ...v, decklist: snap.decklist })
    if (!result) return
    const routes = chosen ? board(v, actions) : menu
    const face = routes.cards.get(result.action)
    const direct = document.querySelector('.arena .face[data-action="' + CSS.escape(result.action.key) + '"]')
    if (face && !direct) setChosen(face)
    if (routes.extra.includes(result.action)) setMore(true)
    setAdvice(result)
  }
  useLayoutEffect(() => {
    if (taught || drag || zone || document.querySelector('dialog[open]')) return
    const suggested = advice && document.querySelector<HTMLElement>('.table [data-hint]')
    const pile = pileOf(menu, attention || undefined)
    // Keep the threat in view until the player selects a setup ability.
    // Otherwise an optional install in the rig can pan past the ice.
    const threat = decision.opportunity?.noBreak && !keyboardMove.current && !review && runTarget()
    const next =
      suggested ||
      threat ||
      (choosingSite && siteRow.current?.querySelector<HTMLElement>('[data-action].sitename, .addSite')) ||
      (pile && discardButton(pile)) ||
      (attention &&
        document.querySelector<HTMLElement>('.arena [data-uid="' + CSS.escape(attention.card!) + '"]')) ||
      (chosen && keyboardMove.current && document.querySelector<HTMLElement>('.commands [data-action]'))
    if (!next) return
    // On a short mat the title and its tab can be a screen apart.
    // Reveal the price/pile cue for touch, the focused title for keys.
    const tab = !keyboardMove.current && next.matches('.sitename, .addSite')
      ? next.closest('.site')?.querySelector<HTMLElement>('.siteVerb')
      : undefined
    if (keyboardMove.current) reveal(next)
    else followPlay(tab ?? next)
    if (keyboardMove.current && (chosen || suggested || choosingSite || attention?.kind === 'select'))
      next.focus({ preventScroll: true })
  }, [b.revision, chosen, advice, zone, quick, picking])
  const eligible = zone?.discard && menu.piles[zone.discard]
  useEffect(() => {
    if (eligible?.size) {
      document.querySelector<HTMLElement>('dialog .eligible .face')?.focus()
    } else if (chosen && keyboardMove.current && sides.some((s) => v[s].discard.includes(chosen))) {
      // A closed dialog returns focus to its opener. Continue on the chosen copy instead.
      const control =
        document.querySelector<HTMLElement>('.commands [data-hint], .commands [data-guide]') ||
        document.querySelector<HTMLElement>('.commands [data-action]') ||
        document.querySelector<HTMLElement>('.focusCard')
      if (!choosingSite) control?.focus()
    }
  }, [zone?.faces, chosen])

  return {
    board: {
      v, actions, menu, chosen, zone, links, quick, stackCopies, preview, timeline: motion.timeline, cardBacks: snap.cardBacks,
      discard, selection, decisionId, disabled: !!(busy || waiting || snap.rewind), drag, breaks, breakSelected,
      guide, taught, guidedPile, control, siteRow,
      pressed, playAt, chooseInstall, editInstall, setEditInstall, select, cancel, inspect, open, setDrag,
    },
    decision,
    lesson: { tutorial, setTutorial, coaching, tip, instruction, scripted },
    options: { advice, setAdvice, requestHint, more, setMore, setQuick, setStackCopies },
    picker: { picks, picking, decisionId, eligible, showPicks },
    popup, replace, setReplace, covered, keyboardMove, motion, busy, onMove, back,
  }
}

export type TableControls = ReturnType<typeof useTableControls>
export type BoardControls = TableControls['board']
