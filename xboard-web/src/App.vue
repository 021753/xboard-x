<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import zhCN from 'ant-design-vue/es/locale/zh_CN'
import SiteHeader from './components/SiteHeader.vue'
import SiteFooter from './components/SiteFooter.vue'

const route = useRoute()
const admin = computed(() => route.path.startsWith('/admin'))

const adminTheme = {
  token: {
    colorPrimary: '#111827',
    colorPrimaryBg: '#f3f4f6',
    colorPrimaryBgHover: '#e5e7eb',
    colorPrimaryBorder: '#d1d5db',
    colorPrimaryBorderHover: '#9ca3af',
    colorPrimaryHover: '#374151',
    colorPrimaryActive: '#000000',
    colorInfo: '#111827',
    colorLink: '#111827',
    colorLinkHover: '#374151',
    colorLinkActive: '#000000',
    controlOutline: 'rgba(17, 24, 39, 0.08)',
    controlOutlineWidth: 2,
    borderRadius: 8,
    fontFamily:
      "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'PingFang SC', 'Hiragino Sans GB', 'Microsoft YaHei', sans-serif",
  },
  components: {
    Menu: {
      colorItemBgSelected: '#f3f4f6',
      colorItemTextSelected: '#111827',
      colorItemBgHover: '#f9fafb',
      colorItemTextHover: '#111827',
      colorActiveBarWidth: 0,
    },
    Button: {
      primaryShadow: 'none',
    },
  },
}
</script>

<template>
  <a-config-provider v-if="admin" :locale="zhCN" :theme="adminTheme">
    <div class="admin-root">
      <router-view />
    </div>
  </a-config-provider>
  <div v-else class="page-shell grid-bg">
    <SiteHeader />
    <router-view />
    <SiteFooter />
  </div>
</template>
