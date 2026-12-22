<script setup lang="ts">
import { computed } from 'vue'
import mysqlLogo from '@/assets/logos/mysql.svg'
import redisLogo from '@/assets/logos/redis.svg'
import nginxLogo from '@/assets/logos/nginx.svg'

const props = defineProps<{ type: string }>()

const logos: Record<string, string> = {
  mysql: mysqlLogo,
  redis: redisLogo,
  nginx: nginxLogo,
}

const src = computed(() => logos[props.type] ?? logos.mysql)
</script>

<template>
  <img :src="src" :alt="type" class="software-logo" />
</template>

<style scoped>
.software-logo {
  width: 36px;
  height: 36px;
  padding: 6px;
  box-sizing: border-box;
  flex-shrink: 0;
  border-radius: 8px;
  background: #fff;
  border: 1px solid var(--xb-border-soft, #e5e7eb);
  object-fit: contain;
}
</style>
