import { rigCard } from '../../engine/visitRig.ts'
import type { useTableMotion } from './motion.tsx'
import { display, type DisplayText, type LocalizedTitle } from '../i18n/slots.ts'
import { cardLabel } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { AbilityGrid, abilityGroups } from './AbilityGrid.tsx'
import { joinMessages, msg, serverName } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef, type CSSProperties, type ReactNode } from 'react'
import { cards, cardName } from '../../catalog.ts'
import { asideAccess } from './asideAccess.ts'
import type { Action, Face, UnavailableAction, View } from '../../types.ts'
import { UnavailableButton, unavailableKey } from '../cards/Unavailable.tsx'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { fullArt } from '../cards/cardArt.ts'
import { duration } from '../animationSpeed.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { boardFlash, installedSelector, midX, midY, visibleBox } from './motionElements.ts'
import { accessRoot } from './accessHistory.ts'
import { beam } from './beam.ts'
import { afterBoardScroll, appendEffect, prepareFlight, clearFlight } from './motionLifecycle.ts'
import { accessSweep, linkHQ, pulseHQ } from './hqPulse.ts'
import { eventRef } from '../../engine/eventWindow.ts'
import { useFaceArt, spec } from './presentation.ts'
import { bridgeArrival } from './runBridge.ts'
import { rigCopies, sourceDetails } from './choiceLabels.ts'
import { copyGroups } from './duplicateGroups.ts'
import './accessCard.css'

function currentAccess(v: View) {
  if (v.phase !== 'access') return
  // A waiting seat has no decision focus. Only follow an access the
  // engine has disclosed to this viewer, never a previous public card.
  const id = v.focus?.id ?? v.accessing?.id
  if (!id) return
  const seen = v.events?.flatMap(e => e.kind === 'run' && e.access
    ? [{ ref: eventRef(v, e) ?? e.at, ...e.access }] : [])
  const card = seen?.at(-1)
  if (card?.id !== id) return
  const before = seen?.at(-2)
  const server = v.servers.find(s => s.id === card.from)
  const root = accessRoot(server, v.focus?.uid)
  return {
    ...card,
    aside: asideAccess(v),
    location: server && (root ? msg('{0} root', serverName(server.label)) : serverName(server.label)),
    server: server && server.label + (root ? ' root' : ''),
    repeat: card.index > 1 && before?.id === card.id && before.from === card.from,
  }
}

type Access = ReturnType<typeof currentAccess>

function scan(card: Element, uid: string | undefined, from: string | undefined, direct: boolean, bridge: boolean, pulse?: ReturnType<typeof pulseHQ>, pace = 1, choice?: DOMRect | false) {
  const table = card.closest('.table')!
  const server = from ? table.querySelector('[data-site="' + CSS.escape(from) + '"]') : undefined
  // Public access notices identify a server, never a particular hidden
  // slot. The Runner can also see the exact card in a server root.
  const source = uid ? server?.querySelector('.roots ' + installedSelector(uid)) ??
    server?.querySelector('.node svg') : undefined
  const origin = choice ?? (server?.contains(card) ? undefined : visibleBox(source) ?? visibleBox(server?.querySelector('.sitename')))
  const target = visibleBox(card) ?? (pulse && card.getBoundingClientRect())
  if (!target) return

  const moves: Animation[] = []
  // A replacement breach waits for the incoming signal before its sweep.
  const delay = (origin || pulse) && bridge ? bridgeArrival : 0
  let route: HTMLElement | undefined
  if (origin) {
    const gutter = Math.max(4, target.left - 24)
    const x = midX(origin), y = midY(origin)
    // Leave the server row before turning toward the panel so the beam
    // doesn't appear to originate from a neighboring central.
    const row = choice || server?.closest('.serverrow')?.getBoundingClientRect() || origin
    const lane = midY(target) < midY(row) ? Math.max(4, row.top - 2) : Math.min(innerHeight - 4, row.bottom + 2)
    route = beam('accessBeam', moves, [[x, y], [x, lane], [gutter, lane],
      [gutter, midY(target)], [target.left, midY(target)]], delay, 218 * pace)
    if (!bridge) {
      const ring = document.createElement('i')
      ring.className = 'accessRing'
      Object.assign(ring.style, { left: x + 'px', top: y + 'px' })
      route.append(ring)
      moves.push(ring.animate([{ scale: 13 / 40, opacity: .82 }, { scale: 1, opacity: 0 }], duration(270 * pace)))
    }
  }
  // On consecutive accesses, carry the printing down the edge of
  // the panel while the new card is scanned. The thumbnail never
  // intercepts a click, and both effects cancel on the same input.
  const thumb = direct && !table.hasAttribute('data-access-fan') && table.querySelector('.task .accessReceipt img')
  const landing = thumb && visibleBox(thumb)
  if (landing) moves.push(thumb.animate([
    { translate: '0 -76%', scale: '1.12', opacity: .75 },
    { translate: '0 0', scale: '1', opacity: 1 },
  ], { duration: duration(208 * pace), easing: 'cubic-bezier(.22,.55,.23,1)' }))
  const image = card.querySelector('.scanImage, .readingArt')
  const light = card.querySelector('.scanLight')
  const hand = pulse && image && light ? pulse : undefined
  const arrival = hand ? delay + hand.timing.arrival * pace : origin ? delay + 98 * pace : 0
  const timing: KeyframeAnimationOptions = {
    duration: duration(accessSweep * pace), delay: duration(arrival),
    fill: 'backwards', easing: 'cubic-bezier(.22,.45,.24,1)',
  }
  let unlink: (() => void) | undefined
  if (hand && image) {
    // The panel comes into view at the wrist turn. The arriving scan
    // brightens the artwork while the choices are already live.
    const lift = image.animate([{ scale: 1.05 }, { scale: 1 }],
      { duration: duration(delay + hand.timing.lift * pace), easing: 'ease-out' })
    lift.onfinish = () => { unlink = linkHQ(hand.face, card, hand.timing.travel * pace) }
    moves.push(lift, image.animate([
      { filter: 'brightness(.65)' }, { filter: 'brightness(1.2)', offset: .55 }, { filter: 'brightness(1)' },
    ], timing))
  } else if (image?.parentElement?.classList.contains('scanWindow')) {
    // Move the crop and its contents in opposite directions. The artwork
    // stays still as the scan opens, without repainting a clip each frame.
    const sweep = { ...timing, delay: duration(origin ? 98 * pace : 0) }
    moves.push(image.parentElement.animate([{ transform: 'translateX(-100%)' }, { transform: 'none' }], sweep),
      image.animate([{ transform: 'translateX(100%)' }, { transform: 'none' }], sweep))
  } else if (image) moves.push(image.animate([
    { clipPath: 'inset(0 100% 0 0)' }, { clipPath: 'inset(0)' },
  ], { ...timing, delay: duration(origin ? 98 * pace : 0) }))
  else moves.push(boardFlash(card, { style: 'rim', color: '#9bffdf', ms: 382, delay: origin ? delay + 95 : 0, peak: .14 }))
  if (light) moves.push(light.animate([
    { opacity: 0, translate: '0' }, { opacity: 1, offset: .14 },
    { opacity: .72, offset: .72 }, { opacity: 0, translate: target.width + 'px' },
  ], timing))
  if (route) appendEffect(table, route)
  const clear = clearFlight(route ?? [], moves)
  return () => { clear(); unlink?.() }
}

// Track the actual access independently of panel remounts or selected
// cards. Inspecting, rejoining or rewinding must not replay a scan.
export function useAccessScan(view: View, timeline: string, shown: boolean, motion: Pick<ReturnType<typeof useTableMotion>, 'aside' | 'pull'>) {
  const access = currentAccess(view)
  const notice = !view.focus && !!view.accessing && view.phase === 'access'
  const target = view.run?.replacement?.target
  const previousTarget = useRef(target)
  const last = useRef({ timeline, ref: access?.ref, id: access?.id })
  useLayoutEffect(() => {
    const bridge = !!target && target !== previousTarget.current && access?.from === target
    previousTarget.current = target
    if (last.current.timeline !== timeline) {
      last.current = { timeline, ref: access?.ref, id: access?.id }
      return
    }
    if (!access || !(shown || notice)) {
      last.current.id = undefined
      return
    }
    if (last.current.ref === access.ref) return
    const direct = !!view.priorAccess && last.current.id === view.priorAccess.id
    last.current = { timeline, ref: access.ref, id: access.id }
    // Playback omits the waiting lamp. Echo the public access in place
    // on its server, without changing the size of the replay panel.
    const card = notice ? document.querySelector<HTMLElement>('.task [data-access-notice]') ??
      (access.from && document.querySelector<HTMLElement>('.table[data-playback]:not([data-seek]) [data-site="' + CSS.escape(access.from) + '"] .sitename'))
      : document.querySelector<HTMLElement>('.task .accessCard, .task .lessonReading .readingPreview')
    const uid = view.focus?.uid
    const inHQ = access.from === 'hq' && view.side === 'runner' && uid &&
      view.corp.hand.some(f => f.uid === uid && f.id === access.id)
    const table = document.querySelector<HTMLElement>('.table:not([data-seek])')
    const start = () => {
      const pace = motion.pull.paceFor(view)
      const aside = motion.aside.origin(view)
      const pulse = inHQ && table ? pulseHQ(table, uid, bridge ? bridgeArrival : 0, pace) : undefined
      const sweep = card ? scan(card, uid, pulse ? undefined : access.from, direct, bridge, pulse, pace, aside?.box ?? (aside?.known ? false : undefined)) : undefined
      return () => {
        // The table measures a confirmed departure in its layout effect,
        // after this cleanup. If the card remained in HQ, let it settle.
        if (pulse) queueMicrotask(pulse.finish)
        sweep?.()
      }
    }
    if (card) return prepareFlight(card, start)
    if (inHQ && table) return afterBoardScroll(table, start)
  }, [access?.ref, timeline, shown, notice, target])
  return access
}

export function accessLabel(access: Access) {
  if (!access) return msg('Access')
  if (access.aside && cards[access.aside.id])
    return joinMessages([cardName(cards[access.aside.id]), msg('Access {0}', access.aside.index)])
  const count = access.total === 1 ? msg('Access') : access.total
    ? msg('Access {0} of {1}', access.index, access.total) : msg('Access {0}', access.index)
  return access.location ? joinMessages([access.location, count]) : count
}

export function AccessTicks({ access }: { access: Access }) {
  if (!access?.total || access.total < 2 || access.total > 6) return null
  return <span aria-hidden="true" className="accessTicks">
    {Array.from({ length: access.total }, (_, i) => <i key={i}
      data-state={i + 1 === access.index ? 'current' : i < access.index ? 'done' : undefined} />)}
  </span>
}

export function AccessReceipt({ result }: { result: NonNullable<View['priorAccess']> }) {
  const { translate, card: localize } = useLanguage()
  const cardArt = useCardArt()
  const card = cards[result.id]
  return <div className="accessReceipt" role="status" data-preview={cardArt(card.art)}>
    <img alt="" src={cardArt(card.art)} />
    <div><b>{result.index} · {cardLabel(localize(card).title)}</b><span>{richText(result.summaryMessage ? translate(result.summaryMessage) : result.summary)}</span></div>
  </div>
}

type AccessCaption = { title: DisplayText | LocalizedTitle; detail: string }

export function accessCommand(a: Action, access: Access, label: string, only: boolean, language: import('../i18n/translator.ts').Language): AccessCaption | undefined {
  if (!a.access) return
  const { translate, card } = language
  const after = a.poolAfter === undefined ? undefined : translate(msg('{0}₡ left', a.poolAfter))
  const tool = a.accessSource && cards[a.accessSource]
  if (tool && a.pickVerb)
    return { title: cardLabel(card(tool).title), detail: [label, after].filter(Boolean).join(' · ') }
  if (a.access === 'leave') {
    const next = translate(msg(!access?.total ? 'Continue' : access.index < access.total ? 'Next access' : 'Finish access'))
    const leave = translate(access?.location ? msg('Leave in {0}', access.location) : msg('Leave card'))
    return only ? { title: next, detail: leave } : { title: leave, detail: next }
  }
  const to = a.access === 'steal' ? translate(msg('Score area')) : a.access === 'trash' ? translate(msg('Archives')) : undefined
  return { title: display(label), detail: [to, after].filter(Boolean).join(' · ') }
}

export type AccessCopy = { number: number; detail: string; hint?: string }

// Keep distinct choices and their original board shortcuts. Only group the
// copies when the same ability has the same terms on every displayed copy.
export function AccessCommands({ v, actions, blocked, button }: {
  v: View; actions: Action[]; blocked?: UnavailableAction[]; button: (a: Action, copy?: AccessCopy) => ReactNode
}) {
  const language = useLanguage()
  const { t, translate, title } = language
  const copies = rigCopies(v.rig)
  const groups = copyGroups(actions, a => a.accessUid && copies.has(a.accessUid) && a.accessSource && a.pickVerb
    ? JSON.stringify([a.accessSource, a.access, a.label, a.pickPurpose, a.pickVerb, a.creditCost, a.poolAfter]) : undefined)
  const commands = groups.map(group => {
    const first = group[0]
    if (group.length === 1) return button(first)
    const name = title({ id: first.accessSource! })
    const verb = translate(first.pickVerbMessage ?? msg(catalogKey(first.pickVerb!)))
    // On a hosting choice, emphasize how long that host stays in play.
    // Keep counters and the source names when those distinguish other copies.
    const temporary = first.pickPurpose === 'host' ? v.choices?.filter(c =>
      c.leavesAtRunEnd && group.some(a => a.accessUid === c.card)) ?? [] : []
    return <div key={first.key} className="accessCopies" role="group" aria-label={language.text(name + ' · ' + verb)}>
      <AbilityGrid className="accessOptions">
        {group.map(a => {
          const uid = a.accessUid!
          const linked = temporary.find(c => c.card === uid)
          const detail = sourceDetails(v, rigCard(v, uid)!, language)
          return button(a, {
            number: copies.get(uid)!,
            detail: linked && temporary.length === 1 ? t('This run only') : detail || (temporary.length ? t('Stays installed') : ''),
            hint: linked && detail + ' · ' + translate(linked.effectMessage ?? msg('@legacy', linked.effect)),
          })
        })}
      </AbilityGrid>
    </div>
  })
  // Leave keeps its keyboard shortcut. Show unpayable basic routes
  // beside it, before any alternate tools; these have no move keys.
  blocked?.forEach((action, i) => commands.splice(action.access === 'steal' ? 0 : 1, 0,
    <UnavailableButton key={unavailableKey(v.focus!, action, i)} action={action} className="blockedAccess">
      {({ verb, cost }) => <span className="accessRoute"><b>{richText(verb)}</b>{cost && richText(cost)}</span>}
    </UnavailableButton>))
  return abilityGroups(commands)
}

export function AccessCard({ face, access, inspect }: { face: Face; access: Access; inspect: () => void }) {
  const { title: name, t } = useLanguage()
  const faceArt = useFaceArt()
  const card = cards[face.id!]
  const { text } = spec(face)!
  const title = cardLabel(name(face))
  const art = faceArt(face)!
  const info = card.points != null
    ? card.points + ' ' + t(card.points === 1 ? 'printed point' : 'printed points')
    : card.subtypes.map(value => t(catalogKey(value))).join(' · ')
  const kind = t(catalogKey(card.type)) + (info ? ' · ' + info : '')
  return (
    <div className="accessFace" data-type={card.type}>
      <button className="accessCard" data-uid={face.uid} data-preview={art} aria-haspopup="dialog"
        aria-label={t('View full card') + ' · ' + title} aria-description={kind} onClick={inspect}
        style={{ '--illustration': 'url(' + fullArt(art) + ')' } as CSSProperties}>
        <span className="scanWindow" aria-hidden="true"><span className="scanImage" /></span>
        <span className="scanLight" aria-hidden="true" />
        {access?.repeat && <span className="sameTitle">{t('Same title')}</span>}
        <span className="accessKind">{card.points != null && <><Glyph name="points" /> </>}{kind}</span>
        <span className="accessTitle">{title} <i aria-hidden="true"><Glyph name="launch" /></i></span>
      </button>
      {text && <div className="accessRules printedRules" tabIndex={0} role="region" aria-label={title + ' · ' + t('Card text')}>
        <PrintedRules id={card.id} face={face.face} rules={text} />
      </div>}
    </div>
  )
}
