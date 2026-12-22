import { defineConfig, type Plugin } from 'vite'
import vue from '@vitejs/plugin-vue'
import { resolve } from 'path'
import { handleAdminApi, type Req, type Res } from './server/admin'

function adminApi(registrationMode: 'confirm' | 'email'): Plugin {
  const attach = (server: { middlewares: { use: (fn: (req: Req, res: Res, next: () => void) => void) => void } }) => {
    server.middlewares.use((req, res, next) => {
      if (!req.url?.startsWith('/api/')) {
        next()
        return
      }
      void handleAdminApi(req, res, registrationMode).then((handled) => {
        if (!handled) next()
      })
    })
  }
  return {
    name: 'xboard-admin-api',
    configureServer: attach,
    configurePreviewServer: attach,
  }
}

export default defineConfig(({ mode }) => ({
  plugins: [vue(), adminApi(mode === 'development' ? 'confirm' : 'email')],
  resolve: {
    alias: {
      '@': resolve(__dirname, 'src'),
    },
  },
  server: {
    host: 'localhost',
    port: 5174,
    strictPort: true,
  },
}))
