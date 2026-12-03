// Install before navigation with Playwright's addInitScript. Keep real
// playback, timing and offline renders while silencing the speakers.
(() => {
  const play = HTMLMediaElement.prototype.play
  HTMLMediaElement.prototype.play = function () {
    this.muted = true
    return play.call(this)
  }

  if (!window.AudioContext) return
  const connect = AudioNode.prototype.connect
  const outputs = new WeakMap()
  AudioNode.prototype.connect = function (destination, ...ports) {
    const ctx = this.context
    if (!(ctx instanceof AudioContext) || destination !== ctx.destination)
      return connect.call(this, destination, ...ports)

    let mute = outputs.get(ctx)
    if (!mute) {
      mute = ctx.createGain()
      mute.gain.value = 0
      connect.call(mute, destination)
      outputs.set(ctx, mute)
    }
    connect.call(this, mute, ...ports)
    return destination
  }
})()
