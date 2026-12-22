<script setup lang="ts">
import { t } from '../locale'
</script>

<template>
  <footer class="site-footer">
    <div class="wrap">
      <div class="footer-grid">
        <div>
          <h2>{{ t("产品与协议", "Product and policies") }}</h2>
          <router-link to="/">{{ t("Xboard 首页", "Xboard home") }}</router-link>
          <router-link to="/docs">{{ t("使用文档", "Documentation") }}</router-link>
          <a href="javascript:void(0)">{{ t("用户协议", "Terms of use") }}</a>
          <a href="javascript:void(0)">{{ t("隐私协议", "Privacy policy") }}</a>
        </div>
        <div>
          <h2>{{ t("资源与支持", "Resources and support") }}</h2>
          <router-link to="/docs">{{ t("使用文档", "Documentation") }}</router-link>
          <router-link to="/changelog">{{ t("更新日志", "Changelog") }}</router-link>
          <router-link to="/releases">{{ t("历史版本", "Releases") }}</router-link>
          <router-link to="/feedback">{{ t('提交反馈','Send feedback') }} →</router-link>
        </div>
        <div>
          <h2>{{ t("联系我们", "Contact us") }}</h2>
          <p>{{ t("程序员 Mars · 程序员 Ghost", "Mars and Ghost") }}</p>
          <a href="mailto:wqexpore@163.com">wqexpore@163.com</a>
          <p>{{ t("本地优先，连接配置默认保存在你的设备上。", "Connection settings stay on this device by default.") }}</p>
        </div>
      </div>
      <p class="beian">
        <a href="https://beian.miit.gov.cn/" target="_blank" rel="noopener noreferrer">蜀ICP备2022022007号-13</a>
      </p>
    </div>
  </footer>
</template>
