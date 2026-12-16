/// <reference types="@webgpu/types" />
import { runShader } from './runShader.ts'

type Renderer = { device: GPUDevice; format: GPUTextureFormat; pipeline: GPURenderPipeline }

// The open page owns the device. Nothing in a match has to await it.
let started = false
let renderer: Renderer | undefined

export function getTrailRenderer() { return renderer }

export async function prepareRunTrails() {
  const gpu = navigator.gpu
  if (started || !gpu) return
  started = true
  try {
    const adapter = await gpu.requestAdapter()
    if (!adapter || adapter.info?.isFallbackAdapter) return
    const device = await adapter.requestDevice()
    let lost = false
    void device.lost.then(() => {
      lost = true
      renderer = undefined
      started = false // The next match can request a replacement.
    })
    const format = gpu.getPreferredCanvasFormat()
    const module = device.createShaderModule({ label: 'run', code: runShader })
    const over: GPUBlendComponent = { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' }
    const pipeline = await device.createRenderPipelineAsync({
      label: 'run', layout: 'auto',
      vertex: { module, entryPoint: 'vs' },
      fragment: { module, entryPoint: 'fs', targets: [{ format, blend: { color: over, alpha: over } }] },
    })
    if (!lost) renderer = { device, format, pipeline }
  } catch {
    // An unavailable device or unsupported shader leaves the SVG path active.
  }
}

// Submit only geometry and time. No art, titles or private card data.
export function trailCanvas(current: Renderer, box: DOMRect, data: Float32Array, vertices: number) {
  const { x, y, width, height } = box
  const { device, format, pipeline } = current
  const ratio = Math.min(devicePixelRatio, 2, Math.sqrt(1_500_000 / (width * height)))
  const canvas = document.createElement('canvas')
  canvas.width = Math.ceil(width * ratio)
  canvas.height = Math.ceil(height * ratio)
  if (Math.max(canvas.width, canvas.height) > device.limits.maxTextureDimension2D) return
  canvas.dataset.effect = 'run'
  canvas.setAttribute('aria-hidden', 'true')
  Object.assign(canvas.style, { position: 'fixed', right: 'auto', bottom: 'auto', pointerEvents: 'none',
    left: x + 'px', top: y + 'px', width: width + 'px', height: height + 'px' })
  const context = canvas.getContext('webgpu')
  if (!context) return
  try {
    context.configure({ device, format, alphaMode: 'premultiplied' })
  } catch {
    return
  }
  const geometry = device.createBuffer({ size: data.byteLength, usage: GPUBufferUsage.STORAGE, mappedAtCreation: true })
  new Float32Array(geometry.getMappedRange()).set(data)
  geometry.unmap()
  const params = new Float32Array([width, height, 0, ratio])
  const clock = device.createBuffer({ size: params.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST })
  const group = device.createBindGroup({
    layout: pipeline.getBindGroupLayout(0),
    entries: [{ binding: 0, resource: { buffer: clock } }, { binding: 1, resource: { buffer: geometry } }],
  })

  const follow = (animation: Animation) => {
    let frame = 0
    const stop = () => {
      cancelAnimationFrame(frame)
      geometry.destroy()
      clock.destroy()
      context.unconfigure()
      canvas.remove()
      animation.removeEventListener('cancel', stop)
      animation.removeEventListener('finish', stop)
    }
    animation.addEventListener('cancel', stop)
    animation.addEventListener('finish', stop)
    // Follow the same clock as the DOM effects, including delayed launch,
    // speed changes, pauses and cancellation. No callbacks between flights.
    let previous: number | null = null
    const draw = () => {
      if (current !== renderer || !canvas.isConnected || animation.playState === 'idle') return stop()
      frame = requestAnimationFrame(draw)
      const t = animation.effect!.getComputedTiming().progress
      if (t === previous || t == null || t === 0 && previous === null) return
      previous = t
      params[2] = t
      device.queue.writeBuffer(clock, 0, params)
      const commands = device.createCommandEncoder()
      const pass = commands.beginRenderPass({ colorAttachments: [{
        view: context.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store',
      }] })
      pass.setPipeline(pipeline)
      pass.setBindGroup(0, group)
      pass.draw(vertices)
      pass.end()
      device.queue.submit([commands.finish()])
    }
    frame = requestAnimationFrame(draw)
  }
  return { canvas, follow }
}
