<script setup lang="ts">
defineProps<{
  text: string
}>()
</script>

<template>
  <div class="ws-empty">
    <svg class="ws-empty-art" viewBox="0 0 180 132" aria-hidden="true">
      <rect class="art-card" x="28" y="16" width="124" height="96" rx="14" />
      <rect class="art-bar" x="28" y="16" width="124" height="28" rx="14" />
      <rect class="art-bar" x="28" y="30" width="124" height="14" />
      <circle cx="46" cy="30" r="4" fill="#ff6b6b" />
      <circle cx="62" cy="30" r="4" fill="#f7c948" />
      <circle cx="78" cy="30" r="4" fill="#51cf66" />
      <path d="M44 56h72" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" />
      <path d="M44 72h52" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" opacity="0.62" />
      <path d="M44 88h28" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" opacity="0.35" />
      <circle class="art-badge" cx="132" cy="96" r="16" />
      <path
        d="M126 90.5 131 96l-5 5.5M134 101.5h7"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
    <p>{{ text }}</p>
  </div>
</template>

<style scoped>
.ws-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  text-align: center;
}

.ws-empty p {
  margin: 0;
  color: var(--xb-text-muted);
  font-size: 13px;
  line-height: 1.5;
}

.ws-empty-art {
  width: 168px;
  height: 124px;
  color: #9aa3b2;
}

.art-card,
.art-badge {
  fill: #f4f6f8;
  stroke: currentColor;
  stroke-width: 1.6;
}

.art-bar {
  fill: #eef1f4;
}

:global(html.dark) .ws-empty-art {
  color: #8b93a1;
}

:global(html.dark) .art-card,
:global(html.dark) .art-badge {
  fill: #1c1f26;
}

:global(html.dark) .art-bar {
  fill: #232833;
}
</style>
