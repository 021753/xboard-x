<script setup lang="ts">
import { NIcon } from 'naive-ui'
import { TerminalOutline, CubeOutline, GlobeOutline, ShieldCheckmarkOutline, PulseOutline, GitNetworkOutline } from '@vicons/ionicons5'

const icons = {
  server: TerminalOutline,
  docker: CubeOutline,
  sites: GlobeOutline,
  ssl: ShieldCheckmarkOutline,
  monitor: PulseOutline,
  tunnel: GitNetworkOutline,
}
defineProps<{ kind: keyof typeof icons; title: string; description: string }>()
</script>

<template>
  <div class="ops-empty">
    <div class="illustration" aria-hidden="true">
      <svg viewBox="0 0 180 90" fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.5">
        <path d="M18 45h15l10-10h26m42 21h26l10-11h15" opacity=".4" />
        <path d="M36 61h26m56-32h26" stroke-dasharray="2 5" opacity=".6" />
        <circle cx="16" cy="45" r="3" /><circle cx="164" cy="45" r="3" />
        <rect x="57" y="12" width="66" height="66" rx="20" opacity=".14" />
      </svg>
      <NIcon size="30"><component :is="icons[kind]" /></NIcon>
    </div>
    <strong>{{ title }}</strong>
    <p>{{ description }}</p>
    <slot />
  </div>
</template>

<style scoped>
.ops-empty {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  justify-content: center;
  align-items: center;
  padding: 24px 12px;
  text-align: center;
  gap: 8px;
  color: var(--xb-text);
}
.illustration {
  color: var(--xb-primary);
  width: 180px;
  height: 90px;
  display: grid;
  place-items: center;
  background: radial-gradient(var(--xb-border) .8px, transparent 1px) center / 9px 9px;
}
.illustration > * { grid-area: 1 / 1; }
.illustration svg { width: 100%; }
.illustration > .n-icon {
  padding: 12px;
  width: 54px;
  height: 54px;
  background: var(--xb-surface);
  box-shadow: inset 0 0 0 27px var(--xb-primary-soft);
  border-radius: 15px;
}
.ops-empty strong { font-size: 16px; font-weight: 600; }
.ops-empty p { margin: 0 0 8px; font-size: 13px; color: var(--xb-text-secondary); }
</style>
