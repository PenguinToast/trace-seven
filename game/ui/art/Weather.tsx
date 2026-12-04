import { useId } from 'react'
import { CloudBank } from './HarborAir.tsx'
import { patch } from './atmosphere.tsx'
import { behind, cityArt, homeArt, sceneArt } from './sources.ts'
import * as styles from './weather.module.css'

// The sun, lightning, tower cables and skyline stay on the base painting.
// Sample different altitudes so the faster low layer can overtake the high one.
export function Sky({ place }: { place: 'welcome' | 'camp' | 'roof' | 'heist' | 'link' }) {
  const id = useId(), art = '#' + id
  const src = place === 'roof' || place === 'link' ? sceneArt(place) : homeArt[place].painting
  return <svg viewBox="0 0 836 470" preserveAspectRatio="none" className={styles.sky}>
    <defs><image id={id} href={src} width="836" height="470" preserveAspectRatio="xMinYMin slice" /></defs>
    {place === 'welcome' && <>
      <clipPath id={id + 'upper'}>
        <path d="M345 0H439V118H296L327 94Z M443 0H824V53L641 64 599 98 443 130Z" />
      </clipPath>
      <g clipPath={'url(#' + id + 'upper)'}>
        <image className={styles.cirrus} href={behind.cirrus} x="342" y="-36" width="440" height="140" preserveAspectRatio="none" />
        <image className={styles.wisp} href={behind.cirrus} x="313" y="47" width="244" height="63" preserveAspectRatio="none" />
      </g>
      {/* A separate transparent crest curls through the valley, below the snowline. */}
      <mask id={id + 'valley'}>
        <ellipse cx="528" cy="193" rx="71" ry="25" fill={'url(#' + id + 'edge)'} />
      </mask>
      <radialGradient id={id + 'edge'}><stop offset=".55" stopColor="white" /><stop offset="1" stopColor="white" stopOpacity="0" /></radialGradient>
      <g mask={'url(#' + id + 'valley)'}>
        <g className={styles.mist}>
          <image href={cityArt.beanstalk.clouds} x="385" y="149" width="285" height="83" preserveAspectRatio="none" />
        </g>
      </g>
    </>}
    {place === 'camp' && <>
      <CloudBank art={art} strip={[124, 163]} span={[116, 293]} wind={-4.2} softness={6}
        shape="M119 0H290L260 86 191 116 122 84Z" />
      <CloudBank art={art} strip={[0, 87]} span={[0, 84]} wind={-6.7} softness={5}
        shape="M0 0H79L63 131H0Z" />
    </>}
    {place === 'roof' && <>
      <CloudBank art={art} strip={[221, 238]} span={[184, 504]} wind={-4.6} softness={5}
        shape="M236 0H502L437 74 217 81Z" />
      <CloudBank art={art} strip={[480, 224]} span={[431, 734]} wind={-2.7} softness={6}
        shape="M474 0H714L672 62 454 78Z" />
    </>}
    {place === 'heist' && <CloudBank art={art} strip={[274, 159]} span={[248, 442]} wind={-4} softness={6}
      shape="M268 0H414L383 68 272 87Z" />}
    {place === 'link' && <CloudBank art={art} strip={[175, 72]} span={[167, 299]} wind={-3.5} softness={3}
      shape="M180 76L266 95V104L187 98Z" />}
  </svg>
}

// A few beads catch the light, stall on the glass, then join a trickle.
// The long faint line left on the pane evaporates after the head has passed.
export function glass(x: number, y: number, w: number, h: number) {
  return <div style={patch(x, y, w, h)} className={styles.glass}>
    <svg viewBox="0 0 200 120" preserveAspectRatio="none" strokeLinecap="round" fill="none" stroke="#cbf6fc">
      {[6, 17, 29, 55, 60, 82, 107, 123, 132, 163, 181, 193].map((u, i) =>
        <g key={u} transform={'translate(' + u + ' ' + (i * 37 % 58 - 22) + ')'}>
          <g className={styles.bead} style={{ animationDuration: 4.5 + i * 13 % 7 * .63 + 's', animationDelay: -i * .67 + 's' }}>
            <path d="M0 0l.5 6 -.5 10" strokeWidth=".48" opacity=".5" />
            <path d="M0 16v1.8" strokeWidth="1.2" />
          </g>
        </g>)}
    </svg>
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
