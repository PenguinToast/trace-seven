import { useId } from 'react'
import { Projection } from './Projection.tsx'
import { Wake } from './Wake.tsx'
import { box, water } from './cityArt.tsx'
import './floodplain.css'

// The background plate fills only the water occupied by the original ferry.
// The near bank is a fixed matte. In particular the heron, mangroves and the
// stilt house must be in front of both the moving hull and its wake.
export function Floodplain() {
  const id = useId()
  const ref = (name: string) => 'url(#' + id + name + ')'
  const art = <use href={'#' + id} />
  return <>
    <svg className="floodRiver" viewBox="0 0 768 512" preserveAspectRatio="none">
      <defs>
        <image id={id} href="/heist-art/floodplain.webp" width="768" height="512" />
        <radialGradient id={id + 'edge'}>
          <stop offset=".68" stopColor="white" />
          <stop offset="1" stopColor="white" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={id + 'shadow'}>
          <stop stopColor="#07191d" stopOpacity=".84" />
          <stop offset="1" stopColor="#092729" stopOpacity="0" />
        </radialGradient>
        <mask id={id + 'pool'} maskUnits="userSpaceOnUse" x="0" y="0" width="768" height="512">
          <ellipse cx="378" cy="312" rx="297" ry="89" fill={ref('edge')} />
        </mask>
        <clipPath id={id + 'channel'}>
          <path d="M127 217Q134 268 124 345L146 348L163 354L169 392L177 440H470L469 401L515 384L532 370L554 364L558 358L580 353L585 348L604 345L607 340L616 338L616 324L610 323L610 312L617 312L617 277L615 276L617 273L617 218Z" />
        </clipPath>
        <clipPath id={id + 'water'}>
          <path d="M124 311L170 308L183 299L192 290L205 283L256 277H560L610 288V417H124Z" />
        </clipPath>
        <clipPath id={id + 'boat'}>
          <path d="M286 305L303 290Q325 274 362 276L370 277L397 275L408 275Q434 272 440 279L462 280Q475 281 480 286L502 303Q538 310 551 320L549 324L522 331L504 347L494 345L501 333L443 331L419 344L391 339L346 328Z" />
        </clipPath>
        <mask id={id + 'spray'} maskUnits="userSpaceOnUse" x="275" y="280" width="270" height="84">
          <ellipse cx="359" cy="327" rx="77" ry="10" transform="rotate(12 359 327)" fill={ref('edge')} />
          <ellipse cx="504" cy="347" rx="25" ry="5" fill={ref('edge')} />
        </mask>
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
          <use href={'#' + id} className="citySpill" style={{ animationDelay: -i * .49 + 's' }} />
        </g>
      </g>)}
      <g mask={ref('pool')}>
        <image href="/heist-art/floodplain-empty.webp" width="768" height="512" />
      </g>
      <g clipPath={ref('channel')}>
        <Wake boat="foil" className="foilCrossing" clip={ref('water')}>
          <ellipse cx="420" cy="343" rx="147" ry="14" transform="rotate(7 420 343)" fill={ref('shadow')} />
          <g className="foilLift">
            <g clipPath={ref('boat')}>{art}</g>
            <g mask={ref('spray')} opacity=".62">{art}</g>
          </g>
        </Wake>
      </g>
    </svg>
    <Projection screen="dam" />
    <div className="cityMist" style={box(172, 158, 426, 73)} />
    {water(153, 353, 105, 114)}
    {water(363, 207, 80, 55)}
    <div className="citySteam" style={box(169, 154, 33, 64)} />
  </>
}
