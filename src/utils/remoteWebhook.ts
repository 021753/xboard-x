import { guardedDeploy } from './deployGuard'
import type { CiJob } from '@/stores/ciJobs'

export interface RemoteWebhookConfigPayload {
  port: number
  secret: string
  feishuUrl: string
  jobs: Array<{
    id: string
    name: string
    gitUrl: string
    branch: string
    gitUser: string
    gitToken: string
    buildCmd: string
    artifact: string
    remotePath: string
    port: string
    deployScript: string
    autoDeploy: boolean
  }>
}

function toBase64Utf8(text: string): string {
  const bytes = new TextEncoder().encode(text)
  let bin = ''
  for (let i = 0; i < bytes.length; i += 0x8000) {
    bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  }
  return btoa(bin)
}

export const REMOTE_WEBHOOK_PY = String.raw`#!/usr/bin/env python3
import base64
import glob
import hashlib
import hmac
import json
import os
import re
import shlex
import shutil
import subprocess
import threading
import time
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

BASE_DIR = "/opt/xboard-webhook"
CFG_PATH = os.path.join(BASE_DIR, "config.json")
REPOS_DIR = os.path.join(BASE_DIR, "repos")
LOGS_DIR = os.path.join(BASE_DIR, "logs")
EVENTS_LOG = os.path.join(BASE_DIR, "events.log")
BUILD_LOCK = threading.Lock()


def load_cfg():
    try:
        with open(CFG_PATH, "r", encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return {"port": 8787, "secret": "", "feishuUrl": "", "jobs": []}


def safe_text(raw):
    text = re.sub(r"\x1b\[[0-9;]*[a-zA-Z]", "", str(raw or ""))
    return re.sub(r"https?://[^/\s:@]+:[^@\s/]+@", "https://***@", text).strip()


def log_event(line):
    os.makedirs(BASE_DIR, exist_ok=True)
    ts = time.strftime("%Y-%m-%d %H:%M:%S")
    with open(EVENTS_LOG, "a", encoding="utf-8") as f:
        f.write(f"[{ts}] {safe_text(line)}\n")


def append_log(job_id, line):
    os.makedirs(LOGS_DIR, exist_ok=True)
    path = os.path.join(LOGS_DIR, f"{job_id}.log")
    ts = time.strftime("%H:%M:%S")
    with open(path, "a", encoding="utf-8") as f:
        f.write(f"[{ts}] {safe_text(line)}\n")


def reset_log(job_id):
    os.makedirs(LOGS_DIR, exist_ok=True)
    path = os.path.join(LOGS_DIR, f"{job_id}.log")
    with open(path, "w", encoding="utf-8") as f:
        f.write("")


def notify_feishu(cfg, title, template, text):
    url = (cfg.get("feishuUrl") or "").strip()
    if not url.startswith("https://"):
        return
    body = {
        "msg_type": "interactive",
        "card": {
            "header": {
                "title": {"tag": "plain_text", "content": title[:80]},
                "template": template,
            },
            "elements": [
                {"tag": "div", "text": {"tag": "lark_md", "content": safe_text(text)[:800]}}
            ],
        },
    }
    try:
        req = urllib.request.Request(
            url,
            data=json.dumps(body).encode("utf-8"),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        urllib.request.urlopen(req, timeout=10).read()
    except Exception:
        pass


def repo_key(raw):
    s = (raw or "").strip().rstrip("/")
    if s.endswith(".git"):
        s = s[:-4]
    if "://" in s:
        s = s.split("://", 1)[1]
    if s.startswith("git@"):
        s = s[4:]
    if "@" in s:
        s = s.rsplit("@", 1)[1]
    if ":" in s:
        host, rest = s.split(":", 1)
        if "/" not in host:
            s = f"{host}/{rest}"
    parts = [p for p in s.split("/") if p]
    if len(parts) < 3:
        return ""
    host = parts[0].split(":", 1)[0].lower()
    return f"{host}/{parts[1].lower()}/{parts[2].lower()}"


def repo_urls(payload):
    urls = []
    for box in (payload.get("repository"), payload.get("project")):
        if not isinstance(box, dict):
            continue
        for k in ("clone_url", "git_http_url", "http_url", "html_url", "web_url", "ssh_url", "git_ssh_url", "url"):
            v = box.get(k)
            if isinstance(v, str) and v.strip() and v.strip() not in urls:
                urls.append(v.strip())
    return urls


def auth_git_url(url, user, token):
    if not token or not url.startswith(("http://", "https://")):
        return url
    parsed = urllib.parse.urlsplit(url)
    host = parsed.netloc.split("@", 1)[-1]
    u = urllib.parse.quote(user or "oauth2", safe="")
    t = urllib.parse.quote(token, safe="")
    return urllib.parse.urlunsplit((parsed.scheme, f"{u}:{t}@{host}", parsed.path, parsed.query, parsed.fragment))


def run_cmd(job_id, cmd, cwd):
    prelude = "\n".join([
        "[ -f /etc/profile ] && . /etc/profile >/dev/null 2>&1 || true",
        "[ -f ~/.bash_profile ] && . ~/.bash_profile >/dev/null 2>&1 || true",
        "[ -f ~/.bashrc ] && . ~/.bashrc >/dev/null 2>&1 || true",
        'for d in /www/server/maven*/bin /www/server/apache-maven*/bin /usr/local/maven*/bin /usr/local/apache-maven*/bin /opt/maven*/bin /opt/apache-maven*/bin /usr/local/go/bin; do [ -d "$d" ] && PATH="$d:$PATH"; done',
        'export PATH',
    ])
    wrapped = prelude + "\n" + cmd
    proc = subprocess.Popen(
        ["bash", "-lc", wrapped],
        cwd=cwd,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace",
    )
    tail = []
    for line in proc.stdout:
        line = line.rstrip("\r\n")
        append_log(job_id, line)
        tail.append(line)
        if len(tail) > 25:
            tail.pop(0)
    code = proc.wait()
    if code != 0:
        raise RuntimeError("\n".join(tail[-10:]) or f"命令退出码 {code}")


def find_artifact(repo_dir, pattern):
    pat = (pattern or "").strip()
    if not pat:
        return ""
    full = os.path.join(repo_dir, pat)
    matches = glob.glob(full)
    if not matches:
        raise RuntimeError(f"未找到构建产物: {pat}")
    matches.sort(key=lambda p: os.path.getmtime(p), reverse=True)
    return matches[0]


def execute_job(job, pusher, branch):
    cfg = load_cfg()
    job_id = job["id"]
    name = job.get("name") or "app"
    remote_path = (job.get("remotePath") or "").strip().rstrip("/")
    with BUILD_LOCK:
        reset_log(job_id)
        append_log(job_id, f"[Webhook] {pusher or 'Git'} 推送了 {branch}，开始在服务器自动构建发版")
        notify_feishu(cfg, f"触发自动发版 · {name}", "blue", f"**分支**\n{branch}\n**推送人**\n{pusher or 'Git'}")
        try:
            os.makedirs(REPOS_DIR, exist_ok=True)
            repo_dir = os.path.join(REPOS_DIR, re.sub(r"[^\w.-]", "_", job_id))
            git_url = auth_git_url(job.get("gitUrl", ""), job.get("gitUser", ""), job.get("gitToken", ""))
            if os.path.isdir(os.path.join(repo_dir, ".git")):
                append_log(job_id, "[Git] 拉取最新代码")
                run_cmd(
                    job_id,
                    f"git remote set-url origin {shlex.quote(git_url)} && git fetch --all --prune && git checkout -f {shlex.quote(branch)} && git reset --hard origin/{shlex.quote(branch)}",
                    repo_dir,
                )
            else:
                if os.path.exists(repo_dir):
                    shutil.rmtree(repo_dir, ignore_errors=True)
                append_log(job_id, "[Git] 克隆仓库")
                run_cmd(
                    job_id,
                    f"git clone --depth 1 --branch {shlex.quote(branch)} {shlex.quote(git_url)} {shlex.quote(repo_dir)}",
                    REPOS_DIR,
                )

            build_cmd = (job.get("buildCmd") or "").strip()
            if build_cmd:
                if re.search(r"(^|[;&|\s])mvn(\s|$)", build_cmd):
                    if os.path.isfile(os.path.join(repo_dir, "mvnw")):
                        build_cmd = re.sub(r"(^|[;&|\s])mvn(?=\s|$)", r"\1./mvnw", build_cmd)
                        run_cmd(job_id, "chmod +x ./mvnw", repo_dir)
                    else:
                        ensure_mvn = (
                            "if ! command -v mvn >/dev/null 2>&1; then "
                            'echo "[Env] 服务器未安装 Maven，正在自动安装…"; '
                            "(if command -v apt-get >/dev/null 2>&1; then DEBIAN_FRONTEND=noninteractive apt-get update -y && apt-get install -y maven; "
                            "elif command -v dnf >/dev/null 2>&1; then dnf install -y maven; "
                            "elif command -v yum >/dev/null 2>&1; then yum install -y maven; "
                            "elif command -v apk >/dev/null 2>&1; then apk add --no-cache maven; fi) || true; "
                            "if ! command -v mvn >/dev/null 2>&1; then "
                            'echo "[Env] 改用阿里云镜像安装 Apache Maven 3.9.9 到 /opt/maven…"; '
                            "mkdir -p /opt /tmp/xb-mvn && "
                            "curl -fsSL https://mirrors.aliyun.com/apache/maven/maven-3/3.9.9/binaries/apache-maven-3.9.9-bin.tar.gz -o /tmp/xb-mvn/mvn.tar.gz && "
                            "tar -xzf /tmp/xb-mvn/mvn.tar.gz -C /opt && "
                            "rm -rf /opt/maven && mv /opt/apache-maven-3.9.9 /opt/maven && "
                            "ln -sf /opt/maven/bin/mvn /usr/local/bin/mvn && rm -rf /tmp/xb-mvn; "
                            "fi; "
                            "mvn -v; "
                            "fi"
                        )
                        run_cmd(job_id, ensure_mvn, repo_dir)
                    # 自动配置阿里云 Maven 镜像（若尚未配置 settings.xml），加速国内服务器首次拉依赖
                    setup_mirror = (
                        'if [ ! -f "$HOME/.m2/settings.xml" ]; then '
                        'mkdir -p "$HOME/.m2"; '
                        'cat > "$HOME/.m2/settings.xml" << \'MVNEOF\'\n'
                        '<settings><mirrors><mirror>\n'
                        '  <id>aliyunmaven</id>\n'
                        '  <mirrorOf>*</mirrorOf>\n'
                        '  <name>Aliyun Public</name>\n'
                        '  <url>https://maven.aliyun.com/repository/public</url>\n'
                        '</mirror></mirrors></settings>\n'
                        'MVNEOF\n'
                        'echo "[Env] 已自动配置阿里云 Maven 镜像"; '
                        'fi'
                    )
                    run_cmd(job_id, setup_mirror, repo_dir)
                    build_cmd = re.sub(r"\s-q(\s|$)", " -B\\1", build_cmd)
                append_log(job_id, f"[Build] {build_cmd}")
                run_cmd(job_id, build_cmd, repo_dir)

            if job.get("autoDeploy", True):
                if not remote_path or remote_path in ("/www", "/www/wwwroot"):
                    raise RuntimeError(f"部署目录无效: {remote_path}")
                os.makedirs(remote_path, exist_ok=True)
                art = find_artifact(repo_dir, job.get("artifact", ""))
                art_name = os.path.basename(art) if art else ""
                if art:
                    dest = os.path.join(remote_path, art_name)
                    append_log(job_id, f"[Deploy] 复制产物 {art_name} -> {remote_path}")
                    if os.path.isdir(art):
                        if os.path.exists(dest):
                            shutil.rmtree(dest, ignore_errors=True)
                        shutil.copytree(art, dest)
                    else:
                        shutil.copy2(art, dest)

                script = (job.get("deployScript") or "").strip()
                if script:
                    port = re.sub(r"[^\d]", "", str(job.get("port") or "8080")) or "8080"
                    safe_name = re.sub(r"[^\w.-]", "_", name) or "app"
                    body = (
                        script.replace("{{path}}", shlex.quote(remote_path))
                        .replace("{{port}}", shlex.quote(port))
                        .replace("{{name}}", shlex.quote(safe_name))
                        .replace("{{artifactName}}", shlex.quote(art_name or "dist"))
                    )
                    append_log(job_id, "[Deploy] 执行部署脚本")
                    run_cmd(job_id, body, remote_path)

            append_log(job_id, "[Done] 自动发版成功")
            notify_feishu(cfg, f"自动发版成功 · {name}", "green", f"**分支**\n{branch}\n**目录**\n{remote_path}")
        except Exception as e:
            append_log(job_id, f"[Error] {e}")
            notify_feishu(cfg, f"自动发版失败 · {name}", "red", f"**分支**\n{branch}\n**错误**\n{e}")


def verify_secret(headers, body, secret):
    if not secret:
        return False
    gh = headers.get("X-Hub-Signature-256")
    if gh and gh.startswith("sha256="):
        digest = hmac.new(secret.encode("utf-8"), body, hashlib.sha256).hexdigest()
        return hmac.compare_digest(digest, gh[7:].strip())
    gitee = headers.get("X-Gitee-Token")
    if gitee is not None:
        token = gitee.strip()
        if hmac.compare_digest(secret, token):
            return True
        ts = (headers.get("X-Gitee-Timestamp") or "").strip()
        if ts:
            sign_str = f"{ts}\n{secret}".encode("utf-8")
            signed = base64.b64encode(hmac.new(secret.encode("utf-8"), sign_str, hashlib.sha256).digest()).decode("utf-8")
            if hmac.compare_digest(signed, token):
                return True
        return False
    gitlab = headers.get("X-Gitlab-Token")
    if gitlab is not None:
        return hmac.compare_digest(secret, gitlab.strip())
    return False


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def reply(self, code, data):
        raw = json.dumps(data, ensure_ascii=False).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self):
        path = self.path.split("?", 1)[0]
        if path in ("/", "/hooks/git"):
            self.reply(200, {"ok": True, "service": "xboard-git-webhook"})
        else:
            self.reply(404, {"ok": False, "message": "not found"})

    def do_POST(self):
        path = self.path.split("?", 1)[0]
        if path not in ("/", "/hooks/git"):
            self.reply(404, {"ok": False, "message": "not found"})
            return
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(min(length, 2 * 1024 * 1024))
        cfg = load_cfg()
        if not verify_secret(self.headers, body, (cfg.get("secret") or "").strip()):
            log_event(f"POST {path} -> 401 密钥校验失败（请检查 Gitee/GitHub/GitLab 密钥是否与自动发版一致）")
            notify_feishu(cfg, "Webhook 鉴权失败", "red", "收到未通过密钥校验的 Webhook 请求，已拒绝")
            self.reply(401, {"ok": False, "message": "unauthorized"})
            return
        event = (
            self.headers.get("X-GitHub-Event")
            or self.headers.get("X-Gitee-Event")
            or self.headers.get("X-Gitlab-Event")
            or ""
        ).lower()
        if event == "ping":
            log_event(f"POST {path} -> 200 ping 连通测试成功")
            self.reply(200, {"ok": True, "message": "pong"})
            return
        try:
            payload = json.loads(body.decode("utf-8", "ignore"))
        except Exception:
            payload = {}
        if payload.get("deleted") is True:
            log_event(f"POST {path} -> 200 忽略删除分支事件")
            self.reply(200, {"ok": True, "ignored": "deleted"})
            return
        ref = str(payload.get("ref") or "").strip()
        if ref and not ref.startswith("refs/heads/"):
            log_event(f"POST {path} -> 200 忽略非分支推送 ref={ref}")
            self.reply(200, {"ok": True, "ignored": "not-branch"})
            return
        branch = ref[len("refs/heads/"):] if ref.startswith("refs/heads/") else ""
        urls = repo_urls(payload)
        keys = [repo_key(u) for u in urls if repo_key(u)]
        pusher = ""
        if isinstance(payload.get("pusher"), dict):
            pusher = str(payload["pusher"].get("name") or "")
        pusher = pusher or str(payload.get("user_name") or "")
        matched = [
            j
            for j in cfg.get("jobs", [])
            if (j.get("branch") or "main") == branch and repo_key(j.get("gitUrl", "")) in keys
        ]
        if not matched:
            log_event(f"POST {path} -> 200 未匹配到任务 repo={keys[:1]} branch={branch}")
            self.reply(200, {"ok": True, "matched": 0, "branch": branch})
            return
        log_event(f"POST {path} -> 200 触发 {len(matched)} 个自动发版任务 repo={keys[:1]} branch={branch} pusher={pusher}")
        for job in matched:
            threading.Thread(target=execute_job, args=(job, pusher, branch), daemon=True).start()
        self.reply(200, {"ok": True, "matched": len(matched), "branch": branch})


def main():
    cfg = load_cfg()
    port = int(cfg.get("port") or 8787)
    srv = ThreadingHTTPServer(("0.0.0.0", port), Handler)
    srv.serve_forever()


if __name__ == "__main__":
    main()
`

export function buildRemoteWebhookPayload(
  jobs: CiJob[],
  port: number,
  secret: string,
  feishuUrl: string,
): RemoteWebhookConfigPayload {
  return {
    port,
    secret,
    feishuUrl,
    jobs: jobs
      .filter((j) => j.webhook && j.gitUrl.trim())
      .map((j) => ({
        id: j.id,
        name: j.name,
        gitUrl: j.gitUrl.trim(),
        branch: j.branch.trim() || 'main',
        gitUser: j.gitUser || '',
        gitToken: j.gitToken || '',
        buildCmd: j.buildCmd || '',
        artifact: j.artifact || '',
        remotePath: j.remotePath || '',
        port: j.port || '',
        deployScript: guardedDeploy(j.deployScript || '', j.healthCheckUrl, j.rollbackScript),
        autoDeploy: j.autoDeploy !== false,
      })),
  }
}

export function installRemoteWebhookCommand(payload: RemoteWebhookConfigPayload): string {
  const pyB64 = toBase64Utf8(REMOTE_WEBHOOK_PY)
  const cfgB64 = toBase64Utf8(JSON.stringify(payload, null, 2))
  const port = Math.min(65535, Math.max(1024, Math.floor(payload.port || 8787)))
  const unit = [
    '[Unit]',
    'Description=Xboard Git Webhook Service',
    'After=network.target',
    '[Service]',
    'Type=simple',
    'ExecStart=/usr/bin/python3 /opt/xboard-webhook/server.py',
    'Restart=always',
    'RestartSec=2',
    '[Install]',
    'WantedBy=multi-user.target',
    '',
  ].join('\n')
  const unitB64 = toBase64Utf8(unit)

  return [
    'mkdir -p /opt/xboard-webhook/repos /opt/xboard-webhook/logs',
    `printf %s '${pyB64}' | base64 -d > /opt/xboard-webhook/server.py`,
    'chmod 755 /opt/xboard-webhook/server.py',
    `printf %s '${cfgB64}' | base64 -d > /opt/xboard-webhook/config.json`,
    'chmod 600 /opt/xboard-webhook/config.json',
    `(firewall-cmd --permanent --add-port=${port}/tcp && firewall-cmd --reload) >/dev/null 2>&1 || ufw allow ${port}/tcp >/dev/null 2>&1 || true`,
    `if command -v systemctl >/dev/null 2>&1 && [ -d /etc/systemd/system ]; then printf %s '${unitB64}' | base64 -d > /etc/systemd/system/xboard-webhook.service && systemctl daemon-reload && systemctl enable --now xboard-webhook && systemctl restart xboard-webhook; else pkill -f "/opt/xboard-webhook/server.py" >/dev/null 2>&1 || true; setsid nohup python3 /opt/xboard-webhook/server.py >/opt/xboard-webhook/service.log 2>&1 < /dev/null & fi`,
    'sleep 1',
    `curl -s --max-time 3 http://127.0.0.1:${port}/hooks/git || echo XB_HOOK_CHECK_FAIL`,
  ].join(' && ')
}

export function stopRemoteWebhookCommand(): string {
  return [
    'systemctl disable --now xboard-webhook >/dev/null 2>&1 || true',
    'pkill -f "/opt/xboard-webhook/server.py" >/dev/null 2>&1 || true',
    'echo STOPPED',
  ].join(' ; ')
}

export function readRemoteWebhookLogCommand(jobId: string): string {
  const safe = jobId.replace(/[^\w.-]/g, '_')
  return `tail -n 220 /opt/xboard-webhook/logs/${safe}.log 2>/dev/null || echo ""`
}

export function readRemoteWebhookEventsCommand(): string {
  return 'tail -n 120 /opt/xboard-webhook/events.log 2>/dev/null || echo ""'
}
