import { catalogKey } from './i18n/messages.ts'
import { display } from './i18n/slots.ts'
import { useContext, useId, useLayoutEffect, useRef, useState } from 'react'
import { createPortal, flushSync } from 'react-dom'
import { useLanguage } from './i18n/language.tsx'
import { AccountStorage, local } from './storage.ts'
import { Modal } from './shared.tsx'
import { paneBounds } from './paneBounds.ts'
import { contractSite, contractTask, invitationEffect, invitationHelp, loanHelp, watchText } from './heistContracts.tsx'
import { useHeistText, type HeistText } from './heistCards.tsx'
import { isContact, network } from '../heist/contacts.ts'
import { raidServer } from './table/raidGoals.ts'
import { LessonContent } from './table/LessonText.tsx'
import { Readout } from './table/Readout.tsx'
import './heistTips.css'

// Order breaks ties when several mechanics unlock together. Introduce one
// on arrival. The rest stay available from ? and on subsequent visits.
const lessons = {
  city: ['Contacts'],
  fork: ['Spillways', 'Try {name} to see which two sites stay connected. Neither side gets the offline system.'],
  lift: ['Lifts', 'Via {name}, choose either last site. The local lift fixes your last stop and pays 3₡ at Headquarters.'],
  lead: ['Lead card', 'Start with loot or your original signature. Both stay in the deck. You can choose again before each job.'],
  hand: ['Opening hand', 'Your signature and one support start in hand. You can redraw the other three cards once.'],
  six: ['Edit deck', 'These six cards are part of your deck. Choose one to start in hand. The other five go into the shuffle.'],
  outpost: ['Outpost'],
  invite: ['Invite'],
  watch: ['Corp response', watchText],
  level: ['Security', 'Choose the Corp’s starting ice and credits at Headquarters. The ice in raids stays the same.'],
  contract: ['Contacts', invitationHelp],
} as const
type Lesson = keyof typeof lessons
const ordered = Object.keys(lessons) as Lesson[]
const boundary = 'main, dialog'

function BorrowTip({ card, earned }: { card: ReturnType<HeistText['kitName']>; earned: boolean }) {
  const { t, inline } = useLanguage()
  const label = t('borrow {card}', { card })
  const borrow = <Readout key="borrow" className="lessonTerm" label={label} localizedLabel heading={t('Loan')}
    help={loanHelp}>{label}</Readout>
  return earned ? inline('You can {borrow} without raiding here.', { borrow })
    : inline('Earn the bonus to {borrow} on later invites.', { borrow })
}

function lessonText(lesson: Lesson, target: HTMLElement, { t, kitName, list }: HeistText) {
  const [title, body] = lessons[lesson]
  const { heistValue: value, state, heistMissing } = target.dataset
  if (!body && isContact(value)) {
    const { person: name, stock, card } = network[value]
    const site = t(contractSite(value))
    const loan = kitName(card)
    if (lesson === 'invite') {
      return [
        <>{site} · <Readout className="lessonTerm" label="Optional bonus"
          help={contractTask(value, t)}>{t('Optional bonus')}</Readout></>,
        <><LessonContent>{invitationEffect(value, !!target.dataset.naturalAudit, t)}</LessonContent> <BorrowTip card={loan} earned={state === 'Loan'} /></>,
      ]
    }
    const heading = t(title) + ' · ' + name
    if (lesson === 'outpost')
      return [heading, t('Two Runners earned this bonus. Swap in {card} under Deck, even without inviting {name}.', { card: loan, name })]
    if (state !== 'Unknown' && state !== '1/2')
      return [heading, t('You can add {card} to any heist deck. Invite {name} for an optional bonus at {site}.', { card: kitName(stock), name, site })]
    const missing = heistMissing ? heistMissing.split(' ').map(kitName) : []
    const goal = value === 'journalist' ? t('Publish the stolen agenda on the Audit trail to meet Vera.')
      : t('Keep {kit} at debrief to meet {name}.', { kit: display(list(missing)), name })
    return [heading, [goal, missing.length > 1 && t('Keep one per heist, even after a loss.'),
      t('This unlocks {card} for every heist.', { card: kitName(stock) })].filter(Boolean).join(' ')]
  }
  const name = value ? lesson === 'watch' ? raidServer(value, t) : t(catalogKey(value)) : ''
  return [t(title), typeof body === 'function' ? body(name, t) : t(body ?? invitationHelp, { name: display(name) })]
}

function findTargets(scope: HTMLElement) {
  const targets = new Map<Lesson, HTMLElement>()
  for (const node of scope.querySelectorAll<HTMLElement>('[data-heist-tip]')) {
    if (node.closest(boundary) === scope && !node.closest('[inert]') && node.getClientRects().length)
      targets.set(node.dataset.heistTip as Lesson, node)
  }
  return targets
}

function position(anchor: HTMLElement, ring: HTMLElement, bubble: HTMLElement) {
  const box = anchor.getBoundingClientRect()
  const pane = paneBounds(box)
  const left = Math.max(box.left - 4, pane.left - 5)
  const right = Math.min(box.right + 4, pane.right + 5)
  const top = Math.max(box.top - 4, pane.top - 5)
  const bottom = Math.min(box.bottom + 4, pane.bottom + 5)
  if (right <= left || bottom <= top) return false
  Object.assign(ring.style, { left: left + 'px', top: top + 'px', width: right - left + 'px', height: bottom - top + 'px' })
  const gap = 12
  const space = {
    right: pane.right - right - gap, left: left - pane.left - gap,
    below: pane.bottom - bottom - gap, above: top - pane.top - gap,
  }
  const across = space.right > space.left ? 'right' : 'left'
  const maxWidth = Math.min(300, pane.right - pane.left)
  bubble.style.width = maxWidth + 'px'
  bubble.style.maxHeight = 'none'
  const down = space.below >= bubble.offsetHeight || space.below > space.above ? 'below' : 'above'
  // On a map, leave the rows above and below the pin visible if possible.
  const side = space[across] >= maxWidth || (space[down] < bubble.offsetHeight && space[across] >= 175)
  const direction = side ? across : down
  if (side) bubble.style.width = Math.min(maxWidth, space[across]) + 'px'
  bubble.style.maxHeight = Math.max(50, side ? pane.bottom - pane.top : space[down]) + 'px'
  const w = bubble.offsetWidth, h = bubble.offsetHeight
  const cx = (left + right) / 2, cy = (top + bottom) / 2
  const clamp = (n: number, min: number, max: number) => Math.max(min, Math.min(n, max))
  const x = clamp(side ? (across === 'left' ? left - w - gap : right + gap) : cx - w / 2, pane.left, pane.right - w)
  const y = clamp(side ? cy - 38 : down === 'above' ? top - h - gap : bottom + gap, pane.top, pane.bottom - h)
  bubble.style.left = x + 'px'
  bubble.style.top = y + 'px'
  bubble.dataset.side = direction
  bubble.style.setProperty('--pointer', clamp(side ? cy - y : cx - x, 12, (side ? h : w) - 12) + 'px')
  return true
}

function Spotlight({ target, lesson, close }: {
  target: HTMLElement; lesson: Lesson; close: (action?: 'skip' | 'dismiss') => void
}) {
  const language = useHeistText()
  const { t } = language
  const id = useId()
  const ref = useRef<HTMLDialogElement>(null)
  const [title, body] = lessonText(lesson, target, language)
  useLayoutEffect(() => {
    const d = ref.current!
    const ring = d.querySelector<HTMLElement>('.heistRing')!
    const bubble = d.querySelector<HTMLElement>('.heistCallout')!
    const reveal = () => {
      const r = target.getBoundingClientRect(), pane = paneBounds(r)
      const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)
      if (r.top < pane.top || r.bottom > pane.bottom || (!d.open && !target.contains(hit)))
        target.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' })
    }
    reveal()
    // Keep keyboard focus off the inline definitions until the player asks.
    d.querySelector<HTMLButtonElement>('.primary')!.autofocus = true
    d.showModal()
    const place = () => {
      if (!target.isConnected || !target.getClientRects().length || !position(target, ring, bubble)) close()
    }
    const resize = () => { reveal(); place() }
    place()
    // Placement can resize the callout. Wait for the next frame so it
    // doesn't trigger another resize during this observer's delivery.
    let frame = 0
    const observer = new ResizeObserver(() => {
      frame ||= requestAnimationFrame(() => { frame = 0; place() })
    })
    observer.observe(target)
    observer.observe(bubble.firstElementChild!)
    const events = new AbortController()
    const { signal } = events
    window.addEventListener('resize', resize, { signal })
    window.addEventListener('scroll', place, { signal, capture: true })
    window.visualViewport?.addEventListener('resize', resize, { signal })
    return () => {
      events.abort()
      observer.disconnect()
      cancelAnimationFrame(frame)
      d.close()
    }
  }, [target])
  // Native modal focus and Escape work even over the deck editor. A tap
  // inside the spotlight may operate only a button in the marked control.
  return createPortal(<dialog ref={ref} className="heistSpot" data-lesson={lesson}
    aria-labelledby={id} aria-describedby={id + '-body'}
    onCancel={e => { e.preventDefault(); e.stopPropagation(); close('dismiss') }}
    onClick={e => {
      if (e.target === e.currentTarget) close('dismiss')
    }}>
    <div className="heistRing" aria-hidden="true" onClick={e => {
      flushSync(() => close('dismiss'))
      const button = document.elementFromPoint(e.clientX, e.clientY)?.closest('button')
      if (button && target.contains(button)) button.click()
    }} />
    <section className="heistCallout">
      <div>
        <h2 id={id}>{title}</h2>
        <p id={id + '-body'}>{typeof body === 'string' ? <LessonContent>{body}</LessonContent> : body}</p>
        <div className="heistTipActions">
          <button className="primary" onClick={() => close('dismiss')}>{t('Got it')}</button>
          <button className="bare" onClick={() => close('skip')}>{t('Skip all tips')}</button>
        </div>
      </div>
    </section>
  </dialog>, document.body)
}

// Each screen or native dialog offers only tips for controls actually there.
// Dismissals stay in this browser, separate from saves and game actions.
export function HeistTips() {
  const { t, locale, hasKey, failed } = useLanguage()
  // The navigation strings arrive before the full pack on a cold load.
  const ready = locale === 'en' || hasKey('Heist tips') || failed
  const key = (useContext(AccountStorage) ?? 'guest') + '.heistTip.'
  const off = () => local.get(key + 'off') === '1'
  const button = useRef<HTMLButtonElement>(null)
  const [available, setAvailable] = useState<Lesson[]>([])
  const [active, show] = useState<{ lesson: Lesson; target: HTMLElement }>()
  const [menu, setMenu] = useState(false)
  const scope = () => button.current!.closest<HTMLElement>(boundary)!
  useLayoutEffect(() => {
    if (!ready) return
    const page = scope()
    const encountered = new Set<Lesson>()
    let frame = 0
    const update = () => {
      frame = 0
      const targets = findTargets(page)
      const keys = ordered.filter(k => targets.has(k))
      setAvailable(prev => keys.join() === prev.join() ? prev : keys)
      const modal = document.querySelectorAll('dialog:modal')
      if (modal.length && modal[modal.length - 1] !== page) return
      const next = keys.find(k => !encountered.has(k) && !local.get(key + k))
      keys.forEach(k => encountered.add(k))
      if (next && !off()) show({ lesson: next, target: targets.get(next)! })
    }
    const schedule = () => { frame ||= requestAnimationFrame(update) }
    // A district, loot choice or equipment slot can change inside a child
    // component without rerendering this screen's header.
    const observer = new MutationObserver(schedule)
    observer.observe(page, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-heist-tip', 'open'] })
    window.addEventListener('resize', schedule)
    document.addEventListener('close', schedule, true)
    schedule()
    return () => {
      observer.disconnect()
      cancelAnimationFrame(frame)
      window.removeEventListener('resize', schedule)
      document.removeEventListener('close', schedule, true)
    }
  }, [key, ready])
  function choose(lesson: Lesson) {
    setMenu(false)
    const target = findTargets(scope()).get(lesson)
    if (target) show({ lesson, target })
  }
  return <>
    <button className="heistTips" ref={button} hidden={!available.length} aria-label={t('Heist tips')}
      aria-haspopup="dialog" onClick={() => setMenu(true)}>?</button>
    {menu && createPortal(<Modal close={() => setMenu(false)} label={t('Heist tips')}>
      <h2>{t('Heist tips')}</h2>
      <div className="heistTipMenu">
        {available.map(k => <button key={k} onClick={() => choose(k)}>{t(lessons[k][0])}</button>)}
        <label><input type="checkbox" defaultChecked={!off()} onChange={e => {
          local.set(key + 'off', e.target.checked ? null : '1')
        }} /> {t('Show new tips automatically')}</label>
      </div>
    </Modal>, document.body)}
    {active && <Spotlight {...active} close={action => {
      if (action) local.set(key + active.lesson, '1')
      if (action === 'skip') local.set(key + 'off', '1')
      show(undefined)
    }} />}
  </>
}
