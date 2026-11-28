import { useEffect, useRef, useState, type ReactNode } from 'react'
import { cards, type Card } from '../catalog.ts'
import { cardStats } from './cards/cardStats.ts'
import { TokenSummary } from './cards/CardTokens.tsx'
import { fullArt } from './cards/cardArt.ts'
import { supported } from '../registry.ts'
import type { Face } from '../types.ts'
import { playSpeeds } from '../playSpeed.ts'
import type { useAnimationSpeed } from './animationSpeed.ts'
import { useStored } from './storage.ts'
import { volume } from './audio.ts'
import { PrintedRules } from './cards/PrintedRules.tsx'
import { richText } from './richText.tsx'
import { Glyph, Icon } from './icons.tsx'
export { Icon, richText }
export { text } from './symbols.ts'

export const title = (f: Face) => f.title || cards[f.id || '']?.title || 'Facedown'
// A parent corporation's name identifies the faction. Its subtitle
// distinguishes the identity. Divisions and Runners go by name.
const parentCorporations = new Set(['Haas-Bioroid', 'Jinteki', 'NBN', 'Weyland Consortium'])
export function identityName(printed: string) {
  const [name, subtitle] = printed.split(': ')
  return subtitle && parentCorporations.has(name) ? subtitle : name
}
export const two = (n: number) => String(n).padStart(2, '0')
export function Mark() {
  return (
    <svg viewBox="0 0 48 44" width="43" aria-hidden="true">
      <path fill="currentColor" d="M2 39 13 5h7l12 21 6-21h8L35 39h-7L16 18l-6 21z" />
      <path fill="#ff9d66" d="M23 5h10l-3 11z" />
    </svg>
  )
}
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
  useEffect(() => {
    rulingData ??= fetch('/rulings.json').then((r) => r.json())
    void rulingData
      .then((data) => setRows(data[id] || []))
      .catch(() => {
        rulingData = undefined
      })
  }, [id])
  return rows.length ? (
    <details>
      <summary>NetrunnerDB rulings ({rows.length})</summary>
      {rows.map((r) => (
        <div key={r.row}>
          <small>
            {r.verified ? 'NSG verified' : 'Unverified ruling'} · {r.row}
          </small>
          <p className="rulesText">{richText(r.value)}</p>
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
      {card.type !== 'identity' && card.type !== 'agenda' && <b>{costLabel} {richText((card.cost ?? 'X') + '₡')}</b>}
      {face?.strength === undefined && card.strength != null && <b>Strength {card.strength}</b>}
      {card.memory != null && <b>Memory {richText(card.memory + '[mu]')}</b>}
      {requirement != null && <b>{requirement} {requirement === 1 ? 'advancement' : 'advancements'} to score</b>}
      {card.points != null && <b>{card.points} agenda {card.points === 1 ? 'point' : 'points'}</b>}
      {card.trash != null && <b>Trash {richText(card.trash + '₡')}</b>}
    </div>
  )
}

export function Details({ card: c, face, children }: { card?: Card; face?: Face; children?: ReactNode }) {
  if (c && face?.face) c = { ...c, ...c.faces[face.face - 1], faces: [c] }
  return (
    <div className="details">
      {c && <img src={fullArt(c.art)} alt={c.title} />}
      <div>
        <small>{c ? c.type + (c.subtypes.length ? ' / ' + c.subtypes.join(' • ') : '') : 'Encrypted'}</small>
        <h2>{c?.title || 'Facedown'}</h2>
        {c && <PrintedStats card={c} face={face} />}
        {face && <TokenSummary stats={cardStats(face, { strength: true, hosted: true })} />}
        {c?.text && (
          <div className="rulesText printedRules">
            <PrintedRules id={c.id} rules={c.text} face={face?.face} />
          </div>
        )}
        {c?.faces.map((x, i) => (
          <details key={i}>
            <summary>{x.title}</summary>
            <div className="rulesText printedRules">
              <PrintedRules id={c!.id} rules={x.text} face={face?.face ? 0 : i + 1} />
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
export function Settings({ voices, setVoices, animation }: {
  voices: number
  setVoices: (value: number) => void
  animation: ReturnType<typeof useAnimationSpeed>
}) {
  const [music, setM] = useStored('music', 0.27),
    [fx, setF] = useStored('effects', 0.55)
  const [reduce, setR] = useStored('reduced', matchMedia('(prefers-reduced-motion: reduce)').matches)
  useEffect(() => {
    volume()
    document.documentElement.classList.toggle('still', reduce)
    if (reduce) for (const a of document.getAnimations()) if (a.id === 'boardMotion') a.cancel()
  }, [music, fx, reduce])
  return (
    <>
      <h2>Settings</h2>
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
        Music
        <input
          type="range"
          min="0"
          max="1"
          step=".01"
          value={music}
          onChange={(e) => setM(+e.target.value)}
        />
      </label>
      <label>
        Effects
        <input type="range" min="0" max="1" step=".01" value={fx} onChange={(e) => setF(+e.target.value)} />
      </label>
      <label>
        Campaign voices · {voices === 0 ? 'Off' : 'AI-generated'}
        <input type="range" min="0" max="1" step=".01" value={voices} onChange={(e) => setVoices(+e.target.value)} />
      </label>
      <label>
        <input type="checkbox" checked={reduce} onChange={(e) => setR(e.target.checked)} /> Reduce motion
      </label>
      <p>
        Unofficial local game. Card design and illustrations belong to their respective creators. Rules and
        card data from Null Signal Games and NetrunnerDB.
      </p>
      <a href="/rules" target="_blank">
        Comprehensive rules <Glyph name="launch" />
      </a>
    </>
  )
}
