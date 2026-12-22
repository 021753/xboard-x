<script setup lang="ts">
import { reactive, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { LockOutlined, UserOutlined } from '@ant-design/icons-vue'
import { message } from 'ant-design-vue'
import LogoMark from '../../components/LogoMark.vue'
import { api, setToken } from '../../admin/api'
import type { AdminUser } from '../../admin/types'

const route = useRoute()
const router = useRouter()
const form = reactive({ username: '', password: '' })
const error = ref('')
const busy = ref(false)
const userLocked = ref(true)
const passLocked = ref(true)

async function submit() {
  if (!form.username.trim() || !form.password) {
    error.value = '请输入用户名和密码'
    return
  }
  error.value = ''
  busy.value = true
  try {
    const data = await api<{ token: string; user: AdminUser }>('/api/admin/login', {
      method: 'POST',
      auth: false,
      body: { username: form.username.trim(), password: form.password },
    })
    if (data.user.role !== 'admin') {
      setToken(null)
      error.value = '需要管理员权限才能登录'
      return
    }
    setToken(data.token)
    message.success('登录成功')
    const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/admin'
    await router.replace(redirect.startsWith('/admin') ? redirect : '/admin')
  } catch (err) {
    error.value = err instanceof Error ? err.message : '登录失败'
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="adm-login-page">
    <a-card class="adm-login-card" :bordered="false">
      <div class="adm-login-head">
        <div class="adm-login-logo">
          <span class="brand-mark"><LogoMark /></span>
          <span>Xboard 管理后台</span>
        </div>
        <p>请使用管理员账号登录</p>
      </div>

      <a-alert v-if="error" :message="error" type="error" show-icon style="margin-bottom: 16px" />

      <a-form :model="form" layout="vertical" autocomplete="off" @finish="submit">
        <input class="adm-honeypot" type="text" name="username" tabindex="-1" autocomplete="username" aria-hidden="true" />
        <input class="adm-honeypot" type="password" name="password" tabindex="-1" autocomplete="current-password" aria-hidden="true" />

        <a-form-item label="用户名" name="username" :rules="[{ required: true, message: '请输入用户名' }]">
          <a-input
            v-model:value="form.username"
            name="admin-account"
            size="large"
            placeholder="管理员用户名"
            autocomplete="off"
            data-lpignore="true"
            data-1p-ignore="true"
            :readonly="userLocked"
            allow-clear
            @mousedown="userLocked = false"
            @focus="userLocked = false"
          >
            <template #prefix><UserOutlined style="color: rgba(0, 0, 0, 0.35)" /></template>
          </a-input>
        </a-form-item>

        <a-form-item label="密码" name="password" :rules="[{ required: true, message: '请输入密码' }]">
          <a-input-password
            v-model:value="form.password"
            name="admin-secret"
            size="large"
            placeholder="管理员密码"
            autocomplete="new-password"
            data-lpignore="true"
            data-1p-ignore="true"
            :readonly="passLocked"
            @mousedown="passLocked = false"
            @focus="passLocked = false"
          >
            <template #prefix><LockOutlined style="color: rgba(0, 0, 0, 0.35)" /></template>
          </a-input-password>
        </a-form-item>

        <a-form-item style="margin-bottom: 0; margin-top: 8px">
          <a-button type="primary" html-type="submit" size="large" block :loading="busy">
            登录
          </a-button>
        </a-form-item>
      </a-form>
    </a-card>
  </div>
</template>
