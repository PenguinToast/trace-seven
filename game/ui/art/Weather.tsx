import { useId } from 'react'
import { CloudBank } from './HarborAir.tsx'
import { patch } from './atmosphere.tsx'
import { Shower } from './Rain.tsx'
import { behind, cityArt } from './sources.ts'
import * as styles from './weather.module.css'

// The sun, lightning, tower cables and skyline stay on the base painting.
// Sample different altitudes so the faster low layer can overtake the high one.
export function Sky({ place }: { place: 'welcome' | 'camp' | 'roof' | 'heist' | 'link' }) {
  const id = useId(), art = '#' + id
  return <svg viewBox="0 0 836 470" preserveAspectRatio="none" className={styles.sky}>
    <defs>
      {place === 'camp' && <image id={id} href={behind.storm} width="300" height="148" />}
      {place === 'link' && <image id={id} href={behind.storm} x="102" y="34" width="204" height="101" />}
      {place === 'roof' && <image id={id} href={behind.sunset} x="172" width="576" height="115" />}
      {place === 'heist' && <image id={id} href={behind.jade} x="243" width="216" height="126" />}
    </defs>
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
      <CloudBank art={art} strip={[85, 214]} span={[96, 304]} wind={-4.2} softness={6}
        shape="M105 -12H291L274 83 191 116 106 84Z">
        <g transform="translate(83 0) skewX(-10)"><Shower seconds={.8} /></g>
      </CloudBank>
      <CloudBank art={art} strip={[0, 125]} span={[0, 115]} wind={-6.7} softness={5}
        shape="M-10 -10H108L76 124H-10Z">
        <g transform="skewX(-10)"><Shower seconds={.63} /></g>
      </CloudBank>
    </>}
    {place === 'roof' && <>
      <CloudBank art={art} strip={[221, 238]} span={[184, 504]} wind={-4.6} softness={5}
        shape="M236 -12H502L437 74 217 81Z">
        <g transform="translate(175 0) skewX(-7)"><Shower seconds={.97} /></g>
      </CloudBank>
      <CloudBank art={art} strip={[480, 224]} span={[431, 734]} wind={-2.7} softness={6}
        shape="M474 -12H714L672 62 454 78Z">
        <g transform="translate(416 0) skewX(-7)"><Shower seconds={.84} /></g>
      </CloudBank>
    </>}
    {place === 'heist' && <CloudBank art={art} strip={[243, 216]} span={[248, 460]} wind={-4} softness={6}
      shape="M267 -12H449L431 53 378 89 273 115Z">
      <g transform="translate(229 0) skewX(-11)"><Shower seconds={.73} weight={1.5} /></g>
    </CloudBank>}
    {place === 'link' && <CloudBank art={art} strip={[128, 168]} span={[167, 299]} wind={-3.5} softness={3}
      shape="M180 76L266 95V104L187 98Z">
      <g transform="translate(94 0) skewX(-6)"><Shower seconds={.75} weight={1.8} /></g>
    </CloudBank>}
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
