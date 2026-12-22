<script setup lang="ts">
import { computed } from 'vue'
import { NButton, NIcon } from 'naive-ui'
import { ArrowUpOutline, CodeSlashOutline, PulseOutline, TerminalOutline, LayersOutline, SearchOutline, SpeedometerOutline } from '@vicons/ionicons5'
import type { AiDomain } from '@/utils/aiSkills'

const props = defineProps<{ domain: AiDomain; selected: boolean; setupRequired?: boolean }>()
defineEmits<{ prompt: [text: string]; configure: [] }>()

const sql = { icon: CodeSlashOutline, title: '编写 SQL', detail: '把需求转成查询语句', text: '帮我写一条 SQL 查询，并解释关键条件。我的需求是：' }
const shell = { icon: TerminalOutline, title: '解释命令', detail: '了解参数和执行效果', text: '请逐段解释下面的命令，说明执行效果和注意事项：' }
const debug = { icon: PulseOutline, title: '排查报错', detail: '定位原因和解决方法', text: '请分析下面的报错，按可能性列出原因和验证步骤：' }
const ideas = computed(() => {
  if (!props.selected) return [sql, shell, debug]
  if (props.domain === 'ssh') return [
    { icon: SpeedometerOutline, title: '主机巡检', detail: '查看负载和资源占用', text: '请给我一份只读的主机巡检清单，包含 CPU、内存和磁盘，并说明如何判断异常。' },
    shell, debug,
  ]
  if (props.domain === 'redis') return [
    { icon: LayersOutline, title: '分析内存', detail: '了解内存占用和碎片', text: '如何用 Redis 的内存统计信息判断内存增长原因？' },
    { icon: SearchOutline, title: '检查过期时间', detail: '理解键的 TTL 状态', text: '如何检查 Redis 键的过期时间？请解释 TTL 可能的返回值。' },
    debug,
  ]
  return [sql,
    { icon: SpeedometerOutline, title: '优化查询', detail: '分析执行计划和索引', text: '帮我分析这条 SQL 的执行计划和索引使用情况，给出优化建议：' },
    debug,
  ]
})
</script>

<template>
  <section class="intro">
    <svg viewBox="0 0 240 106" stroke="currentColor" stroke-width="1.7" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <circle cx="120" cy="53" r="51" fill="var(--xb-primary-soft)" stroke="none"/>
      <ellipse cx="120" cy="54" rx="102" ry="31" transform="rotate(-10 120 54)" stroke-dasharray="3 6" opacity=".35"/>
      <g fill="var(--xb-surface)">
        <g transform="translate(33 55) rotate(-10 16 14)">
          <rect width="32" height="27" rx="7"/><path d="m8 9 5 5-5 4m9 0h6"/>
        </g>
        <g transform="translate(181 20) rotate(10 12 13)">
          <path d="M0 5v17a12 5 0 0 0 24 0V5"/><ellipse cx="12" cy="5" rx="12" ry="5"/><path d="M0 13a12 5 0 0 0 24 0"/>
        </g>
      </g>
      <path d="M103 23h34q17 0 17 17v21q0 17-17 17h-21L99 89V78q-13-2-13-17V40q0-17 17-17Z" fill="currentColor"/>
      <path d="M125 32 106 54h13l-5 16 20-23h-13Z" stroke="var(--xb-surface)" stroke-width="2.4"/>
      <path d="M160 9q1 10 10 11-9 1-10 11-1-10-10-11 9-1 10-11Z" fill="var(--xb-surface)" stroke-width="2"/>
      <path d="M73 25v8m-4-4h8m101 43v8m-4-4h8"/>
    </svg>
    <h1>Xboard 智能助手</h1>
    <template v-if="setupRequired">
      <p>在设置中配置 AI 服务，即可在这里提问和分析数据。</p>
      <NButton type="primary" @click="$emit('configure')">配置 AI 服务</NButton>
    </template>
    <template v-else>
      <p>{{ selected ? '已选择连接，可以围绕当前环境提问' : '直接提问，或从左侧选择连接，让回答更贴合你的环境' }}</p>
      <div class="ideas">
        <button v-for="item in ideas" :key="item.title" type="button" :title="item.text" @click="$emit('prompt', item.text)">
          <NIcon class="symbol" :size="17"><component :is="item.icon" /></NIcon>
          <strong>{{ item.title }}</strong>
          <span>{{ item.detail }}</span>
          <NIcon class="arrow" :size="15"><ArrowUpOutline /></NIcon>
        </button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.intro { width: min(100%, 634px); margin: auto; padding: 16px 0; container-type: inline-size; text-align: center; }
.intro > svg { width: 210px; max-width: 75%; color: var(--xb-primary); }
h1 { font-size: 23px; font-weight: 650; margin: 10px 0 4px; color: var(--xb-text); letter-spacing: -.5px; }
p { margin: 0 auto 26px; font-size: 13px; color: var(--xb-text-secondary); }
.ideas { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
.ideas button {
  display: grid;
  grid-template-columns: 32px 1fr auto;
  align-items: center;
  gap: 5px 10px;
  padding: 16px;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  border-radius: 13px;
  color: var(--xb-text);
  cursor: pointer;
  text-align: left;
  box-shadow: 0 3px 10px #162b2106;
  transition: border-color .16s, box-shadow .16s;
}
.ideas button:hover, .ideas button:focus-visible {
  border-color: var(--xb-primary);
  box-shadow: 0 4px 16px var(--xb-primary-soft);
}
.symbol { display: grid; place-items: center; width: 32px; height: 32px; border-radius: 9px; color: var(--xb-primary); background: var(--xb-primary-soft); }
button:nth-child(2) .symbol { color: #8181ef; background: #8483ef1a; }
button:nth-child(3) .symbol { color: #d58a22; background: #f6a6321a; }
.arrow { grid-area: 1 / 3; transform: rotate(45deg); color: var(--xb-text-muted); }
button:hover .arrow { color: var(--xb-primary); }
strong { font-size: 14px; font-weight: 600; }
.ideas span { grid-column: 1 / -1; font-size: 12px; color: var(--xb-text-secondary); }
@container (max-width: 540px) {
  .ideas { grid-template-columns: 1fr; gap: 6px; }
  .ideas button { padding: 6px 12px; grid-template-columns: 32px auto 1fr auto; }
  .ideas span { grid-column: 3; }
  .arrow { grid-column: 4; }
}
@container (max-width: 320px) { .ideas span { display: none; } }
@media (max-height: 600px) { .intro > svg { width: 135px; } p { margin-bottom: 12px; } }
</style>
