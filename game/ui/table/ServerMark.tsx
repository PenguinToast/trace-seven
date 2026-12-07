import { useLanguage } from '../i18n/language.tsx'
import { duration } from '../animationSpeed.ts'
import { Glyph } from '../icons.tsx'
import { followPlay } from './focus.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll, clearFlight } from './motionLifecycle.ts'
import './serverMark.css'

// The pennant shares the title's sticky edge, above even the Archives rim.
// It stays readable while the reticle moves and leaves the Run tab free.
export function ServerMark() {
  const { t, phrase } = useLanguage()
  return <span className="markFlag" aria-hidden="true">
    <span className="markTab" title={t('The Runner’s mark for this turn')}><Glyph name="target" />{phrase('Mark', 'Marked server')}</span>
    <svg className="markReticle">
      <circle r="27" />
      <g>
        {[0, 90, 180, 270].map(angle => (
          <g key={angle} transform={`rotate(${angle})`}>
            <path d="M-15 -23.6 A28 28 0 0 1 15 -23.6" />
            <path d="M0 -31 V-24" stroke="#fff4fa" strokeWidth="1.4" />
          </g>
        ))}
      </g>
    </svg>
  </span>
}

export function showMark(server: string, reframe: boolean) {
  const site = document.querySelector<HTMLElement>('.site[data-site="' + CSS.escape(server) + '"]')
  const flag = site?.querySelector<HTMLElement>('.markFlag')
  if (!site || !flag) return
  // After a mulligan the whole row can be above the hand on a phone.
  // Respect an active choice, guided target or run, even on another server.
  if (reframe && !document.querySelector('dialog[open], .table.guided, .arena [data-hint]')) {
    followPlay(flag)
  }
  return afterBoardScroll(flag, () => {
    const tab = flag.querySelector('.markTab')!
    const end = visibleBox(tab.querySelector('.glyph'))
    if (!end) return
    const start = visibleBox(site.querySelector('.node span') ?? site.querySelector('.roots'))
    const moves: Animation[] = []
    const ms = duration(520)
    if (start) {
      const reticle = flag.querySelector('.markReticle')!
      const origin = reticle.getBoundingClientRect()
      const at = (r: DOMRect) => `translate(${midX(r) - origin.left}px, ${midY(r) - origin.top}px)`
      const lock = at(start)
      const radius = Math.min(42, site.clientWidth * .44)
      moves.push(reticle.querySelector('g')!.animate([
        { transform: lock + ` rotate(32deg) scale(${radius / 28})`, opacity: 0, easing: 'ease-out' },
        { opacity: 1, offset: .09 },
        { transform: lock, offset: .28 },
        { transform: lock, offset: .43, easing: 'ease-in-out' },
        { opacity: 1, offset: .74 },
        { transform: at(end) + ' scale(.21)', opacity: 0, offset: .88 },
      ], ms))
      moves.push(reticle.querySelector('circle')!.animate([
        { transform: lock, opacity: .85 },
        { transform: lock + ' scale(1.45)', opacity: 0 },
      ], { delay: ms * .23, duration: ms * .26, easing: 'ease-out' }))
    }
    // A scrolled-off root can still have a visible sticky title.
    moves.push(tab.animate([
      {}, { backgroundColor: '#fff4fa', offset: start ? .8 : .25 }, {},
    ], ms))
    return clearFlight([], moves, flag)
  })
}
