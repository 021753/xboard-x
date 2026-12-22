<script setup lang="ts">
import { NIcon } from 'naive-ui'
import { ArrowForwardOutline, BulbOutline, CodeSlashOutline, CompassOutline } from '@vicons/ionicons5'
import AiSparklesIcon from './icons/AiSparklesIcon.vue'
import type { AiQuickPrompt } from './SqlAiChat.vue'

defineProps<{ page: string; prompts: AiQuickPrompt[] }>()
defineEmits<{ insert: [text: string] }>()
const icons = [BulbOutline, CodeSlashOutline, CompassOutline]
</script>

<template>
  <section class="welcome">
    <div class="mark"><NIcon size="30"><AiSparklesIcon /></NIcon></div>
    <h2>想从哪里开始？</h2>
    <p>当前页面 · {{ page }}</p>
    <div class="suggestions">
      <button v-for="(item, i) in prompts" :key="item.id" type="button"
        :title="item.text" @click="$emit('insert', item.text)">
        <NIcon size="17"><component :is="icons[i % icons.length]" /></NIcon>
        <span>{{ item.label }}</span>
        <NIcon size="15"><ArrowForwardOutline /></NIcon>
      </button>
    </div>
  </section>
</template>

<style scoped>
.welcome {
  width: min(100%, 330px);
  padding: 20px 0;
  color: var(--xb-text);
}
.mark {
  position: relative;
  display: grid;
  place-items: center;
  width: 54px;
  height: 54px;
  margin: 0 auto 18px;
  border-radius: 18px;
  color: var(--xb-on-primary);
  background: linear-gradient(145deg, var(--xb-primary-hover), var(--xb-primary));
  box-shadow: 0 0 0 7px var(--xb-primary-soft), 0 10px 32px var(--xb-primary-border);
}
h2 { font-size: 21px; line-height: 1.5; letter-spacing: .02em; }
p { margin-top: 5px; color: var(--xb-text-secondary); font-size: 13px; }
.suggestions { display: grid; gap: 9px; margin-top: 24px; }
button {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 13px 15px;
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface);
  color: var(--xb-primary);
  font: inherit;
  font-size: 13px;
  text-align: left;
  box-shadow: var(--xb-shadow-sm);
  cursor: pointer;
  transition: background .15s, border-color .15s;
}
button span { flex: 1; color: var(--xb-text); }
button > :last-child { color: var(--xb-text-muted); }
button:is(:hover, :focus-visible) {
  border-color: var(--xb-primary-border);
  background: var(--xb-primary-soft);
}
button:is(:hover, :focus-visible) > :last-child { color: var(--xb-primary); }
@container chat-list (max-height: 370px) {
  .welcome { padding: 6px 0; }
  .mark { width: 40px; height: 40px; border-radius: 13px; margin-bottom: 10px; }
  h2 { font-size: 18px; }
  .suggestions { margin-top: 14px; gap: 6px; }
  button { padding-block: 9px; }
}
</style>
