<script setup lang="ts">
defineProps<{ title: string; error?: string; busy?: boolean }>()
defineEmits<{ close: []; submit: [] }>()
</script>

<template>
  <div class="adm-mask" @click.self="$emit('close')">
    <form class="adm-dialog" @submit.prevent="$emit('submit')">
      <header>
        <h3>{{ title }}</h3>
        <button type="button" class="adm-icon-btn" @click="$emit('close')">关闭</button>
      </header>
      <div class="adm-dialog-body">
        <slot />
        <p v-if="error" class="adm-error">{{ error }}</p>
      </div>
      <footer>
        <button type="button" class="adm-btn" @click="$emit('close')">取消</button>
        <button class="adm-btn dark" :disabled="busy">{{ busy ? '保存中…' : '保存' }}</button>
      </footer>
    </form>
  </div>
</template>
