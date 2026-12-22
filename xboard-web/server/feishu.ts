import type mysql from 'mysql2/promise'

export interface FeishuNotifyConfig {
  webhookUrl: string
  notifyOrder: boolean
  notifyRegister: boolean
}

function nowText() {
  return new Date().toLocaleString('zh-CN', { hour12: false, timeZone: 'Asia/Shanghai' })
}

export async function getFeishuConfig(pool: mysql.Pool): Promise<FeishuNotifyConfig> {
  const [rows] = await pool.query<mysql.RowDataPacket[]>(
    `SELECT k, v FROM xb_app_config WHERE k IN ('feishu_webhook_url', 'feishu_notify_order', 'feishu_notify_register')`,
  )
  const map = new Map<string, string>()
  for (const row of rows) {
    map.set(String(row.k), String(row.v ?? ''))
  }
  const webhookUrl = map.get('feishu_webhook_url')?.trim() || ''
  const notifyOrder = map.has('feishu_notify_order') ? map.get('feishu_notify_order') !== '0' : true
  const notifyRegister = map.has('feishu_notify_register') ? map.get('feishu_notify_register') !== '0' : true
  return { webhookUrl, notifyOrder, notifyRegister }
}

export async function saveFeishuConfig(pool: mysql.Pool, next: Partial<FeishuNotifyConfig>): Promise<FeishuNotifyConfig> {
  const current = await getFeishuConfig(pool)
  const merged: FeishuNotifyConfig = {
    webhookUrl: next.webhookUrl !== undefined ? String(next.webhookUrl).trim() : current.webhookUrl,
    notifyOrder: next.notifyOrder !== undefined ? Boolean(next.notifyOrder) : current.notifyOrder,
    notifyRegister: next.notifyRegister !== undefined ? Boolean(next.notifyRegister) : current.notifyRegister,
  }
  await pool.query(
    `INSERT INTO xb_app_config (k, v) VALUES
       ('feishu_webhook_url', ?),
       ('feishu_notify_order', ?),
       ('feishu_notify_register', ?)
     ON DUPLICATE KEY UPDATE v = VALUES(v)`,
    [merged.webhookUrl, merged.notifyOrder ? '1' : '0', merged.notifyRegister ? '1' : '0'],
  )
  return merged
}

export async function sendFeishuCard(
  webhookUrl: string,
  title: string,
  template: 'green' | 'blue' | 'orange' | 'purple',
  lines: string[],
): Promise<{ ok: boolean; error?: string }> {
  const url = webhookUrl.trim()
  if (!url) return { ok: false, error: '未配置飞书 Webhook 链接' }
  const payload = {
    msg_type: 'interactive',
    card: {
      config: { wide_screen_mode: true },
      header: {
        template,
        title: { tag: 'plain_text', content: title },
      },
      elements: [
        {
          tag: 'div',
          text: {
            tag: 'lark_md',
            content: lines.join('\n'),
          },
        },
      ],
    },
  }
  const controller = new AbortController()
  const timer = setTimeout(() => controller.abort(), 8000)
  try {
    const resp = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
      signal: controller.signal,
    })
    const data = (await resp.json().catch(() => ({}))) as { code?: number; StatusCode?: number; msg?: string }
    const code = data.code ?? data.StatusCode ?? (resp.ok ? 0 : resp.status)
    if (code !== 0) {
      return { ok: false, error: data.msg || `飞书返回错误码 ${code}` }
    }
    return { ok: true }
  } catch (err) {
    return { ok: false, error: err instanceof Error ? err.message : '飞书推送失败' }
  } finally {
    clearTimeout(timer)
  }
}

export async function notifyFeishuOrderPaid(
  pool: mysql.Pool,
  info: {
    orderNo: string
    planName: string
    amount: number | string
    payType?: string
    email?: string
    licenseCode?: string
    source?: string
  },
) {
  try {
    const cfg = await getFeishuConfig(pool)
    if (!cfg.notifyOrder || !cfg.webhookUrl) return
    const payLabel =
      info.payType === 'wxpay' ? '微信支付' : info.payType === 'alipay' ? '支付宝' : info.payType || '在线支付'
    const lines = [
      `**订单号：** ${info.orderNo}`,
      `**购买套餐：** ${info.planName || '会员套餐'}`,
      `**支付金额：** ¥${Number(info.amount || 0).toFixed(2)}`,
      `**支付方式：** ${payLabel}`,
      `**用户邮箱：** ${info.email || '—'}`,
    ]
    if (info.licenseCode) lines.push(`**激活码：** \`${info.licenseCode}\``)
    if (info.source) lines.push(`**下单来源：** ${info.source}`)
    lines.push(`**支付时间：** ${nowText()}`)
    await sendFeishuCard(cfg.webhookUrl, '🎉 新订单支付成功', 'green', lines)
  } catch {
    /* ignore push failure */
  }
}

export async function notifyFeishuUserRegister(
  pool: mysql.Pool,
  info: {
    email: string
    nickname?: string
    source?: string
    deviceName?: string
    ip?: string
    location?: string
  },
) {
  try {
    const cfg = await getFeishuConfig(pool)
    if (!cfg.notifyRegister || !cfg.webhookUrl) return
    const lines = [
      `**用户账号：** ${info.email}`,
      `**用户昵称：** ${info.nickname || '—'}`,
      `**注册来源：** ${info.source || '网页端'}`,
    ]
    const extra = [info.deviceName, info.ip, info.location].filter(Boolean).join(' · ')
    if (extra) lines.push(`**设备 / 网络：** ${extra}`)
    lines.push(`**注册时间：** ${nowText()}`)
    await sendFeishuCard(cfg.webhookUrl, '👤 新用户注册提醒', 'blue', lines)
  } catch {
    /* ignore push failure */
  }
}
