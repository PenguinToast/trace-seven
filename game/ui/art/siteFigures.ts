import type { Figure } from './figures.ts'

// Heist headers use a 360-unit drawing. Pivot at the point of contact,
// following clothing seams so the hands, wheel and tether stay planted.
export const siteFigures = {
  switchyard: {
    pivot: [288, 153], rise: 5.5, period: 4.4,
    path: `M229 130 Q236 120 248 122 L243 121 Q244 117 249 116
      Q237 116 244 109 L254 104 Q249 103 246 107 Q248 104 257 102
      L259 97 Q263 94 269 94 Q277 85 286 88 Q292 89 294 94
      Q300 94 307 101 Q313 109 313 119 L314 117 Q315 128 306 131
      L305 136 Q316 139 318 146 L316 152 L300 154 L286 150
      L271 161 L247 163 Q245 145 228 148 L218 150 L223 139 Z`,
  },
  skyhook: {
    pivot: [312, 133], rise: 4, period: 5.25,
    // Let the helmet settle against the dark neck ring, behind the sleeve.
    path: `M270 121 Q274 111 274 103 Q276 85 279 82 L278 78
      Q284 60 291 60 Q306 45 320 45 Q343 44 354 60
      Q362 71 358 91 L355 100 L359 102 L357 112 L350 119
      L350 125 L336 128 Q305 142 279 128Z`,
  },
  sluice: {
    pivot: [309, 143], rise: 5.25, period: 4.7,
    path: `M274 94 Q278 88 284 88 L291 84 L303 82 Q311 82 320 91
      L331 93 L341 98 L349 106 L353 116 L351 128 L360 136
      V157 L333 155 L316 160 Q310 140 294 138 L279 134
      L289 131 L292 127 L283 127 Q280 127 280 120 L279 119
      L279 116 L277 114 L279 108 L274 109 L277 102 L273 104 Z`,
  },
  evidence: {
    pivot: [283, 95], rise: 4.8, period: 6.2,
    path: `M269 93 L268 88 L266.5 81 L270 71 L271 67 L274 67
      L276 63 L272 59 Q266 58 268 54 Q270 48 276 49 L277 51
      Q283 47 290 53 Q294 56 292 60 L290 62 L289 65 L288 65
      L285 69 L281 68 L280 70 L283 72 L283 75 Q291 81 290 87
      L285 91 L278 95Z`,
  },
} satisfies Record<string, Figure>
