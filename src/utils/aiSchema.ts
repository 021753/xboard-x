type Field = { name: string; column_type?: string | null; comment?: string | null }

export function rankAiTables(
  question: string, tables: string[], fields: Record<string, Field[]>,
  comments: Record<string, string>, focus: string, headers: string[],
) {
  const text = question.toLowerCase()
  const names = /叫|姓名|名字|昵称|用户名|用户|账号|会员|name|user/.test(text)
  const hints = [['订单', 'order'], ['商品', 'product'], ['支付', 'pay'], ['客户', 'customer']]
  const result = new Set(headers)
  return tables.map(table => {
    const key = table.toLowerCase()
    const cols = fields[table] ?? []
    const comment = comments[table]
    let score = table === focus ? 500 : 0
    if (text.includes('@' + key)) score += 2000
    if ((key.length > 1 && text.includes(key)) || (comment && text.includes(comment))) score += 1000
    if (names) {
      if (/(^|[._])(users?|members?|accounts?|customers?)$/.test(key) || /用户表|会员表/.test(comment)) score += 100
      if (cols.some(c => /^(user_?name|nick_?name|real_?name|display_?name)$/i.test(c.name))) score += 80
    }
    for (const [word, token] of hints) {
      if (text.includes(word) && (key.includes(token) || comment?.includes(word))) score += 150
    }
    score += Math.min(50, cols.filter(c => result.has(c.name)).length * 5)
    return { table, score }
  }).sort((a, b) => b.score - a.score).map(item => item.table)
}

export function aiSchemaText(tables: string[], fields: Record<string, Field[]>, comments: Record<string, string>) {
  const lines = []
  let remaining = 11000
  for (const table of tables.slice(0, 24)) {
    const cols = (fields[table] ?? []).slice(0, 80).map(c =>
      c.name + (c.column_type ? ':' + c.column_type : '') + (c.comment ? '(' + c.comment.slice(0, 30) + ')' : ''))
    const line = JSON.stringify({ table, comment: comments[table]?.slice(0, 60), columns: cols })
    if (line.length > remaining) break
    remaining -= line.length
    lines.push(line)
  }
  return lines.join('\n')
}
