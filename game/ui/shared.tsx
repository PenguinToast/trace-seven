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
import { text } from './symbols.ts'
export { text }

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
export function Icon({ name }: { name: string }) {
  const d: Record<string, string> = {
    camp: 'M3 18V6l6-3 6 3 6-3v15l-6 3-6-3-6 3v-3m6-15v15m6-12v15',
    practice: 'M12 2v5m0 10v5M2 12h5m10 0h5M12 4a8 8 0 1 1-.01 0M12 10l2 2-2 2-2-2z',
    puzzles: 'M3 3h6v2a3 3 0 0 0 6 0V3h6v6h-2a3 3 0 0 0 0 6h2v6h-6v-2a3 3 0 0 0-6 0v2H3v-6h2a3 3 0 0 0 0-6H3z',
    deck: 'M3 7l9-5 9 5-9 5-9-5zm0 5 9 5 9-5M3 17l9 5 9-5',
    lobby: 'M7 7l8 10m2-10L9 17M2 3h5v5H2zM17 3h5v5h-5zM10 16h5v5h-5z',
    archive: 'M3 4v6h6M3 10a9 9 0 1 1 1 7M12 7v6l4 2',
    hq: 'M2 21h20M4 21V10L8 8v13M10 21V5l5-3v19M17 21V10l3 2v9',
    rd: 'M8 3h8m-7 0v6l-6 9q-2 3 2 3h14q4 0 2-3l-6-9V3M6 14h12M8 17h2m2 1h2',
    archives: 'M3 6l3-3h12l3 3v15H3V6zm0 0h18M3 13h18M9 9h6M9 16h6',
    sound: 'M3 10h4l5-5v14l-5-5H3zm13-2q4 4 0 8m3-11q7 7 0 14',
    mute: 'M3 10h4l5-5v14l-5-5H3zm13-1 6 6m0-6-6 6',
    settings: 'M3 6h6m4 0h8M3 12h12m4 0h2M3 18h3m4 0h11M10 3v6m6 0v6m-9 0v6',
    corp: 'M2 21h20M5 18V9l5 3v6m2 0V5l6-3v16',
    runner: 'M13 2 4 14h7l-1 8 10-13h-8z',
    arrow: 'M4 12h16m-6-6 6 6-6 6',
    back: 'M20 12H4m6-6-6 6 6 6',
    close: 'M5 5l14 14M19 5 5 19',
    credits: 'M16 6H9L6 9v6l3 3h7M11 3v18m3-18v18',
    tags: 'M12 2v5m0 10v5M2 12h5m10 0h5M12 4a8 8 0 1 0 .01 0M12 11a1 1 0 1 0 .01 0',
    badPub: 'M12 3 2 20h20ZM12 9v4m0 3v.2',
    memory: 'M5 5h14v14H5zM9 9h6v6H9zM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3',
    hand: 'M9 4h11v16H9zM6 18 2 7l4-1',
    log: 'M4 5h16M4 12h11M4 19h16',
    play: 'M6 4v16l14-8z',
    pause: 'M8 5v14M16 5v14',
    replay: 'M4 4v6h6M4 10a8 8 0 1 1 1 7',
  }
  return (
    <svg
      aria-hidden="true"
      width="22"
      height="22"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinejoin="round"
      strokeLinecap="round"
    >
      <path d={d[name] || d.arrow} />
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
          <p className="rulesText">{text(r.value)}</p>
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
export function Details({ card: c, face, children }: { card?: Card; face?: Face; children?: ReactNode }) {
  if (c && face?.face) c = { ...c, ...c.faces[face.face - 1], faces: [c] }
  return (
    <div className="details">
      {c && <img src={fullArt(c.art)} alt={c.title} />}
      <div>
        <small>{c ? c.type + ' / ' + c.subtypes.join(' • ') : 'Encrypted'}</small>
        <h2>{c?.title || 'Facedown'}</h2>
        <div className="numbers">
          {c &&
            Object.entries({
              cost: c.cost,
              strength: face?.strength === undefined ? c.strength : undefined,
              MU: c.memory,
              'to score': face?.advancement ?? c.advancement,
              points: c.points,
              trash: c.trash,
            })
              .filter(([, n]) => n != null)
              .map(([s, n]) => (
                <b key={s}>
                  {s} {n}
                </b>
              ))}
        </div>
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
        Comprehensive rules ↗
      </a>
    </>
  )
}
