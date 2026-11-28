import { useEffect, useLayoutEffect, useState, type CSSProperties } from 'react'
import { Mark } from '../Brand.tsx'
import { Glyph } from '../icons.tsx'
import { local, stored } from '../storage.ts'
import './cardBackSettings.css'

const backs = [
  { name: 'Trace', art: '' },
  { name: 'Orbit', art: '/back-orbit.webp' },
  { name: 'Koi', art: '/back-koi.webp' },
] as const
type Back = typeof backs[number]
const key = 'cardBack'
const background = (back: Back) => back.art ? `url("${back.art}")` : 'none'

function read() {
  const name = stored<unknown>(key, null)
  return backs.find(back => back.name === name) ?? backs[0]
}

// Animation clones can live outside the table. Give all hidden cards on
// this screen the same art, without attaching anything to a match or card.
export function useCardBack() {
  const [current, set] = useState(read)
  useLayoutEffect(() => {
    document.documentElement.style.setProperty('--sleeve-art', background(current))
  }, [current])
  useEffect(() => {
    function sync(event: StorageEvent) {
      if (!event.key || event.key === key) set(read())
    }
    window.addEventListener('storage', sync)
    return () => window.removeEventListener('storage', sync)
  }, [])
  function select(back: Back) {
    local.set(key, JSON.stringify(back.name))
    set(back)
  }
  return { current, select }
}

function Preview({ back }: { back: Back }) {
  return (
    <span className="cardback" aria-hidden="true"
      style={{ '--sleeve-art': background(back) } as CSSProperties}>
      <Mark />
    </span>
  )
}

export function CardBackSettings({ current, select }: ReturnType<typeof useCardBack>) {
  return (
    <details className="backSettings">
      <summary>
        <Preview back={current} />
        Card back
        <span className="backName">{current.name}</span>
        <Glyph name="chevron" />
      </summary>
      <fieldset aria-label="Card back" aria-describedby="back-scope">
        <p id="back-scope">Changes both sides on your screen only. Saved in this browser.</p>
        <div className="backGallery">
          {backs.map(back => (
            <label key={back.name}>
              <input type="radio" name="cardBack" checked={current === back} onChange={() => select(back)} />
              <Preview back={back} />
              <span>{current === back && <Glyph name="check" />}{back.name}</span>
            </label>
          ))}
        </div>
      </fieldset>
    </details>
  )
}
