import { msg } from '../../engine/messages.ts'
import { display, type LocalizedTitle } from '../i18n/slots.ts'
import { useLayoutEffect, useRef } from 'react'
import { createPortal } from 'react-dom'
import type { Action, Face, View } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { inspectMenu } from '../cards/inspectMenu.ts'
import { UnavailableButton, unavailableKey, useUnavailable } from '../cards/Unavailable.tsx'
import { paneBounds } from '../paneBounds.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { ambushAsset, cardRows } from './board.ts'
import { actionHelp, ActionWithTip } from './ActionReason.tsx'
import { commandLabels, type OptionText } from './commandLabels.ts'
import { InstallReviewButton } from './InstallPick.tsx'
import { CardOption } from './CardOption.tsx'
import { canBuffer, canInspectAfter } from './repeatAction.ts'
import type { BoardControls } from './useTableControls.ts'
import './cardQuickMenu.css'

export type MenuPoint = { anchor: HTMLElement; view: View; face: Face; x: number; y: number }

function moveIcon(option?: OptionText, kind?: string) {
  return option?.icon ?? (kind === 'play' || kind === 'install' ? 'download' : 'arrow')
}

function QuickTerms({ option, warning }: { option: OptionText; warning?: string }) {
  return <span className="quickTerms">
    <span>{richText(option.verb)}{option.gain && <> · {richText(option.gain)}</>}</span>
    {option.cost && <span className="quickCost">{richText(option.cost)}</span>}
    {option.detail && <small>{richText(option.detail)}</small>}
    {warning && <small>{warning}</small>}
  </span>
}

// Keep the pointer outside the actions, even when opening upwards.
// The native backdrop catches the second right-click without a delay
// on the first or a primary click falling through to the board.
function place(menu: HTMLElement, point: MenuPoint) {
  const rect = point.anchor.getBoundingClientRect()
  const { left, right, top, bottom } = paneBounds(rect)
  const x = point.x || rect.right, y = point.y || rect.top
  const gap = 8
  menu.style.maxWidth = right - left + 'px'
  menu.style.maxHeight = bottom - top + 'px'
  const { width, height } = menu.getBoundingClientRect()
  let l = x + gap, t = y - 16
  if (l + width > right) {
    l = x - gap - width
    if (l < left) {
      l = x - width / 2
      t = bottom - y >= y - top ? y + gap : y - gap - height
    }
  }
  menu.style.left = Math.max(left, Math.min(l, right - width)) + 'px'
  menu.style.top = Math.max(top, Math.min(t, bottom - height)) + 'px'
}

export function CardQuickMenu({ controls, point, name: title, copy, inspect, close }: {
  controls: BoardControls; point: MenuPoint; name: LocalizedTitle; copy?: number; inspect(): void; close(): void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const language = useLanguage()
  const { t, text } = language
  const name = copy ? display(title + ' · ' + language.translate(msg('Copy #{0}', copy))) : title
  const { face, view, anchor } = point
  const plays = controls.actions.filter(a => a.card === face.uid)
  const unavailable = useUnavailable(face)
  const label = commandLabels(view, plays, face, controls.editInstall, language, true)
  // The destination still belongs on the board, including its replacement
  // and cost controls. All legal servers share a single entry here.
  const server = (a: Action) => a.kind === 'play' && !!a.server
  const installLabel = t('Install') + '…'
  const install = <><Glyph name="download" />{installLabel}</>
  const rows = cardRows(plays.filter(a => !server(a)), unavailable)
  function choose(action: () => void) {
    close()
    action()
  }
  useLayoutEffect(() => {
    const el = dialog.current!
    el.showModal()
    const events = new AbortController()
    const options = { signal: events.signal }
    window.addEventListener('blur', close, options)
    window.addEventListener('resize', close, options)
    return () => { events.abort(); el.close() }
  }, [anchor])
  useLayoutEffect(() => {
    const el = dialog.current!
    place(el, point)
    // Exhaustion can replace the focused command with an explanation.
    // Keep arrow keys and Escape in the dialog without arming a new move.
    if (!el.contains(document.activeElement)) el.focus()
  }, [point])

  return createPortal(<dialog className="cardQuickMenu" data-side={view.side} ref={dialog} aria-label={name}
    onCancel={e => { e.preventDefault(); e.stopPropagation(); close() }}
    onClick={e => {
      e.stopPropagation()
      if (e.target === e.currentTarget) close()
    }}
    onContextMenu={e => {
      e.stopPropagation()
      const { clientX: x, clientY: y } = e
      const r = anchor.getBoundingClientRect()
      const same = Math.hypot(x - point.x, y - point.y) < 14 || (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)
      inspectMenu(e, () => { if (dialog.current?.open) same ? choose(inspect) : close() })
    }}
    onKeyDown={e => {
      if (e.repeat && e.key === 'Enter') return e.preventDefault()
      if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return
      e.preventDefault()
      const buttons = Array.from(e.currentTarget.querySelectorAll<HTMLButtonElement>(':is(.quickInspect, .quickMove, .actionWithTip > button):enabled'))
      const index = buttons.indexOf(document.activeElement as HTMLButtonElement)
      buttons[e.key === 'Home' ? 0 : e.key === 'End' ? buttons.length - 1
        : (index + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length].focus()
    }}>
    <button className="quickInspect" aria-label={t('Inspect {0}', { 0: name })} title={t('Double right-click to inspect')}
      onClick={() => choose(inspect)}>
      <strong>{title}</strong><span><Glyph name="info" /> {t('Inspect')}</span>
    </button>
    {plays.some(server) && <button className="quickMove" disabled={controls.disabled} onClick={() => choose(() => controls.select(face))}>
      {install}</button>}
    {rows.map((a, i) => {
      if ('reason' in a) {
        const chooseSite = view.side === 'corp' && a.kind === 'install'
        return <UnavailableButton key={unavailableKey(face, a, i)} action={a} className="quickMove"
          label={chooseSite ? installLabel : undefined}>
          {option => chooseSite ? install : <><Glyph name={moveIcon(option, a.kind)} /><QuickTerms option={option} /></>}
        </UnavailableButton>
      }
      const { spoken, option, label: caption } = label(a)
      const reveals = a.kind === 'rez' && ambushAsset(face.id)
      const help = actionHelp(language, a)
      const follow = !controls.planning && canInspectAfter(view, a)
      const button = (
        <button className="quickMove" data-action={a.key} data-kind={a.kind} data-caution={!!option?.warning || reveals || undefined}
          disabled={controls.repeatOffer !== a && controls.disabled}
          aria-description={help?.description}
          aria-haspopup={help?.warning ? 'dialog' : undefined}
          aria-label={reveals ? undefined : text(spoken)} onClick={() => {
            if (!follow) close()
            controls.pressed(a.key)
          }}>
          <Glyph name={moveIcon(option, a.kind)} />
          {option?.warning ? <CardOption option={option} /> :
            <QuickTerms option={option ?? { verb: caption }}
              warning={reveals ? t('This ambush works while facedown. Rezzing reveals it to the Runner.') : undefined} />}
        </button>
      )
      return <div key={follow && canBuffer(view, a) ? 'ability:' + face.uid : a.key}>
        {help ? <ActionWithTip help={help}>{button}</ActionWithTip> : button}
        <InstallReviewButton board={controls} action={a} choose={choose} quick />
      </div>
    })}
  </dialog>, document.body)
}
