import { memo, type ReactNode } from 'react'
import { lamp, passing, patch, rain } from './art/atmosphere.tsx'
import type { HomeMode } from './homeActivity.ts'
import './homeDetails.css'

export type HomeScene = HomeMode | 'welcome'
const art = { practice: 'skirmish', lobby: 'multiplayer', heist: 'heist', camp: 'campaign', puzzles: 'puzzles', welcome: 'welcome' }
export const tile = (mode: HomeMode) => '/home-art/' + art[mode] + '-tile.webp'
export const painting = (mode: HomeScene) => mode === 'camp' ? '/cel-cover.webp' : '/home-art/' + art[mode] + '.webp'

// Trace highlights on the original 1672 × 940 illustration. Keep each
// animated region small and aligned with the painting at every crop.
function Detail({ region, effect, children }: {
  region: [number, number, number, number]
  effect: string
  children: ReactNode
}) {
  const [x, y, width, height] = region
  return <div className={'homeDetail ' + effect} style={patch(x / 2, y / 2, width / 2, height / 2)}>
    <svg viewBox={region.join(' ')} fill="none" strokeLinecap="round" strokeLinejoin="round">{children}</svg>
  </div>
}

function details(mode: HomeScene) {
  switch (mode) {
    case 'welcome':
      return <>
        <Detail region={[1218, 266, 51, 35]} effect="homeBlink">
          <path fill="#a64721" d="M1229 284 L1236 275 Q1245 273 1259 278 L1236 291Z"/>
          <path d="M1227 283 Q1243 292 1258 279"/>
        </Detail>
        {lamp(255, 195, 144, 105, 'amber', 9, -2)}
        {passing(441, 190, 0, -184, 11, -3)}
        <Detail region={[510, 500, 300, 130]} effect="homeMonorail">
          <path pathLength="100" d="M666 600 C845 572 810 558 604 546 S667 514 777 512" />
        </Detail>
        {lamp(435, 212, 39, 28, 'amber', 5.8)}
      </>
    case 'practice':
      return <>
        <Detail region={[980, 427, 110, 52]} effect="homeBlink">
          <path fill="#963e20" d="M991 448 Q1008 451 1040 435 L1066 436 Q1063 454 1067 466 Q1033 470 991 448"/>
          <path d="M991 448 Q1031 470 1065 465 M1005 455l-9 2 M1011 458l-7 3"/>
        </Detail>
        {rain(317, -35, 300, 207, .96, -9)}
        {rain(524, 281, 231, 229, .82, -9)}
        <Detail region={[1440, 77, 230, 420]} effect="homeArc">
          <path pathLength="100" d="M1660 104 L1614 114 1586 137 1567 146 1542 148 1518 173 1494 193 1500 226 1501 280 1485 306 1465 326 1455 363 1473 378 1495 403 1527 420 1519 445 1500 470" />
        </Detail>
        {lamp(655, 108, 71, 53, 'blue', 4.9, -.8)}
        {lamp(748, 97, 70, 64, 'blue', 4.9, -1.3)}
      </>
    case 'lobby':
      return <>
        <Detail region={[838, 268, 107, 63]} effect="homeBlink">
          <path fill="#b15a39" d="M849 280 Q884 268 897 282 L896 295Z M916 312 Q928 301 937 305 L931 318Z"/>
          <path d="M847 279 Q884 297 896 294 M916 312 Q925 319 936 314"/>
        </Detail>
        <Detail region={[1240, 272, 113, 52]} effect="homeBlink reply">
          <path fill="#8c412a" d="M1286 282 Q1319 276 1339 281 L1289 300Z M1249 303 L1263 301 1266 313Z"/>
          <path d="M1288 299 Q1312 302 1340 281 M1249 304 Q1256 311 1265 313"/>
        </Detail>
        {rain(473, -20, 143, 151, 1.25, -2)}
        {lamp(537, 137, 83, 100, 'rose', 6.2, -1)}
        {passing(539, 99, 54, -23, 6.4, -3)}
        <Detail region={[1380, 180, 82, 66]} effect="homeImplant">
          <g transform="translate(1411 219) rotate(-32)">
            {[0, 13, 26].map(x => <rect key={x} x={x - 4} y="-4" width="8" height="8" rx="1" />)}
          </g>
        </Detail>
        {lamp(572, 208, 94, 25, 'rose', 4.3, -2)}
      </>
    case 'heist':
      return <>
        <Detail region={[1230, 222, 143, 125]} effect="homeBlink">
          <path fill="#67412d" d="M1293 266 Q1318 230 1359 223 L1366 228 Q1348 254 1301 277Z M1237 326 L1255 307 1248 337Z"/>
          <path d="M1301 276 Q1345 254 1357 235 M1348 246l9-3 M1340 253l8-2 M1237 334 L1248 336"/>
        </Detail>
        {rain(218, -30, 366, 323, .8, -11)}
        {rain(527, 213, 350, 278, .62, -11)}
        {passing(287, 156, 104, 34, 5.5, -1.8)}
        {lamp(518, 189, 64, 85, 'mint', 4.8)}
        <Detail region={[999, 323, 76, 113]} effect="homeChip">
          <path d="M1018 405 L1051 407" />
        </Detail>
        <Detail region={[1490, 205, 80, 90]} effect="homeReceiver">
          <path pathLength="100" d="M1517 269 L1521 251 M1525 246 L1547 225" />
        </Detail>
      </>
    case 'camp':
      return <>
        <Detail region={[921, 244, 188, 98]} effect="homeBlink">
          <path fill="#854529" d="M928 320 Q960 300 1009 277 Q1005 296 1008 319 Q964 336 928 320 M1064 286 Q1066 260 1092 249 L1095 287 1066 296Z"/>
          <path d="M929 319 Q969 338 1009 318 M936 322l-9 2 M946 325l-7 4 M1067 294 Q1085 294 1095 283"/>
        </Detail>
        <Detail region={[1260, 196, 155, 106]} effect="homeBlink reply">
          <path fill="#864024" d="M1321 225 Q1351 203 1397 207 Q1378 240 1341 249Z M1271 264 1295 262 1279 292Z"/>
          <path d="M1340 248 Q1373 243 1403 210 M1392 221l10-2 M1388 225l10 1 M1270 283 L1279 291"/>
        </Detail>
        {rain(32, 16, 319, 360, .89, -10)}
        {rain(494, 2, 161, 302, .77, -10)}
        {lamp(84, 148, 218, 170, 'storm', 12, -2)}
        {lamp(569, 28, 31, 31, 'red', 4.1, -1)}
        {lamp(582, 8, 24, 24, 'red', 4.1)}
        <Detail region={[1134, 460, 148, 140]} effect="homeWindows">
          <path d="M1194 482 h3 m17 0 h14 M1173 528 h10 M1231 565 h9" />
          <path d="M1153 501 h1 m23 0 h5 M1215 512 h3 m6 0 h14 M1267 552 h7" />
        </Detail>
        {passing(121, 332, 88, 22, 5.5, -3)}
        {lamp(393, 389, 56, 33, 'red', 4.6)}
      </>
    case 'puzzles':
      return <>
        <Detail region={[600, 0, 660, 680]} effect="homePuzzle">
          <path pathLength="100" d="M783 605 L892 633 881 504 978 522 971 410 780 376 769 263 815 230 719 213 811 152 961 179 1012 137 968 130 1027 88" />
          <path pathLength="100" d="M1238 418 L1170 483 1174 528 1121 582 1115 423 1162 379 1159 294 1126 286" />
        </Detail>
        {lamp(560, 135, 70, 101, 'amber', 5.3)}
        {lamp(550, 418, 249, 52, 'amber', 5.3, -.35)}
      </>
  }
}

export const HomeAtmosphere = memo(function HomeAtmosphere({ mode }: { mode: HomeScene }) {
  return <div className="atmosphere">{details(mode)}</div>
})
