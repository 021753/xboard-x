<script setup lang="ts">
defineProps<{ response?: boolean }>()
</script>

<template>
  <svg class="network-art" viewBox="0 0 160 88" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <g opacity=".24" stroke-dasharray="2 5">
      <path d="M15 44h130M80 4v80M35 12l90 64M35 76l90-64" />
    </g>
    <circle cx="80" cy="44" r="38" fill="currentColor" opacity=".05" />
    <g v-if="response">
      <rect x="48" y="20" width="64" height="48" rx="7" />
      <path d="M48 32h64M55 26h1m4 0h1m4 0h1M73 41q-5 0-5 5 0 4-4 4 4 0 4 4 0 5 5 5M87 41q5 0 5 5 0 4 4 4-4 0-4 4 0 5-5 5" />
      <path d="M78 51h4" stroke-width="3" />
    </g>
    <g v-else>
      <circle cx="80" cy="44" r="30" />
      <circle cx="80" cy="44" r="19" opacity=".38" />
      <path d="M80 44V14a30 30 0 0 1 22 10Z" fill="currentColor" opacity=".14" />
      <path d="M80 44l22-20" />
      <g fill="currentColor">
        <circle cx="80" cy="44" r="3" /><circle cx="68" cy="57" r="2" /><circle cx="94" cy="29" r="2" />
      </g>
    </g>
    <path d="M25 26h6m-3-3v6m99 31h6m-3-3v6" opacity=".65" />
  </svg>
</template>

<style scoped>
.network-art {
  width: 148px;
  color: var(--xb-primary);
  background: radial-gradient(var(--xb-border) .8px, transparent 1px) center / 9px 9px;
  margin-bottom: 4px;
}
</style>
