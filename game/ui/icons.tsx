import { memo, type CSSProperties } from 'react'
import creditPath from '../data/creditPath.json' with { type: 'json' }

const clickFace = 'M4.2 19.8a11 8 -45 1 1 15.6-15.6 11 8 -45 1 1-15.6 15.6Z'
const clickHands = 'M14 5l-2 7-5 4'

// Inline glyphs share a 24-unit grid with the larger control icons.
const paths = {
  trophy: 'M6 3h12v6a6 6 0 0 1-12 0zM6 5H2v2q0 5 5 5M18 5h4v2q0 5-5 5m-5 3v5m-5 1h10',
  flag: 'M4 22V4c6-5 10 5 16 0v11c-6 5-10-5-16 0',
  star: 'M12 2.25l3.06 6.2 6.84 1-4.95 4.82 1.17 6.81L12 17.86l-6.12 3.22 1.17-6.81L2.1 9.45l6.84-1z',
  heist: 'M3 3h18v17H3zM6 20v2m12-2v2M6 9v5m7-2.5 4-4m-4 4-4 4m4-4 4 4m-4-4-4-4m4 .5a3.5 3.5 0 1 1-.01 0',
  bug: 'M8 8V7a4 4 0 0 1 8 0v1M6 8h12v7a6 6 0 0 1-12 0zM12 12v8M6 11 3 8m3 6H2m4 3-3 3m15-9 3-3m-3 6h4m-4 3 3 3M9 4 7 2m8 2 2-2',
  search: 'M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0Zm-2 5 6 6',
  grid: 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  edit: 'M3 21l1-5L17 3l4 4L8 20zM14 6l4 4',
  copy: 'M8 8h13v13H8zM16 5V3H3v13h2',
  download: 'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',
  share: 'M8 9H4v12h16V9h-4M12 15V2m-4 4 4-4 4 4',
  folder: 'M3 19V5h7l2 3h8v3M3 19h16l3-8H6z',
  more: 'M4 11a1 1 0 1 0 .01 0M12 11a1 1 0 1 0 .01 0M20 11a1 1 0 1 0 .01 0',
  delete: 'M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7',
  lock: 'M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 4v3',
  camp: 'M3 18V6l6-3 6 3 6-3v15l-6 3-6-3-6 3v-3m6-15v15m6-12v15',
  practice: 'M12 2v5m0 10v5M2 12h5m10 0h5M12 4a8 8 0 1 1-.01 0M12 10l2 2-2 2-2-2z',
  puzzles: 'M3 3h6v2a3 3 0 0 0 6 0V3h6v6h-2a3 3 0 0 0 0 6h2v6h-6v-2a3 3 0 0 0-6 0v2H3v-6h2a3 3 0 0 0 0-6H3z',
  deck: 'M3 7l9-5 9 5-9 5-9-5zm0 5 9 5 9-5M3 17l9 5 9-5',
  lobby: 'M7 7l8 10m2-10L9 17M2 3h5v5H2zM17 3h5v5h-5zM10 16h5v5h-5z',
  archive: 'M3 4v6h6M3 10a9 9 0 1 1 1 7M12 7v6l4 2',
  clock: 'M12 2a10 10 0 1 1-.01 0M12 6v6l4 2',
  removed: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M6 18 18 6',
  resolving: 'M6 3h12M6 21h12M7 3v3c0 3 3 4 5 6s5 3 5 6v3M17 3v3c0 3-3 4-5 6s-5 3-5 6v3',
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
  credits: creditPath,
  points: 'M12 2 17 5V10L22 13V19L17 22 12 19 7 22 2 19V13L7 10V5ZM7 10l5 3 5-3M12 13v6',
  tags: 'M12 2v5m0 10v5M2 12h5m10 0h5M12 4a8 8 0 1 0 .01 0M12 11a1 1 0 1 0 .01 0',
  badPub: 'M12 3 2 20h20ZM12 9v4m0 3v.2',
  // Printed memory chip, with a clipped lower corner and five contacts.
  memory: 'M0 3.5h24v14.6h-4.6l-3.8 2.4H0Z M1.8 5.3v13.4h13.3l3.4-2.1V5.3Z' +
    [5, 7.6, 10.2, 12.8, 15.4].map(y => `M20.2 ${y}h2.2v1.25h-2.2Z`).join(''),
  hand: 'M9 4h11v16H9zM6 18 2 7l4-1',
  click: clickFace + clickHands,
  recurringCredit: 'M22 6a15 15 0 0 0-20 0M3 2 2 6h4',
  link: 'M21 14h1V3H6v11h10M3 10H2v11h16V10H9',
  trash: 'M4 7l16-2v15h-6a5 5 0 0 0-8-4L4 7l3-3 10-2 3 3M2 11h6M9 18a2 2 0 1 1-.01 0',
  interrupt: 'M2 3h20L12 22ZM12 7v5m0 3v.2',
  log: 'M4 5h16M4 12h11M4 19h16',
  chat: 'M3 5h18v13H10l-5 4v-4H3zM7 10h10M7 14h6',
  play: 'M6 4v16l14-8z',
  pause: 'M8 5v14M16 5v14',
  hint: 'M9 17c0-4-4-4-4-9a7 7 0 0 1 14 0c0 5-4 5-4 9Zm0 3h6m-4 3h2',
  fastForward: 'M3 5v14l9-7zM12 5v14l9-7z',
  replay: 'M4 4v6h6M4 10a8 8 0 1 1 1 7',
  account: 'M8 8a4 4 0 1 0 8 0 4 4 0 1 0-8 0M4 21c0-10 16-10 16 0',
  guide: 'M12 6Q8 3 2 4v15q6-1 10 2 4-3 10-2V4q-6-1-10 2v15',
  info: 'M12 2a10 10 0 1 1-.01 0M12 7v.5M11 11h1v6m-1.5 0h3',
  check: 'm4 12 5 5L20 6',
  launch: 'M5 19 19 5M6 5h13v13',
  up: 'M12 20V4m-6 6 6-6 6 6',
  down: 'M12 4v16m-6-6 6 6 6-6',
  undo: 'M9 4 3 10l6 6M4 10h11a6 6 0 0 1 6 6v4',
  retry: 'M3 4v6h6M3 10a9 9 0 1 1 1 7',
  bolt: 'M14 2 5 13h6l-1 9 9-12h-6z',
  target: 'M12 3a9 9 0 1 1-.01 0M12 1v6m0 10v6M1 12h6m10 0h6',
  plus: 'M4 12h16M12 4v16',
  minus: 'M4 12h16',
  diamond: 'M12 3l9 9-9 9-9-9z',
  outlineDiamond: 'M12 3l9 9-9 9-9-9z',
  branch: 'M5 4v11h15m-6-6 6 6-6 6',
  handle: 'M5 9h14M5 15h14',
  chevron: 'M9 5l7 7-7 7',
  chevrons: 'M5 6l6 6-6 6M13 6l6 6-6 6',
  previous: 'M15 5l-7 7 7 7',
  shuffle: 'M3 6h3c5 0 7 12 12 12h3m-3-3 3 3-3 3M3 18h3c2 0 3-2 4-4m4-4c1-2 2-4 4-4h3m-3-3 3 3-3 3',
  swap: 'M3 8h18l-5-5M21 16H3l5 5',
  watch: 'M2 12q10-15 20 0-10 15-20 0Zm13 0a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
}

export type IconName = keyof typeof paths

function Shape({ name }: { name: IconName }) {
  if (name === 'recurringCredit') return <>
    <path d={creditPath} transform="translate(2 4) scale(.83)" fill="currentColor" stroke="none" />
    <path d={paths.recurringCredit} />
  </>
  return name === 'credits' || name === 'memory'
    ? <path d={paths[name]} fill="currentColor" stroke="none" fillRule={name === 'memory' ? 'evenodd' : undefined} />
    : <path d={paths[name]} />
}

export const Icon = memo(function Icon({ name }: { name: IconName }) {
  return (
    <svg data-icon={name} aria-hidden="true" width="22" height="22" viewBox="0 0 24 24"
      fill={name === 'diamond' ? 'currentColor' : 'none'} stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" strokeLinecap="round">
      <Shape name={name} />
    </svg>
  )
})

export const Glyph = memo(function Glyph({ name }: { name: IconName }) {
  const solid = name === 'diamond' || name === 'bolt' || name === 'play'
  return (
    <svg className="glyph" aria-hidden="true" width="1em" height="1em" viewBox="0 0 24 24"
      fill={solid ? 'currentColor' : 'none'} stroke="currentColor"
      strokeWidth="2.2" strokeLinejoin="round" strokeLinecap="round">
      <Shape name={name} />
    </svg>
  )
})

export function ClickPips({ remaining, total }: { remaining: number; total: number }) {
  const slots = Math.max(total, remaining)
  return (
    <span className="clickPips" aria-hidden="true" style={{ '--click-slots': slots } as CSSProperties}>
      <span className="clickUnit">
        {Array.from({ length: slots }, (_, i) =>
          <span className="clickSlot" key={i}>
            <svg viewBox="0 0 24 24" fill={i < remaining ? 'currentColor' : 'none'} stroke="currentColor" strokeWidth="2.2">
              <path d={clickFace} />
              {i < remaining && <path d={clickHands} fill="none" stroke="#081722" strokeWidth="2.9" strokeLinejoin="round" strokeLinecap="round" />}
            </svg>
          </span>
        )}
        <span className="clickNumber">{remaining}<span className="clickIcon"><Glyph name="click" /></span></span>
      </span>
    </span>
  )
}

export function ScorePips({ points, goal }: { points: number; goal: number }) {
  return <>
    <span>
      {Array.from({ length: goal }, (_, i) => <i className={i < points ? 'point' : ''} key={i} />)}
    </span>
    <strong><Glyph name="points" />{points}/{goal}</strong>
  </>
}
