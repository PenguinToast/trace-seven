import { useId, type CSSProperties, type ReactNode } from 'react'
import { sitePainting, type SiteJob } from './sources.ts'
import { Character } from './CharacterLayers.tsx'
import { siteFigures } from './siteFigures.ts'
import { SceneFrame } from './SceneFrame.tsx'
import { Downpour, Spillway, WheelSpray } from './SiteWater.tsx'
import { CloudBank } from './HarborAir.tsx'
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
      <svg width="0" height="0">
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
      </svg>
      {job === 'skyhook' && <CloudBank frame={size} height={36} art={'#' + id} strip={[289, 71]} span={[276, 360]} wind={-1.5} softness={2.1}
        shape="M289 -5H366V23Q349 21 324 15L287 9Z" />}
      {job === 'relay' && <CloudBank frame={size} height={88} art={'#' + id} strip={[49, 137]} span={[20, 189]} wind={-1.25} softness={5}
        shape="M42 0H182V37L118 52L32 67Z" />}
      <svg className={styles.sitePainting} viewBox={size.viewBox} preserveAspectRatio="none">
        {layers(job, id)}
      </svg>
      {(job === 'warehouse' || job === 'headquarters') && <Downpour dock={job === 'warehouse'} />}
    </SceneFrame>
  </div>
}

function layers(job: SiteJob, id: string) {
  const art = <use href={'#' + id} />
  const glow = (x: number, y: number, rx: number, ry = rx, color: keyof typeof colors = 'white') =>
    <ellipse cx={x} cy={y} rx={rx} ry={ry} fill={'url(#' + id + color + ')'} />
  const crop = (name: string, d: string, child: ReactNode) => <>
    <clipPath id={id + name}><path d={d} /></clipPath>
    <g clipPath={'url(#' + id + name + ')'}>{child}</g>
  </>
  const light = (child: ReactNode) => <g className={styles.siteLight} mask={'url(#' + id + 'ink)'}>{child}</g>
  // Restrict the two moving copies to the patch of mist or water. Without
  // the bounds, even a curl of smoke invalidates the whole painting.
  const flow = (name: string, patches: [number, number, number, number][], dx: number, dy: number, seconds: number) => {
    const x = Math.min(...patches.map(([cx, , rx]) => cx - rx))
    const y = Math.min(...patches.map(([, cy, , ry]) => cy - ry))
    const width = Math.max(...patches.map(([cx, , rx]) => cx + rx)) - x
    const height = Math.max(...patches.map(([, cy, , ry]) => cy + ry)) - y
    return <>
      <mask id={id + name} maskUnits="userSpaceOnUse" x={x} y={y} width={width} height={height}>
        {patches.map(([cx, cy, rx, ry], i) => <ellipse key={i} cx={cx} cy={cy} rx={rx} ry={ry} fill={'url(#' + id + 'white)'} />)}
      </mask>
      <g mask={'url(#' + id + name + ')'}>
        {[-.21, -.71].map(phase => <g key={phase} className={styles.flow} style={{
          '--wind': dx + 'px', '--lift': dy + 'px', animationDuration: seconds + 's', animationDelay: phase * seconds + 's',
        } as CSSProperties}>{art}</g>)}
      </g>
    </>
  }
  switch (job) {
    case 'vault':
      return <>
        {flow('mist', [[118, 55, 24, 21], [154, 120, 36, 14], [320, 85, 19, 8]], 6, -12, 5.6)}
        {/* Unproject each brass hub before rotating it inside its fixed collar. */}
        {[[192.2, 63, 6.4, 8.2], [296, 53, 9.5, 10.2]].map(([x, y, rx, ry], i) =>
          <g key={x} transform={`translate(${x} ${y}) scale(${rx} ${ry})`}>
            <clipPath id={id + 'hub' + i}><circle r="1" /></clipPath>
            <g clipPath={'url(#' + id + 'hub' + i + ')'}>
              <g className={styles.tumbler} style={{ animationDelay: i * 2.3 + 's' }}>
                <use href={'#' + id} transform={`scale(${1 / rx} ${1 / ry}) translate(${-x} ${-y})`} />
              </g>
            </g>
          </g>)}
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
        {flow('exhaust', [[316, 52, 9, 9], [271, 82, 12, 5]], 5, -7, 3.3)}
        {flow('waves', [[39, 116, 42, 16]], 10, -3, 2.7)}
        {flow('dock', [[188, 106, 33, 4], [246, 119, 27, 7], [315, 117, 29, 7]], 1, 2, 1.6)}
        {light(<g className={styles.siteDockLamp}>
          {glow(332, 33, 14, 17, 'amber')}{glow(333, 120, 9, 15, 'amber')}{glow(332, 33, 5, 2)}
        </g>)}
      </>
    case 'switchyard':
      return <>
        <Spillway distant />
        {flow('falls', [[211, 96, 5, 8], [285, 50, 5, 6]], -.6, 5, .94)}
        {/* Approach once on arrival, braking at the bend. Keep the far end
            behind the red shoulder as the nose fills the width of the track. */}
        <linearGradient id={id + 'railFog'} x2="0" y2="1">
          <stop offset=".79" stopColor="white" />
          <stop offset="1" stopColor="white" stopOpacity="0" />
        </linearGradient>
        <mask id={id + 'train'}>
          <path fill={'url(#' + id + 'railFog)'} d="M115.4 131Q114 115 123 105Q128 99 136 99Q146 99 153 103Q190 116 238 124L238 134L159 135L119 137Z" />
          {glow(117, 124, 21, 14)}{glow(115, 127, 15, 9)}{glow(121, 128, 16, 10)}
        </mask>
        {crop('tracks', 'M40 79H239V121L233 124L220 133L201 141L191 155H40Z',
          <g className={styles.arrival}>
            <g mask={'url(#' + id + 'train)'}>{art}</g>
            {light(crop('cars', 'M155 110Q183 116 228 122V128L155 121Z',
              <g className={styles.siteCabins}>{glow(231, 121, 21, 14, 'jade')}</g>))}
            <g className={styles.siteHeadlamps}>
              {glow(137, 123, 21, 11, 'amber')}{glow(117, 123, 14, 9, 'amber')}
              {glow(127, 124, 37, 1.4)}{glow(136, 123, 6, 3)}{glow(117, 123, 3, 2)}
            </g>
            {flow('vapor', [[107, 126, 9, 10], [175, 135, 20, 3.2]], -4, -5, 2.7)}
          </g>)}
        <mask id={id + 'sleepers'}>{glow(135, 148, 8, 16)}{glow(116, 148, 9, 17)}</mask>
        <g className={styles.railLight}>
          <g mask={'url(#' + id + 'sleepers)'}>{art}</g>
          {light(<>{glow(135, 148, 10, 19, 'amber')}{glow(116, 148, 9, 17, 'amber')}</>)}
        </g>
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
        {flow('clouds', [[266, 57, 9, 13], [173, 165, 22, 22]], -11, -4, 8.7)}
        {flow('coast', [[302, 33, 30, 12]], -4, -1.5, 12.2)}
        <Character art={'#' + id} figure={siteFigures.skyhook}>
          <filter id={id + 'lash'}><feGaussianBlur stdDeviation=".37" /></filter>
          <g filter={'url(#' + id + 'lash)'}>
            {blink(id + 'far', 'translate(293.8 91.6) rotate(22) scale(.96 1.1)', '#311918', '#72402c')}
            {blink(id + 'near', 'translate(310.6 98.9) rotate(21) scale(1.26 1.25)', '#401e17', '#9a5837')}
          </g>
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
        {flow('falls', [[105, 102, 22, 13], [141, 106, 30, 18], [170, 96, 12, 12]], -4, 11, 1.12)}
        <Spillway />
        {flow('surf', [[136, 173, 22, 28], [187, 211, 57, 16], [283, 219, 50, 13]], -8, -4, 1.8)}
        <WheelSpray />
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
          {/* Water carries the rootlets further than the broad leaves. The
              stem stays together and the stainless rim never moves. */}
          <radialGradient id={id + 'fluid'}>
            <stop offset=".79" stopColor="white" />
            <stop offset="1" stopColor="white" stopOpacity="0" />
          </radialGradient>
          <mask id={id + 'plant'}><ellipse cx="300" cy="51" rx="46" ry="47" fill={'url(#' + id + 'fluid)'} /></mask>
          <g mask={'url(#' + id + 'plant)'}>
            {crop('leaves', 'M254 4H346V55H254Z', <g className={styles.leaves}>{art}</g>)}
            {crop('roots', 'M254 54.9H346V90H254Z', <g className={styles.roots}>{art}</g>)}
          </g>
          {[[269, 5.5], [333, 4.9], [280, 8.3], [324, 6.4]].map(([x, period], i) =>
            <g key={x} transform={`translate(${x} 92)`}>
              <g className={styles.bubbles} style={{ animationDuration: period + 's', animationDelay: -i * 1.8 + 's' }}>
                {Array.from({ length: 12 }, (_, k) => <circle key={k} cx={k * (23 + i) % 7} cy={k * k * (19 + i * 2) % 41}
                  r={.26 + k % 4 * .22} fill="#e3ffff33" stroke="#dcffee" strokeWidth=".25" />)}
              </g>
            </g>)}
          {light(<g className={styles.siteCulture}>{glow(302, 91, 55, 17, 'jade')}{glow(302, 91, 49, 2.7)}</g>)}
        </>)}
        {light(<g className={styles.siteLabFloor}>{glow(301, 116, 51, 15, 'jade')}{glow(289, 104, 30, 5)}</g>)}
      </>
    case 'evidence':
      return <>
        {/* The sleeves swing out of phase from the clips on the overhead rail. */}
        {[
          [197, 30, 'M191.5 31L203.5 28V50L191 53Z'],
          [213, 24, 'M207 25L219 21V44L207 47Z'],
          [232, 19, 'M224 20L240 16V43L224 47Z'],
          [269, 7, 'M259 10L279 4L280 36L259 41Z'],
          [312, 0, 'M295 0H325L329 25L298 33Z'],
        ].map(([x, y, path], i) =>
          <g key={x} className={styles.sleeve} style={{ transformOrigin: x + 'px ' + y + 'px',
            animationDuration: 4 + i * .46 + 's', animationDelay: -i * 1.3 + 's' }}>
            {crop('sleeve' + i, String(path), art)}
          </g>)}
        <Character art={'#' + id} figure={siteFigures.evidence} />
        <g transform="translate(145 29) rotate(26)">{motes(125, 17, -12, 8.6)}</g>
        <g transform="translate(117 4) rotate(26)">{motes(154, 12, -8, 6.2)}</g>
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
        {/* Offset the two feeds. The rising gold ribbon crosses the lower
            screen, so keep it in front as the bars scroll underneath. */}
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
        {crop('bid', 'M259 62Q281 58 306 61V62L283 70H259Z M294 69L306 64.5V69Z',
          <g className={styles.bid}>
            {[259, 322].map(x => <use key={x} href={'#' + id + 'prices'} x={x} y="59" width="63" height="12" />)}
          </g>)}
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
        {flow('cloudbank', [[138, 69, 48, 11], [214, 16, 20, 17]], -9, 1, 13)}
        {flow('sun', [[113, 106, 15, 11]], 1, -2, 2.9)}
        {light(<>
          {crop('dish', 'M204.8 80Q204 60 276 20L313 0H351Q345 26 269 62Q222 87 209 83Z',
            <g transform="rotate(-29 274 44)"><g className={styles.siteDish}>{glow(275, 67, 96, 9, 'rose')}{glow(275, 67, 73, 3)}</g></g>)}
          <g className={styles.siteReceiver}>{glow(240, 16, 16, 14, 'amber')}{glow(240, 16, 7, 5)}</g>
          <g className={styles.siteUplink} stroke="#fff0c1" strokeWidth="1" fill="none" strokeLinecap="round">
            <path pathLength="100" d="M244 74L240 16 M274 57L240 16 M304 32L240 16" />
          </g>
          {trail('M190.3 87L190.6 0', 5.8)}
          {trail('M102 123C129 123 165 116 144 112Q171 106 144 103', 6.4)}
        </>)}
      </>
    case 'headquarters':
      return <>
        {flow('storm', [[171, 16, 61, 22], [325, 13, 28, 11]], -14, 6, 6.3)}
        {flow('river', [[248, 123, 98, 9]], 2, 2, 2.2)}
        <linearGradient id={id + 'beam'}>
          <stop stopColor="#f4fcff" stopOpacity=".52" />
          <stop offset=".77" stopColor="#b9e7ff" stopOpacity=".12" />
          <stop offset="1" stopColor="#b9e7ff" stopOpacity="0" />
        </linearGradient>
        <filter id={id + 'mist'}><feGaussianBlur stdDeviation=".58" /></filter>
        {[[166, 48, 1], [339, 51, -.69]].map(([x, y, scale], i) =>
          <g key={x} transform={`translate(${x} ${y}) scale(${scale} ${Math.abs(scale)}) rotate(36)`}>
            <g className={styles.patrol} style={{ animationDuration: i ? '8.7s' : '11.6s' }}>
              <path fill={'url(#' + id + 'beam)'} filter={'url(#' + id + 'mist)'} d="M0 0L56 -9V9Z" />
              {glow(0, 0, 3, 1.8)}
              <g opacity=".58">{glow(43, 0, 10, 8, 'blue')}{glow(44, 0, 8, 4)}</g>
            </g>
          </g>)}
        {light(<>
          <g className={styles.siteSignal}>{glow(262, 10, 15, 19, 'amber')}{glow(279, 9, 13, 18, 'amber')}</g>
          <g className={styles.siteSpire}>{glow(258, 33, 14, 30, 'rose')}{glow(254, 119, 13, 9, 'rose')}</g>
          {trail('M82 109C97 96 121 90 164 87', 5.2)}
          {trail('M161 89C127 91 96 102 88 111', 4.2)}
        </>)}
      </>
    case 'homecoming':
      return <>
        <Gulls id={id} />
        <g transform="translate(81 60) rotate(-26)">{motes(75, 13, -9, 7.5)}</g>
        {/* Continue the water under the nearer ferry. The distant boat stays at anchor. */}
        <radialGradient id={id + 'haze'}>
          <stop offset=".67" stopColor="white" />
          <stop offset="1" stopColor="white" stopOpacity="0" />
        </radialGradient>
        <mask id={id + 'bay'}><ellipse cx="311.5" cy="71" rx="10.5" ry="5.5" fill={'url(#' + id + 'haze)'} /></mask>
        <g mask={'url(#' + id + 'bay)'}><use href={'#' + id} transform="translate(0 -80.4) scale(1 2)" /></g>
        {flow('water', [[327, 74, 12, 8]], 1, 1.5, 1.8)}
        <g className={styles.siteFerry}>
          <path className={styles.wake} d="M306 72.2Q316 74 331 74M309 72.4L324 72.7M317 72L327 71.7" fill="none" stroke="#ffefde" strokeWidth=".46" />
          {crop('ship', 'M305.8 70.4L307.5 70.1L311.9 70V68.2H312.6V69.7H314.7V70.5L317.2 70.9V72.4H305.8Z', art)}
        </g>
        {flow('smoke', [[189, 54, 7, 5]], 4, -4, 3.8)}
        {light(<>
          <g className={styles.siteSunset}>{glow(326, 48, 36, 22, 'amber')}{glow(327, 70, 10, 21)}</g>
          {crop('deck', 'M273 75L297 74L290 93L265 92Z',
            <g className={styles.siteTerminal}>{glow(280, 91, 18, 7, 'blue')}</g>)}
        </>)}
      </>
  }
}

// Sample the adjacent sky at the same altitude. The upper pair have clear
// sky to their left and the lower three have it to their right.
function Gulls({ id }: { id: string }) {
  const flock = [[342, 17.3, 1], [327, 22.7, .71], [317, 32.4, .59], [313.4, 38.6, .57], [305, 43.6, .48]]
  return <>
    <radialGradient id={id + 'skyline'}>
      <stop offset=".66" stopColor="white" />
      <stop offset="1" stopColor="white" stopOpacity="0" />
    </radialGradient>
    <mask id={id + 'sky'}>
      {flock.map(([x, y, size]) => <ellipse key={x} cx={x} cy={y} rx={10.6 * size} ry={5.4 * size} fill={'url(#' + id + 'skyline)'} />)}
    </mask>
    <clipPath id={id + 'upper'}><rect width="360" height="27" /></clipPath>
    <g mask={'url(#' + id + 'sky)'}>
      <use href={'#' + id} x="-11" />
      <use href={'#' + id} x="17" y="1.8" clipPath={'url(#' + id + 'upper)'} />
    </g>
    {flock.map(([x, y, size], i) =>
      <g key={x} transform={`translate(300 ${y})`} fill="#644a4b">
        <g className={styles.glide} style={{ animationDelay: -(x - 300) / 5 + 's' }}>
          <g transform={`scale(${size})`}>
            <g className={styles.wings} style={{ animationDuration: 4.6 + i * .31 + 's', animationDelay: -i * 1.3 + 's' }}>
              <path d="M.4.3Q-2.1-1.3-4.6-1.8L-7.4-3.2Q-4.1-3.3-.4-.6Q2.5-2.4 6.9-1.3Q2.3-1.5.4.3" />
            </g>
            <path d="M-1.1.6L-.6-.45L1.3-.28L2.4.15L.6.4L-.2 1.3Z" fill="#fff1ce" stroke="#76585d" strokeWidth=".22" />
          </g>
        </g>
      </g>)}
  </>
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
