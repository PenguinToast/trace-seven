import { useCallback, useMemo, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import type { Face } from '../../types.ts'
import { rigCopies } from '../../decisionLabels.ts'
import { msg } from '../../engine/messages.ts'
import { cardLabel, titleMessage } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { BoardCard } from './BoardCard.tsx'
import { cardLocations } from './choiceLabels.ts'
import { HostFanContext, hostedStatus } from './HostedCards.tsx'
import { hostedOwner, hostedRows } from './hosted.ts'
import { useHostFanMotion } from './hostFanMotion.tsx'
import { useHostFan, type FanTarget } from './useHostFan.ts'
import type { BoardControls } from './useTableControls.ts'
import './hostFan.css'

// The button can move or disappear (e.g. the last card scores). Keep a
// single fan at table scope and resolve its handle against the current
// seat. Never retain the old face, quoted price or executable action.
export function HostedBoard({ controls, children }: { controls: BoardControls; children: ReactNode }) {
  const [target, setTarget] = useState<FanTarget>()
  const { timeline, v } = controls
  const close = useCallback(() => setTarget(undefined), [])
  const uid = target?.timeline === timeline ? target.uid : undefined
  const fan = useMemo(() => ({
    uid,
    show(uid: string, anchor: HTMLButtonElement, pin: boolean) {
      setTarget(old => {
        if (old?.pin && !pin) return old
        if (old?.anchor === anchor && old.pin && pin) return undefined
        return { uid, timeline, anchor, pin }
      })
    },
  }), [uid, timeline])
  const host = useMemo(() => {
    if (!uid) return
    for (const card of v.rig) if (card.uid === uid) return card
    for (const card of controls.installed) if (card.uid === uid) return card
    // An inspector can also open a nested host or a card in a score area.
    return cardLocations(v).get(uid)?.face
  }, [uid, v, controls.installed])
  if (target && (!host || controls.drag || target.anchor.closest('[data-score-pile]') && !controls.scoreZone)) setTarget(undefined)
  return <HostFanContext.Provider value={fan}>
    {children}
    {target && host && createPortal(
      <HostFan key={host.uid} target={target} host={host} controls={controls} close={close} />,
      target.anchor.closest('dialog[open]') ?? document.body)}
  </HostFanContext.Provider>
}

function HostFan({ target, host, controls, close }: {
  target: FanTarget; host: Face; controls: BoardControls; close(): void
}) {
  const { title, label, t, translate } = useLanguage()
  const ref = useRef<HTMLElement>(null)
  const rows = useMemo(() => hostedRows(host), [host])
  const copies = useMemo(() => rigCopies(rows.map(row => row.face)), [rows])
  const review = controls.chosen ?? controls.reading
  const reviewing = !!review && rows.some(row => row.face.uid === review.uid)
  const dismiss = useHostFan(ref, target, close, reviewing)
  const capture = useHostFanMotion(ref, host, controls, close)
  // Paule's Café installs via the host's ability. Each child's own
  // abilities belong exclusively to its ordinary board-card controls.
  const installs = controls.menu.plays.get(host.uid)?.filter(a => a.kind === 'ability' && a.abilityMode === 'install')
  const install = installs?.length === 1 && installs[0]
  return <aside ref={ref} className="hostFan" data-side={controls.v.side}
    role="dialog" aria-label={translate(msg('Hosted on {0}', titleMessage(host)))}>
    {capture}
    <div className="hostFanPanel" aria-hidden="true" />
    <header className="hostFanHeader">
      <strong>{cardLabel(title(host))}</strong>
      <button className="bare" aria-label={t('Close')} onClick={dismiss}><Glyph name="close" /></button>
    </header>
    <div className="hostFanScroll">
      {rows.map(({ face, parent }) => {
        const on = parent !== host && translate(msg('On {0}', titleMessage(parent)))
        const status = hostedStatus(face, t)
        return <div className="hostFanItem" key={face.uid} data-host-slot={face.uid}>
          <BoardCard face={face} controls={controls} owner={hostedOwner(face, parent)}
            copyNumber={copies.get(face.uid)} attachment={{ description: [on, status].filter(Boolean).join(' · ') }} />
          <span className="hostCardName" aria-hidden="true">{cardLabel(title(face))}</span>
          {face.hostedState === 'held' && <small>{status}</small>}
          {on && <small>{on}</small>}
        </div>
      })}
    </div>
    {install && <button className="primary hostAction" {...controls.control(install)} disabled={controls.disabled}
      onClick={e => { if (e.detail < 2) controls.pressed(install.key) }}>{richText(label(install))}</button>}
  </aside>
}
