import { useEffect, useRef, useState, type ReactNode } from 'react'
import type { Card } from '../catalog.ts'
import { cardStats } from './cards/cardStats.ts'
import { TokenSummary } from './cards/CardTokens.tsx'
import { fullArt } from './cards/cardArt.ts'
import { supported } from '../registry.ts'
import type { Face } from '../types.ts'
import { playSpeeds } from '../playSpeed.ts'
import { stopBoardAnimations, type useAnimationSpeed } from './animationSpeed.ts'
import { useStored } from './storage.ts'
import { AudioSettings } from './audio/Settings.tsx'
import { CardBackSettings, type BackChoice } from './cards/CardBackSettings.tsx'
import type { useAudioSettings } from './audio.ts'
import { PrintedRules } from './cards/PrintedRules.tsx'
import { richText } from './richText.tsx'
import { keywordText, statText, subtypeText } from './table/keywordText.tsx'
import { Glyph, Icon } from './icons.tsx'
export { Icon, richText }
export { text } from './symbols.ts'

export { title, identityName } from './cards/names.ts'
export const two = (n: number) => String(n).padStart(2, '0')
export { Mark } from './Brand.tsx'
export function Modal({
  close,
  children,
  wide = false,
  label,
}: {
  close: () => void
  children: ReactNode
  wide?: boolean
  label?: string
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const d = ref.current!,
      prev = document.activeElement as HTMLElement
    d.showModal()
    return () => {
      d.close()
      prev?.focus()
    }
  }, [])
  return (
    <dialog
      ref={ref}
      aria-label={label}
      className={wide ? 'wide' : ''}
      onCancel={(e) => {
        e.stopPropagation()
        e.preventDefault()
        close()
      }}
      onClick={(e) => {
        if (e.target === ref.current) close()
      }}
    >
      <div>
        <button className="bare exit" aria-label="Close" onClick={close}>
          <Icon name="close" />
        </button>
        {children}
      </div>
    </dialog>
  )
}
type Rulings = Record<
  string,
  { row: number; verified: boolean; value: string; tests?: string[]; exception?: string }[]
>
let rulingData: Promise<Rulings> | undefined
function RulingList({ id }: { id: string }) {
  const [rows, setRows] = useState<Rulings[string]>([])
  const [open, setOpen] = useState(false)
  useEffect(() => {
    rulingData ??= fetch('/rulings.json').then((r) => r.json())
    void rulingData
      .then((data) => setRows(data[id] || []))
      .catch(() => {
        rulingData = undefined
      })
  }, [id])
  return rows.length ? (
    <details onToggle={e => setOpen(e.currentTarget.open)}>
      <summary>NetrunnerDB rulings ({rows.length})</summary>
      {open && rows.map((r) => (
        <div key={r.row}>
          <small>
            {r.verified ? 'NSG verified' : 'Unverified ruling'} · {r.row}
          </small>
          <p className="rulesText">{keywordText(r.value)}</p>
          {r.tests && (
            <details>
              <summary>
                {r.tests.some((x) => /fixture/i.test(x)) ? 'Tested with a fixture' : 'Engine test passed'}
              </summary>
              {r.tests.map((x) => (
                <p key={x}>{x}</p>
              ))}
            </details>
          )}
          {r.exception && <p>{r.exception}</p>}
        </div>
      ))}
    </details>
  ) : null
}

function PrintedStats({ card, face }: { card: Card; face?: Face }) {
  const costLabel = card.type === 'operation' || card.type === 'event' ? 'Play' : card.side === 'corp' ? 'Rez' : 'Install'
  const requirement = face?.advancement ?? card.advancement
  return (
    <div className="numbers">
      {card.type !== 'identity' && card.type !== 'agenda' &&
        <b>{statText(costLabel + ' ' + (card.cost ?? 'X') + '₡', costLabel === 'Play' ? 'Play cost' : costLabel)}</b>}
      {face?.strength === undefined && card.strength != null && <b>{statText('Strength ' + card.strength, 'Strength')}</b>}
      {card.memory != null && <b>{statText('Uses ' + card.memory + '[mu]', 'Memory unit')}</b>}
      {requirement != null &&
        <b>{statText(requirement + (requirement === 1 ? ' advancement' : ' advancements') + ' to score', 'Advancement requirement')}</b>}
      {card.points != null &&
        <b>{statText(card.points + (card.points === 1 ? ' agenda point' : ' agenda points'), 'Agenda points')}</b>}
      {card.trash != null && <b>{statText('Trash ' + card.trash + '₡', 'Trash cost')}</b>}
    </div>
  )
}

export function Details({ card: c, face, children }: { card?: Card; face?: Face; children?: ReactNode }) {
  const faces = c?.faces.length ? [c, ...c.faces] : []
  const current = face?.face && faces[face.face] ? face.face : 0
  if (c && current) c = { ...c, ...c.faces[current - 1] }
  return (
    <div className="details">
      {c && <img src={fullArt(c.art)} alt={c.title} />}
      <div>
        <small>{c ? <>{keywordText(c.type)}{subtypeText(c.subtypes)}</> : 'Encrypted'}</small>
        <h2>{c?.title || 'Facedown'}</h2>
        {c && <PrintedStats card={c} face={face} />}
        {face && <TokenSummary stats={cardStats(face, { strength: true, hosted: true })} />}
        {c?.text && (
          <div className="rulesText printedRules">
            <PrintedRules id={c.id} rules={c.text} face={current} />
          </div>
        )}
        {faces.map((x, i) => i !== current && (
          <details key={i}>
            <summary data-preview={x.art}>{x.title}</summary>
            <div className="rulesText printedRules">
              <PrintedRules id={c!.id} rules={x.text} face={i} />
            </div>
          </details>
        ))}
        {children}
        {c && <RulingList id={c.id} />}
        {c && (
          <small>
            {supported.has(c.id) ? 'Playable' : 'Catalog only'} · {c.set.replaceAll('_', ' ')} · {c.artist}
          </small>
        )}
      </div>
    </div>
  )
}
export function Settings({ audio, animation, backs, report }: {
  report: ReactNode
  audio: ReturnType<typeof useAudioSettings>
  animation: ReturnType<typeof useAnimationSpeed>
  backs: BackChoice
}) {
  const [reduce, setR] = useStored('reduced', matchMedia('(prefers-reduced-motion: reduce)').matches)
  useEffect(() => {
    document.documentElement.classList.toggle('still', reduce)
    if (reduce) stopBoardAnimations()
  }, [reduce])
  return (
    <>
      <header className="settingsHeading"><h2>Settings</h2>{report}</header>
      <CardBackSettings {...backs} />
      <fieldset className="playSpeed" aria-describedby="speed-note">
        <legend>Animation speed</legend>
        <p id="speed-note">Also sets the pace of your solo opponent.</p>
        <div>
          {playSpeeds.map(speed => (
            <label key={speed}>
              <input type="radio" name="speed" value={speed} checked={animation.speed === speed}
                onChange={() => animation.setSpeed(speed)} />
              {speed[0].toUpperCase() + speed.slice(1)}
            </label>
          ))}
        </div>
      </fieldset>
      <label>
        <input type="checkbox" checked={reduce} onChange={(e) => setR(e.target.checked)} /> Reduce motion
      </label>
      <AudioSettings audio={audio} />
      <p>
        Trace Seven is an unofficial Netrunner game. Card design and illustrations belong to their respective creators. Rules and
        card data from Null Signal Games and NetrunnerDB.
      </p>
      <a href="/rules" target="_blank">
        Comprehensive rules <Glyph name="launch" />
      </a>
    </>
  )
}
