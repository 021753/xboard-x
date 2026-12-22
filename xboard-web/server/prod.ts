import { createReadStream, existsSync, statSync } from 'node:fs'
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import { extname, join, relative, resolve, sep } from 'node:path'
import { handleAdminApi } from './admin'

const DIST = resolve(process.cwd(), process.env.XB_DIST_DIR || 'dist')
const PORT = Number(process.env.XB_PORT || process.env.PORT || 8080)
const HOST = process.env.XB_HOST || '0.0.0.0'

const MIME: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.map': 'application/json',
  '.txt': 'text/plain; charset=utf-8',
  '.dmg': 'application/x-apple-diskimage',
}

function sendFile(res: ServerResponse, file: string) {
  const ext = extname(file).toLowerCase()
  res.statusCode = 200
  res.setHeader('Content-Type', MIME[ext] || 'application/octet-stream')
  res.setHeader('Cache-Control', ext === '.html' ? 'no-cache' : 'public, max-age=31536000, immutable')
  createReadStream(file).pipe(res)
}

function safeFile(urlPath: string) {
  const clean = decodeURIComponent(urlPath.split('?')[0] || '/')
  const file = resolve(DIST, `.${clean === '/' ? '/index.html' : clean}`)
  const rel = relative(DIST, file)
  if (rel.startsWith('..') || rel.startsWith(`..${sep}`)) return null
  return file
}

function isSpaPath(pathname: string) {
  return !pathname.startsWith('/api/') && !extname(pathname)
}

const server = createServer((req: IncomingMessage, res: ServerResponse) => {
  void (async () => {
    const url = req.url || '/'
    if (url.startsWith('/api/')) {
      const handled = await handleAdminApi(req, res)
      if (!handled && !res.headersSent) {
        res.statusCode = 404
        res.setHeader('Content-Type', 'application/json; charset=utf-8')
        res.end(JSON.stringify({ message: '接口不存在' }))
      }
      return
    }

    const pathname = decodeURIComponent(url.split('?')[0] || '/')
    let file = safeFile(pathname)
    if (file && existsSync(file) && statSync(file).isFile()) {
      sendFile(res, file)
      return
    }
    if (isSpaPath(pathname)) {
      sendFile(res, join(DIST, 'index.html'))
      return
    }
    res.statusCode = 404
    res.end('Not Found')
  })().catch((error) => {
    if (res.headersSent) return
    res.statusCode = 500
    res.setHeader('Content-Type', 'application/json; charset=utf-8')
    res.end(JSON.stringify({ message: error instanceof Error ? error.message : '服务器错误' }))
  })
})

server.listen(PORT, HOST, () => {
  console.log(`Xboard web 已启动 http://${HOST}:${PORT}`)
  console.log(`静态目录 ${DIST}`)
})
