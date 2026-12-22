import { connect } from 'node:tls'
import './security'

function env(name: string, fallback = '') {
  return (process.env[name] || '').trim() || fallback
}

function smtpConfig() {
  return {
    host: env('SMTP_HOST', env('MAIL_HOST')),
    port: Number(env('SMTP_PORT', env('MAIL_PORT', '465'))) || 465,
    user: env('SMTP_USERNAME', env('MAIL_USERNAME')),
    pass: env('SMTP_PASSWORD', env('MAIL_PASSWORD')),
    insecure: env('SMTP_TLS_INSECURE') === '1',
  }
}

function b64(value: string) {
  return Buffer.from(value, 'utf8').toString('base64')
}

function sendLine(socket: NodeJS.WritableStream, line: string) {
  socket.write(`${line}\r\n`)
}

export function sendVerifyCode(to: string, code: string, purpose: 'register' | 'reset') {
  const action = purpose === 'reset' ? '重置 Xboard 账号密码' : '注册 Xboard 账号'
  const subject = purpose === 'reset' ? '重置密码验证码' : '注册验证码'
  return sendMail(
    to,
    subject,
    `<div style="font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;padding:24px;color:#111">
<p>你正在${action}，验证码为：</p>
<p style="font-size:32px;letter-spacing:8px;font-weight:700;color:#d97706">${code}</p>
<p>10 分钟内有效。如非本人操作，请忽略这封邮件。</p>
</div>`,
  )
}

export function sendLicenseMail(to: string, planName: string, code: string) {
  return sendMail(
    to,
    `Xboard ${planName} 激活码`,
    `<div style="font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;padding:24px;color:#111">
<p>感谢购买 <strong>${planName}</strong>。你的激活码是：</p>
<p style="font-size:22px;letter-spacing:3px;font-weight:700">${code}</p>
<p>打开 Xboard 客户端，登录后进入个人中心，点击「兑换激活码」即可开通。</p>
</div>`,
  )
}

function sendMail(to: string, subject: string, html: string) {
  const { host: SMTP_HOST, port: SMTP_PORT, user: SMTP_USER, pass: SMTP_PASS, insecure: SMTP_TLS_INSECURE } = smtpConfig()
  if (!SMTP_HOST || !SMTP_USER || !SMTP_PASS) {
    return Promise.reject(new Error('邮件服务未配置，请设置 SMTP_HOST / SMTP_USERNAME / SMTP_PASSWORD 环境变量'))
  }
  const data = [
    `From: Xboard <${SMTP_USER}>`,
    `To: ${to}`,
    'Subject: =?UTF-8?B?' + b64(subject) + '?=',
    'MIME-Version: 1.0',
    'Content-Type: text/html; charset=UTF-8',
    'Content-Transfer-Encoding: 8bit',
    '',
    html,
    '.',
  ].join('\r\n')

  return new Promise<void>((resolve, reject) => {
    const socket = connect({ host: SMTP_HOST, port: SMTP_PORT, rejectUnauthorized: !SMTP_TLS_INSECURE, timeout: 10000 })
    let buf = ''
    let step: 'banner' | 'ehlo' | 'auth' | 'user' | 'pass' | 'from' | 'to' | 'data' | 'body' | 'quit' = 'banner'
    const fail = (error: Error | string) => {
      socket.destroy()
      reject(typeof error === 'string' ? new Error(error) : error)
    }
    socket.setEncoding('utf8')
    socket.on('error', fail)
    socket.on('timeout', () => fail('发送验证码超时'))
    socket.on('data', (chunk: string) => {
      buf += chunk
      while (buf.includes('\n')) {
        const idx = buf.indexOf('\n')
        const line = buf.slice(0, idx).trim()
        buf = buf.slice(idx + 1)
        const codeNum = Number(line.slice(0, 3))
        if (line.length >= 4 && line[3] === '-') continue
        if (step === 'banner') {
          if (codeNum !== 220) return fail(`SMTP 握手失败: ${line}`)
          step = 'ehlo'
          sendLine(socket, 'EHLO xboard')
        } else if (step === 'ehlo') {
          if (codeNum !== 250) return fail(`SMTP EHLO 失败: ${line}`)
          step = 'auth'
          sendLine(socket, 'AUTH LOGIN')
        } else if (step === 'auth') {
          if (codeNum !== 334) return fail(`SMTP AUTH 失败: ${line}`)
          step = 'user'
          sendLine(socket, b64(SMTP_USER))
        } else if (step === 'user') {
          if (codeNum !== 334) return fail(`SMTP 用户名被拒绝: ${line}`)
          step = 'pass'
          sendLine(socket, b64(SMTP_PASS))
        } else if (step === 'pass') {
          if (codeNum !== 235) return fail(`SMTP 登录失败: ${line}`)
          step = 'from'
          sendLine(socket, `MAIL FROM:<${SMTP_USER}>`)
        } else if (step === 'from') {
          if (codeNum !== 250) return fail(`SMTP 发件人被拒绝: ${line}`)
          step = 'to'
          sendLine(socket, `RCPT TO:<${to}>`)
        } else if (step === 'to') {
          if (codeNum !== 250 && codeNum !== 251) return fail(`SMTP 收件人被拒绝: ${line}`)
          step = 'data'
          sendLine(socket, 'DATA')
        } else if (step === 'data') {
          if (codeNum !== 354) return fail(`SMTP DATA 失败: ${line}`)
          step = 'body'
          socket.write(`${data}\r\n`)
        } else if (step === 'body') {
          if (codeNum !== 250) return fail(`SMTP 发送失败: ${line}`)
          step = 'quit'
          sendLine(socket, 'QUIT')
          socket.end()
          resolve()
        }
      }
    })
  })
}
