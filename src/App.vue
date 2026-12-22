<script setup lang="ts">
import { computed } from 'vue'
import {
  NConfigProvider,
  NDialogProvider,
  NMessageProvider,
  darkTheme,
  zhCN,
  dateZhCN,
} from 'naive-ui'
import { useSettingsStore } from '@/stores/settings'
import { createThemeOverrides } from '@/theme'
import UpdateDialog from '@/components/UpdateDialog.vue'

const settingsStore = useSettingsStore()

const theme = computed(() => (settingsStore.isDark ? darkTheme : null))
const themeOverrides = computed(() =>
  createThemeOverrides(settingsStore.isDark, settingsStore.accentTokens),
)
</script>

<template>
  <div class="app-root">
  <NConfigProvider
    :theme="theme"
    :theme-overrides="themeOverrides"
    :locale="zhCN"
    :date-locale="dateZhCN"
  >
    <NMessageProvider :max="3" :duration="2500" :keep-alive-on-hover="false">
      <NDialogProvider>
        <router-view />
        <UpdateDialog />
      </NDialogProvider>
    </NMessageProvider>
  </NConfigProvider>
  </div>
</template>

<style scoped>
.app-root {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
</style>
