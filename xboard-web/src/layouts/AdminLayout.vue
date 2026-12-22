<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  ApiOutlined,
  CloudDownloadOutlined,
  CrownOutlined,
  DashboardOutlined,
  GlobalOutlined,
  LineChartOutlined,
  LogoutOutlined,
  MenuFoldOutlined,
  MenuUnfoldOutlined,
  MessageOutlined,
  NotificationOutlined,
  RocketOutlined,
  ShoppingCartOutlined,
  TeamOutlined,
  UserOutlined,
} from '@ant-design/icons-vue'
import { message } from 'ant-design-vue'
import LogoMark from '../components/LogoMark.vue'
import { api, setToken } from '../admin/api'
import type { AdminUser } from '../admin/types'

const route = useRoute()
const router = useRouter()
const collapsed = ref(false)
const me = ref<AdminUser | null>(null)

const navItems = [
  { key: '/admin', label: '概览', icon: DashboardOutlined, exact: true },
  { key: '/admin/users', label: '用户管理', icon: TeamOutlined },
  { key: '/admin/connections', label: '连接管理', icon: ApiOutlined },
  { key: '/admin/plans', label: '套餐管理', icon: CrownOutlined },
  { key: '/admin/orders', label: '订单管理', icon: ShoppingCartOutlined },
  { key: '/admin/feedback', label: '问题反馈', icon: MessageOutlined },
  { key: '/admin/ads', label: '广告管理', icon: NotificationOutlined },
  { key: '/admin/community', label: '交流群管理', icon: TeamOutlined },
  { key: '/admin/visits', label: '访问统计', icon: LineChartOutlined },
  { key: '/admin/downloads', label: '下载统计', icon: CloudDownloadOutlined },
  { key: '/admin/releases', label: '版本管理', icon: RocketOutlined },
  { key: '/admin/tunnel-domains', label: '穿透域名', icon: GlobalOutlined },
]

const selectedKey = computed(() => {
  const found = navItems.find((item) => (item.exact ? route.path === item.key : route.path.startsWith(item.key)))
  return found?.key || '/admin'
})

const currentTitle = computed(() => navItems.find((item) => item.key === selectedKey.value)?.label || '概览')

function onMenuClick({ key }: { key: string | number }) {
  const target = String(key)
  if (target !== route.path) void router.push(target)
}

onMounted(async () => {
  try {
    const data = await api<{ user: AdminUser }>('/api/admin/me')
    me.value = data.user
  } catch {
    /* router guard handles redirect */
  }
})

async function logout() {
  try {
    await api('/api/admin/logout', { method: 'POST' })
  } catch {
    /* token may already be gone */
  }
  setToken(null)
  message.success('已退出登录')
  await router.push('/admin/login')
}
</script>

<template>
  <a-layout style="min-height: 100vh">
    <a-layout-sider
      v-model:collapsed="collapsed"
      class="adm-sider"
      theme="light"
      :width="220"
      breakpoint="lg"
      collapsible
    >
      <router-link class="adm-brand" :class="{ collapsed }" to="/admin">
        <span class="brand-mark"><LogoMark /></span>
        <span v-if="!collapsed">Xboard 管理后台</span>
      </router-link>
      <a-menu
        mode="inline"
        :selected-keys="[selectedKey]"
        style="border-inline-end: 0; padding: 8px 0"
        @click="onMenuClick"
      >
        <a-menu-item v-for="item in navItems" :key="item.key">
          <template #icon><component :is="item.icon" /></template>
          <span>{{ item.label }}</span>
        </a-menu-item>
      </a-menu>
    </a-layout-sider>

    <a-layout>
      <a-layout-header class="adm-header">
        <div class="adm-header-left">
          <a-button type="text" @click="collapsed = !collapsed">
            <template #icon>
              <MenuUnfoldOutlined v-if="collapsed" />
              <MenuFoldOutlined v-else />
            </template>
          </a-button>
          <span class="adm-header-title">{{ currentTitle }}</span>
        </div>

        <a-space :size="12">
          <a-button type="text" size="small" @click="router.push('/')">
            <template #icon><GlobalOutlined /></template>
            官网首页
          </a-button>
          <a-dropdown placement="bottomRight">
            <a-space style="cursor: pointer">
              <a-avatar size="small" style="background-color: #111827">
                <template #icon><UserOutlined /></template>
              </a-avatar>
              <span>{{ me?.nickname || me?.username || '管理员' }}</span>
            </a-space>
            <template #overlay>
              <a-menu>
                <a-menu-item key="logout" danger @click="logout">
                  <template #icon><LogoutOutlined /></template>
                  退出登录
                </a-menu-item>
              </a-menu>
            </template>
          </a-dropdown>
        </a-space>
      </a-layout-header>

      <a-layout-content class="adm-content">
        <router-view />
      </a-layout-content>
    </a-layout>
  </a-layout>
</template>
