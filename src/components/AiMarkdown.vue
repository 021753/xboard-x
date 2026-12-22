<script setup lang="ts">
import { computed } from 'vue'
import { open } from '@tauri-apps/plugin-shell'
import { parseAiMarkdown, type MdPart } from '@/utils/aiMarkdown'

const props = defineProps<{ source: string }>()
const blocks = computed(() => parseAiMarkdown(props.source || ''))

function keyOf(part: MdPart, i: number) {
  return `${part.type}-${i}-${part.text.slice(0, 12)}`
}

async function openLink(href: string) {
  const url = href.trim()
  if (!/^https?:\/\//i.test(url)) return
  try {
    await open(url)
  } catch {
    window.open(url, '_blank', 'noopener')
  }
}
</script>

<template>
  <div class="ai-md">
    <template v-for="(block, bi) in blocks" :key="bi">
      <component
        :is="block.level === 1 ? 'h1' : block.level === 2 ? 'h2' : 'h3'"
        v-if="block.type === 'h'"
        class="md-h"
      >
        <template v-for="(part, pi) in block.parts" :key="keyOf(part, pi)">
          <strong v-if="part.type === 'strong'">{{ part.text }}</strong>
          <em v-else-if="part.type === 'em'">{{ part.text }}</em>
          <code v-else-if="part.type === 'code'">{{ part.text }}</code>
          <a v-else-if="part.type === 'link'" class="md-link" href="#" @click.prevent="openLink(part.href)">{{ part.text }}</a>
          <template v-else>{{ part.text }}</template>
        </template>
      </component>
      <p v-else-if="block.type === 'p'">
        <template v-for="(part, pi) in block.parts" :key="keyOf(part, pi)">
          <strong v-if="part.type === 'strong'">{{ part.text }}</strong>
          <em v-else-if="part.type === 'em'">{{ part.text }}</em>
          <code v-else-if="part.type === 'code'">{{ part.text }}</code>
          <a v-else-if="part.type === 'link'" class="md-link" href="#" @click.prevent="openLink(part.href)">{{ part.text }}</a>
          <template v-else>{{ part.text }}</template>
        </template>
      </p>
      <ul v-else-if="block.type === 'list'" class="md-list">
        <li v-for="(item, ii) in block.items" :key="ii">
          <template v-for="(part, pi) in item" :key="keyOf(part, pi)">
            <strong v-if="part.type === 'strong'">{{ part.text }}</strong>
            <em v-else-if="part.type === 'em'">{{ part.text }}</em>
            <code v-else-if="part.type === 'code'">{{ part.text }}</code>
            <a v-else-if="part.type === 'link'" class="md-link" href="#" @click.prevent="openLink(part.href)">{{ part.text }}</a>
            <template v-else>{{ part.text }}</template>
          </template>
        </li>
      </ul>
      <ol v-else-if="block.type === 'ol'" class="md-list md-ol">
        <li v-for="(item, ii) in block.items" :key="ii">
          <template v-for="(part, pi) in item" :key="keyOf(part, pi)">
            <strong v-if="part.type === 'strong'">{{ part.text }}</strong>
            <em v-else-if="part.type === 'em'">{{ part.text }}</em>
            <code v-else-if="part.type === 'code'">{{ part.text }}</code>
            <a v-else-if="part.type === 'link'" class="md-link" href="#" @click.prevent="openLink(part.href)">{{ part.text }}</a>
            <template v-else>{{ part.text }}</template>
          </template>
        </li>
      </ol>
      <div v-else-if="block.type === 'code'" class="md-code">
        <div v-if="block.lang" class="md-code-lang">{{ block.lang }}</div>
        <pre>{{ block.text }}</pre>
      </div>
      <table v-else-if="block.type === 'table'" class="md-table">
        <thead>
          <tr>
            <th v-for="(cell, ci) in block.headers" :key="ci">
              <template v-for="(part, pi) in cell" :key="keyOf(part, pi)">
                <strong v-if="part.type === 'strong'">{{ part.text }}</strong>
                <code v-else-if="part.type === 'code'">{{ part.text }}</code>
                <a v-else-if="part.type === 'link'" class="md-link" href="#" @click.prevent="openLink(part.href)">{{ part.text }}</a>
                <template v-else>{{ part.text }}</template>
              </template>
            </th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, ri) in block.rows" :key="ri">
            <td v-for="(cell, ci) in row" :key="ci">
              <template v-for="(part, pi) in cell" :key="keyOf(part, pi)">
                <strong v-if="part.type === 'strong'">{{ part.text }}</strong>
                <code v-else-if="part.type === 'code'">{{ part.text }}</code>
                <a v-else-if="part.type === 'link'" class="md-link" href="#" @click.prevent="openLink(part.href)">{{ part.text }}</a>
                <template v-else>{{ part.text }}</template>
              </template>
            </td>
          </tr>
        </tbody>
      </table>
    </template>
  </div>
</template>

<style scoped>
.ai-md {
  font-size: 13px;
  line-height: 1.75;
  color: var(--xb-text);
}

.md-h {
  margin: 12px 0 8px;
  font-weight: 650;
  color: var(--xb-text);
  line-height: 1.4;
}

.md-h:first-child {
  margin-top: 0;
}

h1.md-h {
  font-size: 16px;
}

h2.md-h {
  font-size: 15px;
}

h3.md-h {
  font-size: 13px;
}

.ai-md p {
  margin: 0 0 10px;
  white-space: pre-wrap;
}

.ai-md p:last-child {
  margin-bottom: 0;
}

.ai-md strong {
  font-weight: 650;
}

.ai-md code {
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--xb-surface-inset, rgba(0, 0, 0, 0.06));
}

.md-list {
  margin: 4px 0 12px;
  padding-left: 1.3em;
}

.md-list li {
  margin: 6px 0;
  white-space: pre-wrap;
}

.md-ol {
  list-style: none;
  padding: 0;
  counter-reset: md-ol;
}

.md-ol li {
  counter-increment: md-ol;
  position: relative;
  margin: 8px 0;
  padding: 10px 12px 10px 40px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface-inset, rgba(0, 0, 0, 0.03));
  line-height: 1.65;
}

.md-ol li::before {
  content: counter(md-ol);
  position: absolute;
  left: 12px;
  top: 10px;
  width: 20px;
  height: 20px;
  border-radius: 6px;
  background: var(--xb-primary-soft, rgba(0, 0, 0, 0.06));
  color: var(--xb-text-secondary);
  font-size: 11px;
  font-weight: 700;
  display: flex;
  align-items: center;
  justify-content: center;
}

.md-code {
  margin: 8px 0 12px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  overflow: hidden;
  background: var(--xb-surface-inset, #f6f7f9);
}

.md-code-lang {
  padding: 6px 12px 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--xb-text-muted);
  text-transform: lowercase;
}

.md-code pre {
  margin: 0;
  padding: 8px 12px 10px;
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-word;
}

.md-table {
  width: 100%;
  border-collapse: collapse;
  margin: 0 0 12px;
  font-size: 13px;
  border: 1px solid var(--xb-border);
}

.md-table th,
.md-table td {
  padding: 8px 12px;
  border: 1px solid var(--xb-border);
  text-align: left;
  vertical-align: top;
}

.md-table th {
  background: var(--xb-surface-inset, #fafafa);
  color: var(--xb-text-secondary);
  font-weight: 600;
}

.md-link {
  color: #2563eb;
  text-decoration: underline;
  text-underline-offset: 2px;
  cursor: pointer;
  word-break: break-all;
}

.md-link:hover {
  color: #1d4ed8;
}
</style>
