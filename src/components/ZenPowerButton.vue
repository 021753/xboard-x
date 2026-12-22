<script setup lang="ts">
import { computed } from 'vue'
import { PowerOutline } from '@vicons/ionicons5'
import { NIcon } from 'naive-ui'

const props = defineProps<{
  running?: boolean
  loading?: boolean
  label: string
  port: number
}>()

const emit = defineEmits<{ toggle: [] }>()

const statusText = computed(() =>
  props.running ? '\u8FD0\u884C\u4E2D \u00B7 \u70B9\u51FB\u505C\u6B62' : '\u95EA\u7535\u8FDE\u63A5 \u00B7 \u4E00\u952E\u542F\u52A8',
)
</script>

<template>
  <div class="zen-container">
    <div class="zen-rings">
      <div class="ring ring-1" />
      <div class="ring ring-2" />
      <div class="ring ring-3" />
    </div>
    <button
      class="power-btn"
      :class="{ running, loading }"
      :disabled="loading"
      @click="emit('toggle')"
    >
      <div class="power-glow" />
      <NIcon size="48">
        <PowerOutline />
      </NIcon>
    </button>
    <p class="zen-label">{{ label }}</p>
    <p class="zen-status">{{ statusText }}</p>
    <div class="port-tag">
      <span class="port-dot" :class="{ active: running }" />
      {{ '\u672C\u5730\u7AEF\u53E3' }} {{ port }}
    </div>
  </div>
</template>

<style scoped>
.zen-container {
  display: flex;
  flex-direction: column;
  align-items: center;
  position: relative;
  padding: clamp(8px, 2vh, 24px) 0;
  max-height: 100%;
  transform: scale(min(1, calc((100vh - var(--xb-topbar-height) - 200px) / 380)));
  transform-origin: center center;
}

.zen-rings {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: min(260px, 46vmin);
  height: min(260px, 46vmin);
  pointer-events: none;
}

.ring {
  position: absolute;
  border-radius: 50%;
  border: 1px dashed rgba(0, 0, 0, 0.12);
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
}

html.dark .ring {
  border-color: rgba(255, 255, 255, 0.14);
}

.ring-1 { width: 72%; height: 72%; }
.ring-2 { width: 86%; height: 86%; }
.ring-3 { width: 100%; height: 100%; }

.power-btn {
  width: clamp(108px, 16vmin, 136px);
  height: clamp(108px, 16vmin, 136px);
  border-radius: 50%;
  border: none;
  cursor: pointer;
  position: relative;
  z-index: 2;
  background: #111111;
  color: #ffffff;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.3s ease;
  box-shadow: 0 8px 28px rgba(0, 0, 0, 0.22);
  flex-shrink: 0;
}

.power-btn:hover:not(:disabled) {
  transform: scale(1.05);
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.28);
}

.power-btn.running {
  background: linear-gradient(135deg, #059669, #34d399);
  color: #ffffff;
  box-shadow: 0 8px 32px rgba(5, 150, 105, 0.4);
}

html.dark .power-btn:not(.running) {
  background: #f5f5f5;
  color: #111111;
  box-shadow: 0 8px 28px rgba(0, 0, 0, 0.45);
}

.power-btn.loading {
  opacity: 0.7;
  cursor: wait;
}

.power-glow {
  position: absolute;
  inset: -10px;
  border-radius: 50%;
  background: radial-gradient(circle, rgba(0, 0, 0, 0.18), transparent 70%);
  animation: pulse 2s ease-in-out infinite;
}

.power-btn.running .power-glow {
  background: radial-gradient(circle, rgba(5, 150, 105, 0.3), transparent 70%);
}

@keyframes pulse {
  0%, 100% { transform: scale(1); opacity: 0.6; }
  50% { transform: scale(1.1); opacity: 1; }
}

.zen-label {
  margin-top: clamp(16px, 3vh, 28px);
  font-size: 15px;
  color: var(--xb-text-secondary);
  font-weight: 500;
}

.zen-status {
  margin-top: 6px;
  font-size: 13px;
  color: var(--xb-text-muted);
}

.port-tag {
  margin-top: clamp(12px, 2vh, 20px);
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 15px;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  border-radius: 20px;
  font-size: 12px;
  color: var(--xb-text-secondary);
  box-shadow: var(--xb-shadow-sm);
}

.port-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #d1d5db;
}

.port-dot.active {
  background: #10b981;
  box-shadow: 0 0 6px rgba(16, 185, 129, 0.6);
}
</style>
