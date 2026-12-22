<script setup lang="ts">
import { t } from '../locale'
</script>

<template>
  <main class="subpage wrap">
    <h1>{{ t("使用文档", "Documentation") }}</h1>
    <p class="lead">{{ t("从安装、建连到日常查询和远程运维，按模块查阅即可。桌面客户端支持 Windows 和 macOS。", "Set up Xboard on Windows or macOS, connect to databases and work with remote servers.") }}</p>
    <div class="doc-nav">
      <aside>
        <a href="#install">{{ t("安装", "Installation") }}</a>
        <a href="#connect">{{ t("新建连接", "New connections") }}</a>
        <a href="#database">{{ t("数据库工作台", "Database workspace") }}</a>
        <a href="#redis">Redis</a>
        <a href="#ssh">{{ t("SSH 与文件", "SSH and files") }}</a>
        <a href="#ai">{{ t("配置与使用 AI", "AI setup") }}</a>
        <a href="#settings">{{ t("外观与托盘", "Appearance and tray") }}</a>
        <a href="#cloud">{{ t("账号与同步", "Accounts and sync") }}</a>
      </aside>
      <div class="card-list">
        <article id="install" class="card">
          <h2>{{ t("安装", "Installation") }}</h2>
          <p>{{ t("在官网点击「下载」，选择适合你系统的安装包。", "Select Download on the home page and choose your operating system.") }}</p>
          <h3>{{ t("安装步骤", "Install the app") }}</h3>
          <ul>
            <li>{{ t("Windows 用户运行安装程序，按提示完成安装。", "On Windows, run the installer and follow the prompts.") }}</li>
            <li>{{ t("macOS 用户打开 dmg，把", "On macOS, open the DMG and drag ") }} <strong>Xboard.app</strong> {{ t("拖进「应用程序」。", " to Applications.") }}</li>
            <li>{{ t("首次打开若提示「未验证开发者」，请在 Finder 中右键应用选择「打开」，确认后再启动。", "If macOS cannot verify the developer, check that the download is from a trusted source before opening it in Finder.") }}</li>
            <li>{{ t("也可到「系统设置 → 隐私与安全性」中允许本次打开。", "Review the app in System Settings → Privacy & Security.") }}</li>
          </ul>
          <p>{{ t("连接配置、查询历史和主题都保存在本机。卸载应用不会自动删除这些数据；换电脑请先登录账号并同步连接，或自行备份。", "Connections, query history and themes are stored locally. Back up your data before changing computers.") }}</p>
        </article>

        <article id="connect" class="card">
          <h2>{{ t("新建连接", "New connections") }}</h2>
          <p>{{ t("首页、数据库页或 SSH 页点击「新建」。第一步按类型选择，", "Select New on the home, database or SSH page. ") }}<strong>{{ t("上面是数据库", "Database connections appear at the top") }}</strong>，<strong>{{ t("下面是服务器", "Servers appear below") }}</strong>。</p>
          <h3>{{ t("数据库", "Databases") }}</h3>
          <ul>
            <li>{{ t("可直接连接并浏览：MySQL、MariaDB、Redis、SQLite。", "Connect to MySQL, MariaDB, Redis and SQLite.") }}</li>
            <li>{{ t("可先保存配置、后续开放在线浏览：PostgreSQL、SQL Server、Oracle、MongoDB。", "You can also save PostgreSQL, SQL Server, Oracle and MongoDB connections.") }}</li>
            <li>{{ t("支持填写主机、端口、账号、默认库；SQLite 选择本地文件或新建库文件。", "Enter a host, port, username and default database. For SQLite, open or create a local file.") }}</li>
            <li>{{ t("也可用 URI，例如", "You can also paste a URI such as ") }} <code>mysql://root:pass@127.0.0.1:3306/db</code> {{ t("或", " or ") }} <code>redis://:pass@127.0.0.1:6379/0</code>。</li>
          </ul>
          <h3>{{ t("服务器", "Servers") }}</h3>
          <ul>
            <li>{{ t("SSH：终端 + 远程文件。", "SSH opens a terminal and remote file browser.") }}</li>
            <li>{{ t("SSH 隧道：把远端端口映射到本机，给数据库等服务走隧道。", "Use SSH tunnels to forward remote ports to local services.") }}</li>
            <li>{{ t("RDP / Telnet / 串口：保存后按类型打开。", "Save and open RDP, Telnet or serial sessions.") }}</li>
          </ul>
          <p>{{ t("未登录时连接只存在本机。登录后可主动上传、拉取或双向同步，不会在你未操作时把密码发到云端。", "Guest connections stay local. After signing in, you can sync connections with your account.") }}</p>
        </article>

        <article id="database" class="card">
          <h2>{{ t("数据库工作台", "Database workspace") }}</h2>
          <p>{{ t("打开「数据库」，单击连接即可连上。左侧树可展开库、表、视图和例程；双击表会在新标签里查数据。", "Select a connection, expand the schema tree and double-click a table to open rows in a new tab.") }}</p>
          <ul>
            <li>{{ t("SQL 编辑器支持执行、格式化；结果表可翻页、导出 CSV / Excel，右键复制行、生成 INSERT / UPDATE。", "Run or format SQL, page through results, export CSV or Excel and generate INSERT or UPDATE statements from rows.") }}</li>
            <li>{{ t("点列头可查看字段类型和注释；行号列为 #。", "Select a column header to inspect its type and comment. The # column contains row numbers.") }}</li>
            <li>{{ t("EXPLAIN 以表格 + JSON 展示执行计划。", "EXPLAIN shows plans in a table and as JSON.") }}</li>
            <li>{{ t("「查询记录」在独立标签中打开，每页 20 条，可回填或再跑。", "Query history shows 20 entries per page. Reopen or rerun any query.") }}</li>
            <li>{{ t("表设计页可改字段并复制建表 SQL。", "Edit fields and copy the CREATE TABLE statement in the designer.") }}</li>
            <li>{{ t("连接右键：打开 / 关闭、查看、编辑、复制地址、删除。", "Right-click connections to open, close, inspect, edit, copy the address or delete.") }}</li>
          </ul>
        </article>

        <article id="redis" class="card">
          <h2>Redis</h2>
          <p>{{ t("选择 Redis 连接后，可浏览库和 key、查看 TTL、改值、执行命令。AI 助手可结合当前库上下文生成 SCAN、TTL 等只读命令；写操作需要你确认后再执行。", "Browse keys, view TTLs, edit values and run Redis commands. The assistant can propose SCAN and TTL commands. Confirm writes before running them.") }}</p>
        </article>

        <article id="ssh" class="card">
          <h2>{{ t("SSH 与文件", "SSH and files") }}</h2>
          <p>{{ t("在「SSH」页连接主机。已连接时可在顶部切换「终端 / 文件 / AI」。", "Connect to a host in SSH and switch between two views.") }}</p>
          <h3>{{ t("终端", "Terminal") }}</h3>
          <p>{{ t("完整 PTY。复制用 ⌘C / Ctrl+C；按住 ⌘ 或 Ctrl 点击链接可跳转。", "Use a full PTY with platform keyboard shortcuts for copy and paste.") }}</p>
          <h3>{{ t("文件浏览器", "File browser") }}</h3>
          <p>{{ t("浏览远程目录，支持上传、下载、新建文件夹。对文件或文件夹右键：", "Browse remote directories, upload and download files and create folders.") }}</p>
          <ul>
            <li>{{ t("文件：下载、复制路径 / 名称、重命名、修改权限、删除。", "Right-click files to download, copy a path or name, rename or delete.") }}</li>
            <li>{{ t("文件夹：打开、下载整个目录、在此新建、上传到此目录、重命名、权限、删除（含子内容，需确认）。", "Right-click folders to open, download a directory or create items inside it.") }}</li>
            <li>{{ t("空白处：刷新、新建文件夹、上传、复制当前路径。", "Right-click an empty area to refresh, create folders or upload files.") }}</li>
          </ul>
          <p>{{ t("连接列表同样支持右键打开、关闭、查看和编辑。", "Right-click a connection to open, close, inspect or edit it.") }}</p>
        </article>

        <article id="ai" class="card">
          <h2>{{ t("配置与使用 AI", "AI setup") }}</h2>
          <p>{{ t("打开「设置 → AI 助手」，选择 DeepSeek、OpenAI、通义千问或自定义兼容 OpenAI Chat Completions 的服务，填写 Base URL、模型和 API Key，点「保存配置」。可用「测试连接」确认 Key 是否可用。", "Open Settings → AI Assistant, choose a provider and enter your API key.") }}</p>
          <ul>
            <li>{{ t("数据库、Redis、SSH 工作区以及首页都可以打开助手。", "Open the assistant from the database, Redis or SSH workspace.") }}</li>
            <li>{{ t("Ask 偏讲解；Agent 会自动跑只读 SQL 或巡检命令，再用真实结果回答。", "Use Ask for explanations and Agent for task assistance.") }}</li>
            <li>{{ t("写操作（INSERT / UPDATE / DELETE、危险 shell）不会自动执行，需你在卡片上点「执行」。", "Review writes such as INSERT or UPDATE and select Run to confirm.") }}</li>
            <li>{{ t("执行过程中可点暂停；界面会显示「已暂停」，不再等待后续结果。", "Select Pause to stop waiting for results.") }}</li>
            <li>{{ t("输入", "Type ") }} <code>@</code> {{ t("可引用当前库里的表名作为上下文。", " to reference a table from the current database.") }}</li>
          </ul>
          <p>{{ t("Key 保存在本机设置中。请使用自己的供应商额度，Xboard 不代为计费。", "API keys are saved locally. Usage is billed by your provider.") }}</p>
        </article>

        <article id="settings" class="card">
          <h2>{{ t("外观与托盘", "Appearance and tray") }}</h2>
          <ul>
            <li><strong>{{ t("主题模式", "Theme") }}</strong>{{ t("：浅色、暗色或跟随系统。", " — Light, dark or system.") }}</li>
            <li><strong>{{ t("主题配色", "Accent") }}</strong>{{ t("：按钮、开关和选中态的强调色，侧栏 Logo 会跟着变。", " — Choose a color for buttons, switches and selected items.") }}</li>
            <li><strong>{{ t("导航布局", "Navigation") }}</strong>{{ t("：侧边栏或顶部菜单。", " — Use a sidebar or top menu.") }}</li>
            <li><strong>{{ t("启用系统托盘", "System tray") }}</strong>{{ t("：在 macOS 菜单栏显示图标，开关立即生效。", " — Show a menu bar icon on macOS.") }}</li>
            <li><strong>{{ t("关闭时最小化到托盘", "Minimize to tray") }}</strong>{{ t("：点关闭会隐藏窗口，应用继续在后台；左键托盘或点程序坞可恢复，右键可退出。", " — Closing hides the window. Restore it from the tray or Dock, or right-click to quit.") }}</li>
            <li><strong>{{ t("开机自启动", "Launch at login") }}</strong>{{ t("：登录 macOS 后自动打开 Xboard（写入用户登录项）。", " — Start Xboard automatically when you sign in to macOS.") }}</li>
          </ul>
        </article>

        <article id="cloud" class="card">
          <h2>{{ t("账号与同步", "Accounts and sync") }}</h2>
          <p>{{ t("左下角头像可注册 / 登录。登录后连接可同步到云端，换电脑也能继续用。", "Use the profile menu to register or sign in and sync connections across devices.") }}</p>
          <ul>
            <li>{{ t("同步连接：本机与云端双向合并。", "Sync merges local and remote connections.") }}</li>
            <li>{{ t("上传：把本机连接推到云端。", "Upload sends local connections to the server.") }}</li>
            <li>{{ t("拉取：用云端覆盖/合并到本机。", "Download merges or replaces local data with the server copy.") }}</li>
            <li>{{ t("退出登录不会删除本机已有连接。", "Signing out keeps existing local connections.") }}</li>
          </ul>
        </article>

        <article id="feedback" class="card">
          <h2>{{ t("问题反馈", "Feedback") }}</h2>
          <p>{{ t("遇到问题或有功能建议？请告诉我们你的系统、客户端版本和复现步骤。", "Include your operating system, app version and steps to reproduce the issue.") }}</p>
          <router-link to="/feedback">{{ t('提交反馈','Send feedback') }} →</router-link>
        </article>
      </div>
    </div>
  </main>
</template>
