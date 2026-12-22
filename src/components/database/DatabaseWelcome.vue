<script setup lang="ts">
import { NButton, NIcon } from 'naive-ui'
import { AddOutline, ArrowForwardOutline, CreateOutline } from '@vicons/ionicons5'
import DbEngineIcon from '@/components/DbEngineIcon.vue'
import type { SidebarConn } from '@/components/DatabaseTreeSidebar.vue'

defineProps<{ profile?: SidebarConn; connecting: boolean; connected: boolean }>()
const emit = defineEmits<{ connect: [id: string]; edit: [id: string]; create: [] }>()
</script>

<template>
  <section class="welcome" aria-label="数据库工作台">
    <div class="start">
      <svg class="database" viewBox="0 0 240 112" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
        <circle cx="120" cy="56" r="54" fill="var(--xb-primary-soft)" stroke="none" />
        <g opacity=".45">
          <path d="M21 42h33l14 14h29m-52 22h20l12-12h20m44-19h23l14-14h21m-58 28h77" />
          <circle cx="18" cy="42" r="3"/><circle cx="42" cy="78" r="3"/>
          <circle cx="202" cy="33" r="3"/><circle cx="221" cy="61" r="3"/>
        </g>
        <g fill="var(--xb-surface)" stroke-width="2">
          <path d="M88 33v46a32 11 0 0 0 64 0V33"/>
          <ellipse cx="120" cy="33" rx="32" ry="11" fill="var(--xb-primary-soft)"/>
          <path d="M88 55a32 11 0 0 0 64 0"/>
          <path d="M97 50l4 1m-4 21 4 1" stroke-width="3"/>
          <rect x="133" y="66" width="43" height="32" rx="9"/>
          <path d="m147 78-5 4 5 4m15-8 5 4-5 4m-5-11-5 14"/>
        </g>
      </svg>
      <h2>数据库工作台</h2>
      <p>{{ profile ? '选择左侧连接，开始浏览和管理数据' : '新建连接，开始浏览数据和编写查询' }}</p>
      <div v-if="profile" class="profile">
        <DbEngineIcon :engine="profile.engine" :size="32" />
        <div class="details">
          <strong :title="profile.name">{{ profile.name }}</strong>
          <span :title="profile.host">{{ profile.engine === 'sqlite' ? profile.host || '本地文件' : profile.host + ':' + profile.port }}</span>
        </div>
        <NButton type="primary" :loading="connecting" :disabled="connected || connecting" @click="emit('connect', profile.id)">
          {{ connecting ? '连接中' : connected ? '已连接' : '连接' }}
          <NIcon v-if="!connecting && !connected" style="margin-left: 6px"><ArrowForwardOutline /></NIcon>
        </NButton>
      </div>
      <div class="actions">
        <NButton v-if="profile" quaternary size="small" :disabled="connecting" @click="emit('edit', profile.id)">
          <template #icon><NIcon><CreateOutline /></NIcon></template>编辑连接
        </NButton>
        <NButton :quaternary="!!profile" :type="profile ? 'default' : 'primary'" :size="profile ? 'small' : 'medium'" :disabled="connecting" @click="emit('create')">
          <template #icon><NIcon><AddOutline /></NIcon></template>新建连接
        </NButton>
      </div>
    </div>
  </section>
</template>

<style scoped>
.welcome {
  display: flex;
  flex: 1;
  min-width: 0;
  overflow: auto;
  padding: 24px;
  background: radial-gradient(ellipse at 50% 45%, var(--xb-primary-soft), transparent 67%);
}
.start { width: min(100%, 382px); margin: auto; text-align: center; color: var(--xb-text); }
.database { width: 224px; max-width: 90%; color: var(--xb-primary); }
h2 { font-size: 21px; font-weight: 650; margin: 12px 0 4px; }
p { font-size: 13px; color: var(--xb-text-secondary); margin: 0 0 24px; }
.profile {
  display: flex;
  align-items: center;
  gap: 12px;
  text-align: left;
  background: var(--xb-surface);
  padding: 16px 18px;
  border: 1px solid var(--xb-border);
  border-radius: 14px;
  box-shadow: 0 2px 4px #10291e06, 0 10px 28px #10291e09;
}
.details { flex: 1; min-width: 0; }
.details > * { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.details span { color: var(--xb-text-secondary); font: 12px/1.6 ui-monospace, monospace; }
.actions { display: flex; justify-content: center; gap: 10px; margin-top: 14px; }
</style>
