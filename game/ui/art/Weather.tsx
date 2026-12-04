import { useId, type CSSProperties } from 'react'
import { cloudStrip, type Bank } from './HarborAir.tsx'
import { patch } from './atmosphere.tsx'
import { RainSheets } from './Rain.tsx'
import { behind, cityArt } from './sources.ts'
import * as styles from './weather.module.css'
import * as air from './harborAir.module.css'

// The skyline stays put. Move a single, already painted strip beneath it
// and let the two sheets of rain fall independently in front.
function Storm({ rain: [x, angle, seconds, weight = 1], ...bank }: Bank & { rain: [number, number, number, number?] }) {
  const id = useId()
  const [left, right] = bank.span, width = right - left
  const { pitch, drift, rise, tiles, skyline } = cloudStrip(id, bank)
  const travel = width + pitch
  return <>
    <svg className={styles.definitions}>
      <mask id={id} maskContentUnits="objectBoundingBox">
        <g transform={`scale(${1 / width} ${1 / 151}) translate(${-left} 0)`}>{skyline}</g>
      </mask>
    </svg>
    <div className={styles.bank} style={{ ...patch(left, 0, width, 151), maskImage: 'url(#' + id + ')' }}>
      <div className={air.cloudRise} style={rise}>
        <div className={air.cloudWind} style={{
          ...drift, width: 100 * travel / width + '%', '--pitch': -100 * pitch / travel + '%',
        } as CSSProperties}>
          <svg viewBox={`${left} 0 ${travel} 151`} preserveAspectRatio="none">{tiles}</svg>
        </div>
      </div>
      <div className={styles.shower} style={{
        left: 100 * (x - left) / width + '%', width: 100 * 360 / width + '%', transform: 'skewX(' + angle + 'deg)',
      }}>
        <RainSheets seconds={seconds} weight={weight} />
      </div>
    </div>
  </>
}

function MountainSky() {
  const id = useId()
  return <div className={styles.sky}>
    <svg className={styles.definitions}>
      <clipPath id={id} clipPathUnits="objectBoundingBox">
        <path transform={`scale(${1 / 836} ${1 / 470})`}
          d="M345 0H439V118H296L327 94Z M443 0H824V53L641 64 599 98 443 130Z" />
      </clipPath>
    </svg>
    <div className={styles.upper} style={{ clipPath: 'url(#' + id + ')' }}>
      <div className={styles.cirrus} style={patch(342, -36, 440, 140)}>
        <svg><image href={behind.cirrus} width="100%" height="100%" preserveAspectRatio="none" /></svg>
      </div>
      <div className={styles.wisp} style={patch(313, 47, 244, 63)}>
        <svg><image href={behind.cirrus} width="100%" height="100%" preserveAspectRatio="none" /></svg>
      </div>
    </div>
    <div className={styles.valley}>
      <div className={styles.mist} style={patch(385, 149, 285, 83)}>
        <svg><image href={cityArt.beanstalk.clouds} width="100%" height="100%" preserveAspectRatio="none" /></svg>
      </div>
    </div>
  </div>
}

export function Sky({ place }: { place: 'welcome' | 'camp' | 'roof' | 'heist' | 'link' }) {
  const id = useId(), art = '#' + id
  if (place === 'welcome') return <MountainSky />
  return <div className={styles.sky}>
    <svg className={styles.definitions}><defs>
      {place === 'camp' && <image id={id} href={behind.storm} width="300" height="148" />}
      {place === 'link' && <image id={id} href={behind.storm} x="102" y="34" width="204" height="101" />}
      {place === 'roof' && <image id={id} href={behind.sunset} x="172" width="576" height="115" />}
      {place === 'heist' && <image id={id} href={behind.jade} x="243" width="216" height="126" />}
    </defs></svg>
    {place === 'camp' && <>
      <Storm art={art} strip={[85, 214]} span={[96, 304]} wind={-4.2} softness={6}
        shape="M105 -12H291L274 83 191 116 106 84Z" rain={[83, -10, .8]} />
      <Storm art={art} strip={[0, 125]} span={[0, 115]} wind={-6.7} softness={5}
        shape="M-10 -10H108L76 124H-10Z" rain={[0, -10, .63]} />
    </>}
    {place === 'roof' && <>
      <Storm art={art} strip={[221, 238]} span={[184, 504]} wind={-4.6} softness={5}
        shape="M236 -12H502L437 74 217 81Z" rain={[175, -7, .97]} />
      <Storm art={art} strip={[480, 224]} span={[431, 734]} wind={-2.7} softness={6}
        shape="M474 -12H714L672 62 454 78Z" rain={[416, -7, .84]} />
    </>}
    {place === 'heist' && <Storm art={art} strip={[243, 216]} span={[248, 460]} wind={-4} softness={6}
      shape="M267 -12H449L431 53 378 89 273 115Z" rain={[229, -11, .73, 1.5]} />}
    {place === 'link' && <Storm art={art} strip={[128, 168]} span={[167, 299]} wind={-3.5} softness={3}
      shape="M180 76L266 95V104L187 98Z" rain={[94, -6, .75, 1.8]} />}
  </div>
}

// A few beads catch the light, stall on the glass, then join a trickle.
// The long faint line left on the pane evaporates after the head has passed.
export function glass(x: number, y: number, w: number, h: number) {
  return <div style={patch(x, y, w, h)} className={styles.glass}>
    {[6, 17, 29, 55, 60, 82, 107, 123, 132, 163, 181, 193].map((u, i) =>
      <span key={u} className={styles.bead} style={{
        left: (u - 2) * 100 / 200 + '%', top: (i * 37 % 58 - 23) * 100 / 120 + '%',
        animationDuration: 4.5 + i * 13 % 7 * .63 + 's', animationDelay: -i * .67 + 's',
      }}>
        <svg viewBox="-2 -1 4 20" preserveAspectRatio="none" strokeLinecap="round" fill="none" stroke="#cbf6fc">
          <path d="M0 0l.5 6 -.5 10" strokeWidth=".48" opacity=".5" />
          <path d="M0 16v1.8" strokeWidth="1.2" />
        </svg>
      </span>)}
  </div>
}

// Dust and rain travel through a shaft of light at two different depths.
export function lightShaft(x: number, y: number, w: number, h: number) {
  return <div className={styles.shaft} style={patch(x, y, w, h)}>
    <svg viewBox="0 0 160 160" preserveAspectRatio="none">
      <path className={styles.beam} d="M70 0H92L38 160H0ZM99 0H111L59 160H47ZM129 0H133L94 160H85Z" fill="#ffe9a2" />
      {[0, 1].map(n => <g className={styles.dust} key={n} fill="#fff7c3">
        {Array.from({ length: 22 }, (_, i) => <circle key={i} cx={i * 79 % 150} cy={(i * 61 + n * 97) % 155} r={.36 + i % 3 * .23} />)}
      </g>)}
    </svg>
  </div>
}
