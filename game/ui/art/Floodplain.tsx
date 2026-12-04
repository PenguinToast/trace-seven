import { useId } from 'react'
import { cityArt } from './sources.ts'
import { Projection } from './Projection.tsx'
import { Wake } from './Wake.tsx'
import { box, water } from './cityArt.tsx'
import * as styles from './floodplain.module.css'
import * as city from './cityScene.module.css'

// The three curtains leave the spillway in different directions. Let
// broken threads of foam accelerate down the face and disappear into mist.
function Cascade({ gate }: { gate: number }) {
  const lean = (gate - 1) * 12
  const lip = [226, 351, 484][gate]
  return <g fill="none" stroke="#fff8de" strokeLinecap="round">
    {[0, 1, 2].map(layer => {
      const strands = Array.from({ length: 10 }, (_, i) => {
        const x = lip + (i * 17 + layer * 24 + gate * 7) % 77
        return `M${x} ${146 - (i * 7) % 9}q${lean * .37} 4 ${lean + i % 3} ${45 + i % 8}`
      })
      return <path className={styles.strands} key={layer} strokeWidth={.34 + layer * .21} d={strands.join('')}
        style={{ animationDelay: -.71 * layer - .43 * gate + 's', animationDuration: 1.37 - .17 * layer + 's' }} />
    })}
  </g>
}

// The background plate fills only the water occupied by the original ferry.
// The near bank is a fixed matte. In particular the heron, mangroves and the
// stilt house must be in front of both the moving hull and its wake.
export function Floodplain() {
  const id = useId()
  const ref = (name: string) => 'url(#' + id + name + ')'
  return <>
    <svg className={styles.floodRiver} viewBox="0 0 768 512" preserveAspectRatio="none">
      <defs>
        <image id={id} href={cityArt.floodplain.painting} width="768" height="512" />
        <radialGradient id={id + 'edge'}>
          <stop offset=".68" stopColor="white" />
          <stop offset="1" stopColor="white" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={id + 'shadow'}>
          <stop stopColor="#07191d" stopOpacity=".6" />
          <stop offset="1" stopColor="#092729" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={id + 'keel'} x2="0" y2="1">
          <stop stopColor="#603730" />
          <stop offset=".48" stopColor="#242225" />
          <stop offset="1" stopColor="#151e1e" />
        </linearGradient>
        <linearGradient id={id + 'glint'}>
          <stop stopColor="#fff4d5" stopOpacity="0" />
          <stop offset=".54" stopColor="#fff4d5" stopOpacity=".52" />
          <stop offset=".64" stopColor="#fff4d5" stopOpacity=".03" />
          <stop offset="1" stopColor="#fff4d5" stopOpacity="0" />
        </linearGradient>
        <clipPath id={id + 'glass'}>
          <path d="M331 299L350 284L421 282L445 302Z M435 282L464 283L494 303L455 301Z" />
        </clipPath>
        <mask id={id + 'pool'} maskUnits="userSpaceOnUse" x="0" y="0" width="768" height="512">
          <ellipse cx="378" cy="312" rx="297" ry="89" fill={ref('edge')} />
        </mask>
        <clipPath id={id + 'channel'}>
          <path d="M127 217Q134 268 124 345L146 348L163 354L169 392L177 440H470L469 401L515 384L532 370L554 364L558 358L580 353L585 348L604 345L607 340L616 338L616 324L610 323L610 312L617 312L617 277L615 276L617 273L617 218Z" />
        </clipPath>
        <clipPath id={id + 'water'}>
          <path d="M124 311L170 308L183 299L192 290L205 283L256 277H560L610 288V417H124Z" />
        </clipPath>
        {/* Cut around the dry hull and each strut separately. The whitewater
            between them belongs to the river, never to the moving painting. */}
        <clipPath id={id + 'boat'}>
          <path d="M292 301L304 290Q326 276 362 277L370 278L397 275L408 275Q434 272 440 279L462 280Q475 281 480 286L502 303Q538 310 551 319L550 322Q538 330 517 332L494 333L437 330L419 328L375 322L337 311L307 304Z" />
          <path d="M424 324L449 326L435 332L419 342L412 338Z M495 332L517 332L504 345.5L499 344L498 336Z" />
        </clipPath>
      </defs>
      {/* The three streams fan out at different angles. Crop at the fixed
          lip and stop at the trees, even while the water falls past them. */}
      {[
        'M224 151L308 150L302 187L282 182L251 170L214 169Z',
        'M349 149H434L443 193L347 196Z',
        'M485 151L563 152L578 183L543 186L493 189Z',
      ].map((d, i) => <g key={d}>
        <clipPath id={id + i}><path d={d} /></clipPath>
        <g clipPath={ref(String(i))}>
          <use href={'#' + id} className={styles.citySpill} style={{ animationDelay: -i * .49 + 's' }} />
          <Cascade gate={i} />
        </g>
      </g>)}
      <g mask={ref('pool')}>
        <image href={cityArt.floodplain.empty} width="768" height="512" />
      </g>
      <g clipPath={ref('channel')}>
        <Wake boat="foil" className={styles.foilCrossing} clip={ref('water')}>
          <ellipse cx="450" cy="344" rx="113" ry="14" transform="rotate(4 450 344)" fill={ref('shadow')} />
          <g className={styles.foilReflection} fill="none" stroke="#8ff8ee" strokeLinecap="round">
            <path d="M492 349H518M522 349H537M508 351H543M519 354H527M489 356H499M506 357H517" />
            <path d="M353 350H379M384 351H407M367 353H395M399 355H428M392 357H412" opacity=".58" />
          </g>
          <g className={styles.foilLift} data-waterline="">
            <path d="M292 301L318 299L371 315L425 324L490 328L532 325Q513 339 416 330L332 316L307 310Z"
              fill={ref('keel')} />
            <use href={'#' + id} clipPath={ref('boat')} />
            <g clipPath={ref('glass')}>
              <path className={styles.foilGlass} d="M263 279H315L337 306H285Z" fill={ref('glint')} />
            </g>
          </g>
        </Wake>
      </g>
    </svg>
    <Projection screen="dam" />
    <div className={city.cityMist} style={box(172, 158, 426, 73)} />
    {water(153, 353, 105, 114)}
    {water(363, 207, 80, 55)}
    <div className={city.citySteam} style={box(169, 154, 33, 64)} />
  </>
}
