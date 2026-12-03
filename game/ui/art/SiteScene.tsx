import { useId, type CSSProperties, type ReactNode } from 'react'
import { sitePainting, type SiteJob } from './sources.ts'
import { Character } from './CharacterLayers.tsx'
import { siteFigures } from './siteFigures.ts'
import { SceneFrame } from './SceneFrame.tsx'
import { tallSiteArt, siteArt } from './painting.ts'
import * as styles from './siteScene.module.css'

const colors = { white: '#fff', amber: '#ffaf3c', blue: '#61daff', jade: '#acffac', rose: '#ffa2de' }

// Trace the paintings in a 360-unit wide frame. Every cutout, light and piece
// of scenery shares the same cover crop, even when the caption wraps.
export function SiteScene({ job }: { job: SiteJob }) {
  const id = useId()
  const tall = job === 'switchyard' || job === 'sluice' || job === 'skyhook'
  const size = tall ? tallSiteArt : siteArt
  const height = size.height
  const src = sitePainting(job)
  return <div aria-hidden="true" className={styles.siteScene} data-site-art={job}>
    <SceneFrame src={src} size={size}>
      <svg className={styles.sitePainting} viewBox={size.viewBox} preserveAspectRatio="none">
        <defs>
          <image id={id} href={src} width="360" height={height} />
          {/* The original luminance preserves ink, silhouettes and surface texture under moving light. */}
          <mask id={id + 'ink'} maskUnits="userSpaceOnUse" x="0" y="0" width="360" height={height}>
            <use href={'#' + id} />
          </mask>
          {Object.entries(colors).map(([name, color]) => <radialGradient key={name} id={id + name}>
            <stop stopColor={color} />
            <stop offset=".35" stopColor={color} stopOpacity=".54" />
            <stop offset="1" stopColor={color} stopOpacity="0" />
          </radialGradient>)}
        </defs>
        {layers(job, id)}
        {(job === 'warehouse' || job === 'headquarters') && <g transform="skewX(-14)">
          <path className={styles.siteRain} d={rain} stroke="#d5edff" strokeWidth=".3" opacity=".27" />
        </g>}
      </svg>
    </SceneFrame>
  </div>
}

// Two bands repeat on the same diagonal as the painted rain.
const drops = Array.from({ length: 135 }, (_, i) => [i * 193 % 397, i * i * 67 % 139, 4 + i % 9])
const rain = [-139, 0].map(top => drops.map(([x, y, length]) => 'M' + x + ' ' + (top + y) + 'v' + length).join('')).join('')

function layers(job: SiteJob, id: string) {
  const art = <use href={'#' + id} />
  const glow = (x: number, y: number, rx: number, ry = rx, color: keyof typeof colors = 'white') =>
    <ellipse cx={x} cy={y} rx={rx} ry={ry} fill={'url(#' + id + color + ')'} />
  const crop = (name: string, d: string, child: ReactNode) => <>
    <clipPath id={id + name}><path d={d} /></clipPath>
    <g clipPath={'url(#' + id + name + ')'}>{child}</g>
  </>
  const light = (child: ReactNode) => <g className={styles.siteLight} mask={'url(#' + id + 'ink)'}>{child}</g>
  const drift = (name: string, mask: ReactNode, motion: string) => <>
    <mask id={id + name}>{mask}</mask>
    <g mask={'url(#' + id + name + ')'}><g className={motion}>{art}</g></g>
  </>
  switch (job) {
    case 'vault':
      return <>
        {drift('mist', <>{glow(118, 55, 22, 18)}{glow(154, 120, 36, 14)}{glow(320, 85, 19, 8)}</>, styles.siteSteam)}
        {light(<>
          {/* Follow the painted metal strips. The buttress hides the back door's right edge.
              Steel dogs interrupt the nearer ring on both sides of the spindle. */}
          <g transform="translate(129 21) rotate(20)">
            <g className={styles.siteProbe}>{glow(0, 0, 42, 5, 'blue')}{glow(0, 0, 22, 2.3)}</g>
          </g>
          <g className={styles.siteEmitter}>{glow(129, 21, 17, 8, 'blue')}{glow(131, 21, 6, 3)}</g>
          {latch('M166.7 54.6C172 32 187 21 204 23.8Q218 25.6 225.3 40.5', 0)}
          {latch('M166.4 74.5Q168 84 176 90.7', .6)}
          {latch('M258.7 43.3C264.3 21 281.5 5.8 300.3 5.6', 1.15)}
          {latch('M300.3 5.6C325.1 3.5 344.4 17.9 348.9 37.8', 1.92)}
          {latch('M349.5 63Q347.4 73.1 342 80 M258.6 68Q260.9 78.8 270 88.1', 2.72)}
          <g className={styles.siteCatch}>
            {glow(297, 52, 22, 24, 'blue')}{glow(298.3, 50.5, 6, 8)}
            {glow(282, 79, 21, 22, 'blue')}{glow(285, 99, 25, 2.6, 'blue')}
          </g>
        </>)}
      </>
    case 'warehouse':
      return <>
        {/* The fixed overhead wires already run to the hook. Only the spreader
            and load travel. Extend the corrugated wall just below the load. */}
        {crop('wall', 'M204.4 65H248.2V96H204.4Z',
          <use href={'#' + id} transform="translate(0 -105.6) scale(1 2.1)" />)}
        <g className={styles.siteHoist}>
          {crop('load', 'M204.7 54.8L215.5 52.4V49.4H217.2V50.5L221.1 48.4L220.5 41.7L226.8 41.3L227.1 45.8L229.8 46.8V45.2L234.8 45.7L235.4 52.3L243 55.5L243.6 54.2H245.6L245.7 61.5L248 61.8V78.8L235.5 80L204.5 74.6Z', art)}
        </g>
        {drift('exhaust', glow(316, 52, 7, 8), styles.siteSteam)}
        {drift('waves', <>{glow(39, 116, 42, 16)}{glow(188, 106, 33, 4)}</>, styles.siteLapping)}
        {light(<g className={styles.siteDockLamp}>
          {glow(332, 33, 14, 17, 'amber')}{glow(333, 120, 9, 15, 'amber')}{glow(332, 33, 5, 2)}
        </g>)}
      </>
    case 'switchyard':
      return <>
        {drift('vapor', <>{glow(107, 126, 8, 9)}{glow(175, 135, 20, 3.2)}</>, styles.siteSteam)}
        {drift('falls', <>{glow(211, 96, 5, 8)}{glow(285, 50, 5, 6)}</>, styles.siteFalls)}
        {light(<>
          {crop('cars', 'M155 110Q183 116 228 122V128L155 121Z',
            <g className={styles.siteCabins}>{glow(231, 121, 21, 14, 'jade')}</g>)}
          <g className={styles.siteHeadlamps}>
            {glow(137, 123, 21, 11, 'amber')}{glow(117, 123, 14, 9, 'amber')}
            {glow(135, 148, 10, 22, 'amber')}{glow(116, 152, 7, 20, 'amber')}
          </g>
        </>)}
        <Character art={'#' + id} figure={siteFigures.switchyard}>
          {light(<g className={styles.siteOptic}>{glow(268.5, 108, 21, 2.2, 'blue')}{glow(269, 108, 6, 5, 'blue')}</g>)}
          <filter id={id + 'lash'}><feGaussianBlur stdDeviation=".35" /></filter>
          <g filter={'url(#' + id + 'lash)'}>
            <path className={styles.siteGlintOff} fill="#090e10" d="M256.2 110.25L266 107.15L266 109.4Z" />
            {blink(id + 'optic', 'translate(265.2 108.8) rotate(-10) scale(1 1.18)', '#2b211e', '#604832')}
            {blink(id + 'human', 'translate(280.9 105.3) rotate(-12) scale(1.05 1.05)', '#351d14', '#793f25')}
          </g>
        </Character>
      </>
    case 'skyhook':
      return <>
        {/* A single drift across both openings behind the grip and tether. */}
        {drift('clouds', <>{glow(311, 19, 43, 23)}{glow(266, 57, 9, 13)}{glow(173, 165, 22, 22)}</>, styles.siteOrbit)}
        <Character art={'#' + id} figure={siteFigures.skyhook}>
          {light(crop('glass', 'M278 95Q277 77 293 60Q312 44 333 61Q357 80 341 109Q331 125 295 116Q281 113 278 95Z',
            <g className={styles.siteVisor}>
              <g transform="rotate(34 286 76)">{glow(286, 76, 10, 44, 'blue')}{glow(285, 80, 2, 38)}</g>
            </g>))}
        </Character>
        {light(<g className={styles.siteClasp}>{glow(151, 46, 9, 21, 'amber')}{glow(179, 31, 14, 4)}{glow(202, 49, 6, 3)}</g>)}
      </>
    case 'sluice':
      return <>
        <Character art={'#' + id} figure={siteFigures.sluice} />
        <filter id={id + 'lash'}><feGaussianBlur stdDeviation=".33" /></filter>
        <g filter={'url(#' + id + 'lash)'}>
          {blink(id + 'far', 'translate(252.6 12.3) rotate(-36) scale(.56 .75)', '#36535e', '#40707a')}
          {blink(id + 'near', 'translate(260.3 10.65) rotate(-22) scale(.98 .76)', '#38525c', '#46616a')}
        </g>
        {drift('falls', <>{glow(105, 102, 22, 13)}{glow(141, 106, 30, 20)}{glow(170, 96, 18, 13)}</>, styles.siteFalls)}
        {drift('surf', <>{glow(136, 173, 22, 28)}{glow(187, 211, 57, 16)}{glow(283, 219, 50, 13)}</>, styles.siteSurge)}
        {light(<>
          <g className={styles.sluiceGlint}>{glow(199, 83, 18, 8, 'amber')}{glow(194, 85, 3, 8)}</g>
          {/* The projected image refreshes in bands. Keep the cloud bank, ridge and face stationary. */}
          {crop('feed', 'M269 8L284 2.5V7L269 12Z M279.6 17.6L294.6 10.7V14L289.1 16.4V20.8L279.6 23.7Z M239 31L253 27V32L239 37Z',
            <g transform="rotate(-20 260 16)">
              <g className={styles.siteFeed}>
                {glow(302, 18, 15, 30, 'blue')}{glow(297, 16, 2.8, 24)}
              </g>
            </g>)}
          <g className={styles.siteRefresh}>{glow(259, 0, 15, 5, 'blue')}</g>
        </>)}
      </>
    case 'lab':
      return <>
        {crop('tank', 'M255 20Q292 -3 345 6L346 92H256Z', <>
          <g transform="translate(261 63)">{motes(76, 31, -58, 5.8)}</g>
          <g transform="translate(268 46)">{motes(69, 44, -45, 4.3)}</g>
          {light(<g className={styles.siteCulture}>{glow(302, 91, 55, 17, 'jade')}{glow(302, 91, 49, 2.7)}</g>)}
        </>)}
        {light(<g className={styles.siteLabFloor}>{glow(301, 116, 51, 15, 'jade')}{glow(289, 104, 30, 5)}</g>)}
      </>
    case 'evidence':
      return <>
        <Character art={'#' + id} figure={siteFigures.evidence} />
        <g transform="translate(145 29) rotate(26)">{motes(125, 17, -12, 8.6)}</g>
        {light(<>
          {crop('cases', 'M192 32L204 28V51L191 53Z M207 25L219 22V43L207 47Z M224 20L240 16V43L224 47Z M259 11L279 4L280 36L259 41Z M285 18L305 11L306 41L285 45Z M295 0H328L330 25L298 32Z M333 0H359V24L335 32Z',
            <g className={styles.siteFiles}>{glow(177, 29, 29, 63, 'rose')}{glow(178, 34, 8, 42)}</g>)}
          <g className={styles.siteCase}>
            {glow(303, 83, 23, 9, 'amber')}{glow(288, 63, 10, 13, 'amber')}{glow(306, 81, 13, 4)}
          </g>
        </>)}
      </>
    case 'exchange':
      return <>
        {/* Repeat the painted price bars inside the curved glass, leaving both
            gold rails, the display underneath, and their reflections fixed. */}
        <defs>
          <linearGradient id={id + 'glass'}>
            <stop stopColor="#0a1230" stopOpacity=".42" />
            <stop offset=".41" stopColor="#164572" stopOpacity=".03" />
            <stop offset="1" stopColor="#09092b" stopOpacity=".38" />
          </linearGradient>
          <symbol id={id + 'prices'} viewBox="252 41.8 63 11.2" preserveAspectRatio="none" overflow="hidden">{art}</symbol>
        </defs>
        {crop('tape', 'M249.6 41.6Q280 33.3 316.5 39.1V54.6Q282 51.5 249.6 56.2Z',
          <>
            <g className={styles.siteTape}>
              {[249, 312, 375].map(x => <use key={x} href={'#' + id + 'prices'} x={x} y="36" width="63" height="21" />)}
            </g>
            <rect x="249" y="36" width="68" height="21" fill={'url(#' + id + 'glass)'} />
          </>)}
        {light(<>
          {crop('display', 'M249.5 40.6Q278 34 316.9 38V55Q282 52 249.5 56Z M259 62Q281 58 306 61V70H259Z',
            <g className={styles.siteTicker}>{glow(322, 46, 16, 20, 'blue')}{glow(344, 52, 23, 18, 'rose')}</g>)}
          {trail('M191 90C212 89 219 54 249 47', 3.2)}
          {trail('M251 84C290 73 310 45 342 64L360 74', 4.6)}
          {trail('M136 74Q143 59 174 61', 3.7)}
        </>)}
      </>
    case 'relay':
      return <>
        {drift('sky', <>{glow(121, 52, 62, 22)}{glow(172, 35, 17, 23)}</>, styles.siteClouds)}
        {light(<>
          {crop('dish', 'M204.8 80Q204 60 276 20L313 0H351Q345 26 269 62Q222 87 209 83Z',
            <g transform="rotate(-29 274 44)"><g className={styles.siteDish}>{glow(275, 67, 96, 9, 'rose')}{glow(275, 67, 73, 3)}</g></g>)}
          <g className={styles.siteReceiver}>{glow(240, 16, 16, 14, 'amber')}{glow(240, 16, 7, 5)}</g>
          {trail('M190.3 87L190.6 0', 5.8)}
          {trail('M102 123C129 123 165 116 144 112Q171 106 144 103', 6.4)}
        </>)}
      </>
    case 'headquarters':
      return <>
        {drift('storm', <>{glow(181, 29, 39, 15)}{glow(303, 13, 27, 11)}</>, styles.siteClouds)}
        {drift('river', glow(248, 123, 98, 9), styles.siteLapping)}
        {light(<>
          <g className={styles.siteSweep}>{glow(189, 68, 17, 13)}{glow(193, 78, 9, 8, 'blue')}</g>
          <g className={styles.siteSignal}>{glow(262, 10, 15, 19, 'amber')}{glow(279, 9, 13, 18, 'amber')}</g>
          <g className={styles.siteSpire}>{glow(258, 33, 14, 30, 'rose')}{glow(254, 119, 13, 9, 'rose')}</g>
          {trail('M82 109C97 96 121 90 164 87', 5.2)}
          {trail('M161 89C127 91 96 102 88 111', 4.2)}
        </>)}
      </>
    case 'homecoming':
      return <>
        <g transform="translate(81 60) rotate(-26)">{motes(75, 13, -9, 7.5)}</g>
        {/* Continue the water under the nearer ferry. The distant boat stays at anchor. */}
        <radialGradient id={id + 'haze'}>
          <stop offset=".67" stopColor="white" />
          <stop offset="1" stopColor="white" stopOpacity="0" />
        </radialGradient>
        <mask id={id + 'bay'}><ellipse cx="311.5" cy="71" rx="10.5" ry="5.5" fill={'url(#' + id + 'haze)'} /></mask>
        <g mask={'url(#' + id + 'bay)'}><use href={'#' + id} transform="translate(0 -80.4) scale(1 2)" /></g>
        {drift('water', glow(327, 74, 12, 8), styles.siteLapping)}
        <g className={styles.siteFerry}>
          {crop('ship', 'M305.8 70.4L307.5 70.1L311.9 70V68.2H312.6V69.7H314.7V70.5L317.2 70.9V72.4H305.8Z', art)}
        </g>
        {drift('smoke', glow(189, 54, 7, 5), styles.siteSteam)}
        {light(<>
          <g className={styles.siteSunset}>{glow(326, 48, 36, 22, 'amber')}{glow(327, 70, 10, 21)}</g>
          {crop('deck', 'M273 75L297 74L290 93L265 92Z',
            <g className={styles.siteTerminal}>{glow(280, 91, 18, 7, 'blue')}</g>)}
        </>)}
      </>
  }
}

// Let light travel along each recessed lamp, hold while the next one
// engages, then release the faint reflection in the surrounding metal.
function latch(d: string, delay: number) {
  return <g className={styles.siteLatch} fill="none" style={{ animationDelay: delay + 's' }}>
    <path d={d} pathLength="100" stroke="#ff8526" strokeWidth="9" opacity=".21" />
    <path d={d} pathLength="100" stroke="#ffbc4a" strokeWidth="3.4" opacity=".74" />
    <path d={d} pathLength="100" stroke="#ffffc9" strokeWidth="1.55" />
  </g>
}

function trail(d: string, seconds: number) {
  return <path className={styles.siteTrail} d={d} pathLength="100" fill="none" stroke="#ffedc5" strokeLinecap="round"
    strokeWidth="1.3" style={{ animationDuration: seconds + 's' }} />
}

function motes(w: number, h: number, rise: number, seconds: number) {
  return <g className={styles.siteMotes} style={{ '--rise': rise + 'px', animationDuration: seconds + 's' } as CSSProperties}>
    {Array.from({ length: 23 }, (_, i) =>
      <circle key={i} fill="#fffadc" cx={w * (i * i * 83 % 127) / 127} cy={h * (i * 47 % 83) / 83} r={.15 + (i % 4) * .09} />)}
  </g>
}

// Both lids travel down to the painted lower lashes. Tilt each local eye
// frame independently so a profile blink follows the cheek, even up close.
function blink(id: string, transform: string, shadow: string, skin: string) {
  return <g transform={transform}>
    <linearGradient id={id + 'lid'}>
      <stop stopColor={shadow} /><stop offset=".56" stopColor={skin} /><stop offset="1" stopColor={shadow} />
    </linearGradient>
    <clipPath id={id}><path d="M-.25 .2C.3 -3.2 4.4 -3.2 8.2 0Q4.1 1.4 -.25 1.1Z" /></clipPath>
    <g clipPath={'url(#' + id + ')'}>
      <g className={styles.siteBlink}>
        <path fill={'url(#' + id + 'lid)'} d="M-1 -5H9V1Q4 2 -1 1.25Z" />
        <path d="M-.2 .46Q3.6 .74 8.4 -.33Q4.3 1.46 -.2 .97Z" fill="#0b1013" opacity=".86" />
      </g>
    </g>
  </g>
}
