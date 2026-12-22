type Person = { login: string; avatar_url: string; contributions: number }
type Stats = { people?: Person[]; merged?: number; commits?: number; stars?: number }

async function get(url: string, signal: AbortSignal) {
  const res = await fetch(url, { signal, headers: { 'User-Agent': 'Xboard-Community' } })
  if (!res.ok) throw new Error('GitHub HTTP ' + res.status)
  return res
}

async function publicPage(url: string, signal: AbortSignal) {
  const html = await (await get(url, signal)).text()
  const json = html.match(/<script[^>]+data-target="react-app.embeddedData"[^>]*>(.*?)<\/script>/s)
  if (!json) throw new Error('Missing GitHub page data')
  return JSON.parse(json[1]).payload
}

// GitHub's contributor list can lag behind the default branch. Count each
// author's commits separately, then reconcile without double-counting.
function reconcile(stats: Stats, authors: Pick<Person,'login'|'avatar_url'>[]) {
  const counts = new Map<string, Person>()
  for (const { login, avatar_url } of authors) {
    const key = login.toLowerCase()
    const person = counts.get(key) ?? { login, avatar_url, contributions: 0 }
    person.contributions++
    counts.set(key, person)
  }
  for (const person of stats.people ?? []) {
    const key = person.login.toLowerCase()
    if ((counts.get(key)?.contributions ?? 0) <= person.contributions) counts.set(key, person)
  }
  if (counts.size) stats.people = [...counts.values()].sort((a,b) => b.contributions - a.contributions)
}

async function supplement(github: string, stats: Stats, signal: AbortSignal) {
  const page = await publicPage(github, signal)
  const count = page.codeViewRepoRoute?.overview?.commitCount
  if (typeof count === 'string' && /^[\d,]+$/.test(count)) stats.commits ??= Number(count.replace(/,/g, ''))
  const stars = page.sidebarAbout?.stargazerCount
  if (Number.isInteger(stars)) stats.stars ??= stars
  const branch = page.codeViewLayoutRoute?.repo?.defaultBranch
  if (!branch || !stats.commits || (stats.commits > 100 && !stats.people)) return
  const history = (await publicPage(github + '/commits/' + encodeURIComponent(branch) + '/', signal)).commitsRefRoute
  if (!history?.commitGroups) return
  const commits = history.commitGroups.flatMap((group: { commits: unknown[] }) => group.commits)
  if (!stats.people?.length && (history.filters?.pagination?.hasNextPage !== false || commits.length !== stats.commits)) return
  const authors = []
  for (const commit of commits) {
    if (/^Merge (pull request|branch|remote-tracking branch) /i.test(commit.shortMessage)) continue
    const author = commit.authors?.[0]
    if (author?.login && author.avatarUrl) authors.push({login:author.login, avatar_url:author.avatarUrl})
  }
  reconcile(stats, authors)
}

async function load(github: string) {
  const path = new URL(github).pathname
  const base = 'https://api.github.com/repos' + path
  const stats: Stats = {}
  const signal = AbortSignal.timeout(10000)
  let recent: { author: Pick<Person, 'login' | 'avatar_url'> | null; parents: unknown[] }[] | undefined
  let complete = false
  await Promise.allSettled([
    (async () => {
      const people: Person[] = []
      for (let page = 1; ; page++) {
        const res = await get(base + '/contributors?per_page=100&page=' + page, signal)
        if (res.status === 204) break
        for (const {login, avatar_url, contributions} of await res.json()) people.push({login, avatar_url, contributions})
        if (!res.headers.get('link')?.includes('rel="next"')) break
      }
      stats.people = people
    })(),
    (async () => {
      const query = encodeURIComponent('repo:' + path.slice(1) + ' is:pr is:merged')
      const data = await (await get('https://api.github.com/search/issues?per_page=1&q=' + query, signal)).json()
      if (!data.incomplete_results) stats.merged = data.total_count
    })(),
    (async () => {
      const first = await get(base + '/commits?per_page=100', signal)
      const commits = await first.json()
      if (!Array.isArray(commits)) return
      recent = commits
      if (!first.headers.get('link')?.includes('rel="next"')) {
        complete = true
        stats.commits = commits.length
        return
      }
      const res = await get(base + '/commits?per_page=1', signal)
      const last = res.headers.get('link')?.match(/[?&]page=(\d+)>; rel="last"/)
      stats.commits = last ? Number(last[1]) : (await res.json()).length
    })(),
    (async () => { stats.stars = (await (await get(base, signal)).json()).stargazers_count })(),
  ])
  if (recent && (stats.people?.length || complete)) {
    reconcile(stats, recent.flatMap(c => c.author?.login && c.parents?.length <= 1 ? [c.author] : []))
  }
  if (!recent || !stats.people || stats.stars == null || stats.commits == null) {
    await supplement(github, stats, AbortSignal.timeout(8000)).catch(() => undefined)
  }
  return stats
}

let cache: { github: string; expires: number; result: Promise<Stats> } | undefined
export function githubStats(github: string) {
  if (!/^https:\/\/github\.com\/[\w.-]+\/[\w.-]+$/.test(github)) return Promise.resolve<Stats>({})
  const previous = cache?.github === github ? cache : undefined
  if (previous && previous.expires > Date.now()) return previous.result
  const result = load(github).then(async fresh => {
    const old = await previous?.result
    return {
      people: fresh.people ?? old?.people, commits: fresh.commits ?? old?.commits,
      merged: fresh.merged ?? old?.merged, stars: fresh.stars ?? old?.stars,
    }
  })
  cache = { github, expires: Date.now() + 120000, result }
  return result
}
