<script setup lang="ts">
defineProps<{ name: string }>()
</script>

<template>
  <svg class="adm-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <template v-if="name === 'overview'">
      <rect x="3.5" y="3.5" width="7" height="7" rx="1.6" />
      <rect x="13.5" y="3.5" width="7" height="7" rx="1.6" />
      <rect x="3.5" y="13.5" width="7" height="7" rx="1.6" />
      <rect x="13.5" y="13.5" width="7" height="7" rx="1.6" />
    </template>
    <template v-else-if="name === 'users'">
      <circle cx="9" cy="8" r="3.2" />
      <path d="M3.8 19.2c.6-3.1 2.8-4.7 5.2-4.7s4.6 1.6 5.2 4.7" />
      <circle cx="16.4" cy="8.6" r="2.4" />
      <path d="M15.2 14.8c2.1.2 3.8 1.6 4.4 4.4" />
    </template>
    <template v-else-if="name === 'connections'">
      <path d="M9.2 14.8 7.4 16.6a3.2 3.2 0 0 1-4.5-4.5l3.3-3.3a3.2 3.2 0 0 1 4.5 0" />
      <path d="M14.8 9.2 16.6 7.4a3.2 3.2 0 0 1 4.5 4.5l-3.3 3.3a3.2 3.2 0 0 1-4.5 0" />
      <path d="M9.5 14.5 14.5 9.5" />
    </template>
    <template v-else-if="name === 'plans'">
      <rect x="4" y="5" width="16" height="5.5" rx="1.4" />
      <rect x="4" y="13.5" width="16" height="5.5" rx="1.4" />
      <path d="M8 7.8h8M8 16.2h5" />
    </template>
    <template v-else-if="name === 'orders'">
      <path d="M7 5h10a1.5 1.5 0 0 1 1.5 1.5v12L12 16.2 5.5 18.5v-12A1.5 1.5 0 0 1 7 5Z" />
      <path d="M9 9h6M9 12h4" />
    </template>
    <template v-else-if="name === 'ads'">
      <path d="M4 10.5v3c0 .8.7 1.5 1.5 1.5H8l5.2 3.2a.8.8 0 0 0 1.2-.7V7a.8.8 0 0 0-1.2-.7L8 9.5H5.5A1.5 1.5 0 0 0 4 10.5Z" />
      <path d="M18.2 9.2a3.4 3.4 0 0 1 0 5.6" />
      <path d="M20.2 7.4a6 6 0 0 1 0 9.2" />
    </template>
    <template v-else-if="name === 'visits'">
      <path d="M4 19V5" />
      <path d="M4 19h16" />
      <path d="M7.5 14.5 11 10l3 3 4.5-6" />
    </template>
    <template v-else-if="name === 'downloads'">
      <path d="M12 4v10" />
      <path d="M8 10.5 12 14.5 16 10.5" />
      <path d="M5 19h14" />
    </template>
    <template v-else-if="name === 'releases'">
      <path d="M12 3.5 19.5 8v8L12 20.5 4.5 16V8L12 3.5Z" />
      <path d="M12 12 19.5 8" />
      <path d="M12 12v8.5" />
      <path d="M12 12 4.5 8" />
    </template>
    <template v-else-if="name === 'clicks'">
      <path d="M11 4.5 5.5 19h3.2l1.1-3.2h4.4L15.3 19H18.6L13 4.5h-2Z" />
      <path d="M10.6 13.2h2.8" />
    </template>
    <template v-else-if="name === 'logout'">
      <path d="M10 19H6.5A1.5 1.5 0 0 1 5 17.5v-11A1.5 1.5 0 0 1 6.5 5H10" />
      <path d="M10 12h9" />
      <path d="M16 8.5 19.5 12 16 15.5" />
    </template>
  </svg>
</template>
