<script setup lang="ts">
import { onActivated, onDeactivated, onMounted, onUnmounted, ref } from 'vue'

const canvasRef = ref<HTMLCanvasElement | null>(null)
let frameId = 0
let observer: ResizeObserver | null = null
let drawFn: (() => void) | null = null
let paused = false

function stopLoop() {
  paused = true
  if (frameId) {
    cancelAnimationFrame(frameId)
    frameId = 0
  }
}

function startLoop() {
  if (!drawFn) return
  paused = false
  if (!frameId) {
    frameId = requestAnimationFrame(drawFn)
  }
}

onMounted(() => {
  const canvas = canvasRef.value
  if (!canvas) return
  const ctx = canvas.getContext('2d')
  if (!ctx) return

  const chars =
    'ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜﾝ0123456789ABCDEF<>{}[]|/\\'
  const fontSize = 14
  const speed = 0.35
  let columns = 0
  let drops: number[] = []

  const resize = () => {
    const parent = canvas.parentElement
    if (!parent) return
    canvas.width = parent.clientWidth
    canvas.height = parent.clientHeight
    columns = Math.max(1, Math.floor(canvas.width / fontSize))
    drops = Array.from({ length: columns }, () => Math.random() * -80)
  }

  const draw = () => {
    if (paused) {
      frameId = 0
      return
    }
    ctx.fillStyle = 'rgba(0, 0, 0, 0.08)'
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    ctx.font = `${fontSize}px 'Cascadia Code', Consolas, monospace`

    for (let i = 0; i < drops.length; i++) {
      const char = chars[Math.floor(Math.random() * chars.length)]
      const x = i * fontSize
      const y = drops[i] * fontSize
      const head = Math.random() > 0.985
      ctx.fillStyle = head ? 'rgba(220, 255, 220, 1)' : `rgba(0, 255, 80, ${0.45 + Math.random() * 0.5})`
      ctx.fillText(char, x, y)
      if (y > canvas.height && Math.random() > 0.975) drops[i] = 0
      drops[i] += speed
    }
    frameId = requestAnimationFrame(draw)
  }

  drawFn = draw
  observer = new ResizeObserver(resize)
  if (canvas.parentElement) observer.observe(canvas.parentElement)
  resize()
  startLoop()
})

onActivated(() => {
  startLoop()
})

onDeactivated(() => {
  stopLoop()
})

onUnmounted(() => {
  stopLoop()
  drawFn = null
  observer?.disconnect()
})
</script>

<template>
  <canvas ref="canvasRef" class="matrix-canvas" aria-hidden="true" />
</template>

<style scoped>
.matrix-canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 0;
}
</style>
