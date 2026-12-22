<script setup lang="ts">
import { computed } from 'vue'
import type { CloudVendor, DbEngine } from '@/utils/connectionKinds'
import mysql from '@/assets/db-icons/marks/mysql.svg'
import postgres from '@/assets/db-icons/marks/postgres.svg'
import sqlserver from '@/assets/db-icons/marks/sqlserver.svg'
import oracle from '@/assets/db-icons/marks/oracle.svg'
import sqlite from '@/assets/db-icons/marks/sqlite.svg'
import mariadb from '@/assets/db-icons/marks/mariadb.svg'
import mongodb from '@/assets/db-icons/marks/mongodb.svg'
import redis from '@/assets/db-icons/marks/redis-stack.svg'
import oceanbase from '@/assets/db-icons/oceanbase.svg'

const icons: Record<string, string> = {
  mysql,
  postgres,
  sqlserver,
  oracle,
  sqlite,
  mariadb,
  mongodb,
  redis,
  oceanbase,
}

const props = withDefaults(
  defineProps<{
    engine: DbEngine
    vendor?: CloudVendor
    size?: number
  }>(),
  { size: 40 },
)

const src = computed(() => {
  if (props.vendor === 'oceanbase') return icons.oceanbase
  return icons[props.engine] ?? icons.mysql
})

const tileStyle = computed(() => ({
  width: `${props.size}px`,
  height: `${props.size}px`,
  '--mark': `url("${src.value}")`,
}))
</script>

<template>
  <span class="db-ico" :class="engine" :style="tileStyle">
    <span class="mark" />
  </span>
</template>

<style scoped>
.db-ico {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  border-radius: 22%;
  overflow: hidden;
}
.mark {
  width: 68%;
  height: 68%;
  background: #fff;
  -webkit-mask: var(--mark) center / contain no-repeat;
  mask: var(--mark) center / contain no-repeat;
}
.mysql { background: #28d43b; }
.postgres { background: #3b78e8; }
.sqlserver { background: #ffb000; }
.oracle { background: #ff3347; }
.sqlite { background: #20c4c8; }
.mariadb { background: #b08968; }
.mongodb { background: #d4893a; }
.redis { background: #f26d7d; }
.redis .mark { width: 62%; height: 62%; }
</style>
