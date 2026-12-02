// Pixel coordinates on the 1672 × 940 master. The inner part of each
// oval moves as one piece. Motion falls off toward its pinned perimeter.
type Eye = [x: number, y: number, halfWidth: number, halfHeight: number, slope: number]
export type Pose = {
  area: [x: number, y: number, radiusX: number, radiusY: number]
  move: [dx: number, dy: number, radians: number]
  speaker?: string
  doubleBlink?: boolean
  eyes?: Eye[]
  period?: number
}

// A single texture and a regular triangle mesh. Only vertices do the
// animation math. The fragment shader just samples the original artwork.
const vertex = `#version 300 es
uniform vec2 grid;
uniform int count, eyes;
uniform vec4 area[3], pose[3], eye[4];
uniform vec2 lid[4];
out vec2 uv;
out float ink;
void main() {
  const vec2 size = vec2(1672, 940);
  uv = vec2(gl_VertexID / 2, gl_InstanceID + gl_VertexID % 2) / grid;
  vec2 p = uv * size;
  vec2 d = vec2(0);
  ink = 0.0;
  for (int i = 0; i < eyes; ++i) {
    if (lid[i].y <= 0.0) continue;
    vec2 q = p - eye[i].xy;
    q.y -= q.x * lid[i].x;
    vec2 r = abs(q / eye[i].zw);
    float w = (1.0 - smoothstep(1.0, 1.57, r.x)) * (1.0 - smoothstep(1.0, 1.86, r.y));
    float curve = 0.48 - 0.28 * min(r.x * r.x, 1.4);
    d.y += w * (curve * eye[i].w - q.y) * lid[i].y;
    // Preserve the dark lash when the last few pixels of white collapse.
    ink += smoothstep(0.76, 0.93, lid[i].y) *
      (1.0 - smoothstep(0.84, 1.15, r.x)) * (1.0 - smoothstep(0.76, 1.1, r.y));
  }
  for (int i = 0; i < count; ++i) {
    vec2 q = p - area[i].xy;
    float w = 1.0 - smoothstep(0.55, 1.0, length(q / area[i].zw));
    // Small rotation about a pivot below the face, including its lids.
    vec2 pivot = q + d - vec2(0, area[i].w * 0.43);
    d += w * pose[i].w * (pose[i].xy + pose[i].z * vec2(-pivot.y, pivot.x));
  }
  vec2 margin = min(p, size - p);
  d *= smoothstep(0.0, 55.0, min(margin.x, margin.y));
  gl_Position = vec4((uv + d/size - 0.5) * vec2(2, -2), 0, 1);
}`
const fragment = `#version 300 es
precision highp float;
in vec2 uv;
in float ink;
uniform sampler2D art;
out vec4 color;
void main() { color = mix(texture(art, uv), vec4(.06,.04,.05,1), ink); }`

function blink(t: number) {
  // One quick downstroke, a closed hold, then a slower opening.
  return Math.max(0, Math.min(0.93, t / 0.065, (0.24 - t) / 0.1))
}

export function renderer(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext('webgl2', {
    alpha: false,
    depth: false,
    antialias: false,
    powerPreference: 'low-power',
  })
  if (!gl || gl.isContextLost()) return
  const program = gl.createProgram()!
  for (const [type, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(type)!
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
    gl.deleteShader(shader)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program)
    return
  }
  gl.useProgram(program)
  const uniform = (key: string) => gl.getUniformLocation(program, key)
  const texture = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  return {
    stage(image: HTMLImageElement, actors: Pose[]) {
      const eyes = actors.flatMap((p) => p.eyes ?? [])
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
      gl.uniform1i(uniform('count'), actors.length)
      gl.uniform1i(uniform('eyes'), eyes.length)
      gl.uniform4fv(
        uniform('area'),
        actors.flatMap((p) => p.area),
      )
      if (eyes.length)
        gl.uniform4fv(
          uniform('eye'),
          eyes.flatMap((e) => e.slice(0, 4)),
        )
      const grid = uniform('grid')
      const pose = uniform('pose')
      const lid = uniform('lid')
      const emphasis = actors.map(() => 0)
      const motion = new Float32Array(actors.flatMap((p) => [...p.move, 0]))
      const lids = new Float32Array(eyes.flatMap((e) => [e[4], 0]))
      return (t: number, dt: number, voice: string) => {
        let j = 0,
          closing = false
        actors.forEach((p, i) => {
          emphasis[i] += ((p.speaker === voice ? 0.72 : 0) - emphasis[i]) * (1 - Math.exp(-dt * 5))
          const phase = (2 * Math.PI * t) / (p.period ?? 4.6 + i * 0.7)
          motion[i * 4 + 3] = emphasis[i] + 0.55 * Math.sin(phase) + 0.15 * Math.sin(phase * 0.43)
          if (!p.eyes) return
          const offset = (t - (p.doubleBlink ? 1 : 1.6 + 0.83 * i)) % (5.73 + 1.41 * i)
          const shut = p.doubleBlink ? Math.max(blink(offset), blink(offset - 0.43)) : blink(offset)
          closing ||= shut > 0
          for (let k = 0; k < p.eyes.length; ++k) lids[j++ * 2 + 1] = shut
        })
        gl.uniform4fv(pose, motion)
        if (eyes.length) gl.uniform2fv(lid, lids)
        // Only the eyelids need a fine mesh.
        const cols = closing ? 336 : 96,
          rows = closing ? 189 : 54
        gl.uniform2f(grid, cols, rows)
        gl.viewport(0, 0, canvas.width, canvas.height)
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, (cols + 1) * 2, rows)
      }
    },
    dispose() {
      gl.deleteTexture(texture)
      gl.deleteProgram(program)
    },
  }
}
