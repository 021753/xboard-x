use super::*;

pub(super) const MODULES: &[ModuleDef] = &[
    // ── Web 服务器 ──
    ModuleDef {
        id: "apache",
        name: "Apache",
        category: "web",
        description: "经典开源 Apache HTTP 服务器（httpd）",
        website: "https://httpd.apache.org",
        is_service: true,
        default_port: Some(8082),
        bin_name: "httpd.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "2.4.63",
                url_win: "https://www.apachelounge.com/download/VS17/binaries/httpd-2.4.63-250207-win64-VS17.zip",
            },
            VersionDef {
                version: "2.4.62",
                url_win: "https://www.apachelounge.com/download/VS17/binaries/httpd-2.4.62-240904-win64-VS17.zip",
            },
        ],
    },
    ModuleDef {
        id: "caddy",
        name: "Caddy",
        category: "web",
        description: "自带自动 HTTPS 的现代 Web 服务器",
        website: "https://caddyserver.com",
        is_service: true,
        default_port: Some(8088),
        bin_name: "caddy.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "2.9.1",
                url_win: "https://github.com/caddyserver/caddy/releases/download/v2.9.1/caddy_2.9.1_windows_amd64.zip",
            },
            VersionDef {
                version: "2.8.4",
                url_win: "https://github.com/caddyserver/caddy/releases/download/v2.8.4/caddy_2.8.4_windows_amd64.zip",
            },
        ],
    },
    ModuleDef {
        id: "frankenphp",
        name: "FrankenPHP",
        category: "web",
        description: "基于 Caddy 的现代化高性能 PHP 应用服务器",
        website: "https://frankenphp.dev",
        is_service: true,
        default_port: Some(8085),
        bin_name: "frankenphp.exe",
        has_config: true,
        single_exe: true,
        versions: &[
            VersionDef {
                version: "1.4.4",
                url_win: "https://github.com/php/frankenphp/releases/download/v1.4.4/frankenphp-windows-x86_64.exe",
            },
            VersionDef {
                version: "1.3.6",
                url_win: "https://github.com/php/frankenphp/releases/download/v1.3.6/frankenphp-windows-x86_64.exe",
            },
        ],
    },
    ModuleDef {
        id: "http-serve",
        name: "Http Serve",
        category: "web",
        description: "轻量本地静态文件 HTTP 服务器（miniserve :8089）",
        website: "https://github.com/svenstaro/miniserve",
        is_service: true,
        default_port: Some(8089),
        bin_name: "miniserve.exe",
        has_config: false,
        single_exe: true,
        versions: &[
            VersionDef {
                version: "0.29.0",
                url_win: "https://github.com/svenstaro/miniserve/releases/download/v0.29.0/miniserve-0.29.0-x86_64-pc-windows-msvc.exe",
            },
            VersionDef {
                version: "0.28.0",
                url_win: "https://github.com/svenstaro/miniserve/releases/download/v0.28.0/miniserve-0.28.0-x86_64-pc-windows-msvc.exe",
            },
        ],
    },
    ModuleDef {
        id: "nginx",
        name: "Nginx",
        category: "web",
        description: "高性能 HTTP 与反向代理服务器",
        website: "https://nginx.org/en/download.html",
        is_service: true,
        default_port: Some(8080),
        bin_name: "nginx.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "1.28.0",
                url_win: "https://nginx.org/download/nginx-1.28.0.zip",
            },
            VersionDef {
                version: "1.26.3",
                url_win: "https://nginx.org/download/nginx-1.26.3.zip",
            },
            VersionDef {
                version: "1.24.0",
                url_win: "https://nginx.org/download/nginx-1.24.0.zip",
            },
        ],
    },
    ModuleDef {
        id: "tomcat",
        name: "Tomcat",
        category: "web",
        description: "Apache Java Servlet 与 JSP 容器",
        website: "https://tomcat.apache.org",
        is_service: true,
        default_port: Some(8081),
        bin_name: "catalina.bat",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "10.1.39",
                url_win: "https://archive.apache.org/dist/tomcat/tomcat-10/v10.1.39/bin/apache-tomcat-10.1.39-windows-x64.zip",
            },
            VersionDef {
                version: "9.0.102",
                url_win: "https://archive.apache.org/dist/tomcat/tomcat-9/v9.0.102/bin/apache-tomcat-9.0.102-windows-x64.zip",
            },
        ],
    },
    // ── 数据库服务器 ──
    ModuleDef {
        id: "mysql",
        name: "MySQL",
        category: "database",
        description: "开源关系型数据库管理系统",
        website: "https://dev.mysql.com/downloads/mysql/",
        is_service: true,
        default_port: Some(3306),
        bin_name: "mysqld.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "9.2.0",
                url_win: "https://cdn.mysql.com/archives/mysql-9.2/mysql-9.2.0-winx64.zip",
            },
            VersionDef {
                version: "9.1.0",
                url_win: "https://cdn.mysql.com/archives/mysql-9.1/mysql-9.1.0-winx64.zip",
            },
            VersionDef {
                version: "8.4.4",
                url_win: "https://cdn.mysql.com/archives/mysql-8.4/mysql-8.4.4-winx64.zip",
            },
            VersionDef {
                version: "8.0.41",
                url_win: "https://cdn.mysql.com/archives/mysql-8.0/mysql-8.0.41-winx64.zip",
            },
            VersionDef {
                version: "8.0.29",
                url_win: "https://repo.huaweicloud.com/mysql/Downloads/MySQL-8.0/mysql-8.0.29-winx64.zip",
            },
            VersionDef {
                version: "8.0.28",
                url_win: "https://repo.huaweicloud.com/mysql/Downloads/MySQL-8.0/mysql-8.0.28-winx64.zip",
            },
            VersionDef {
                version: "5.7.44",
                url_win: "https://cdn.mysql.com/archives/mysql-5.7/mysql-5.7.44-winx64.zip",
            },
            VersionDef {
                version: "5.7.38",
                url_win: "https://repo.huaweicloud.com/mysql/Downloads/MySQL-5.7/mysql-5.7.38-winx64.zip",
            },
            VersionDef {
                version: "5.6.51",
                url_win: "https://repo.huaweicloud.com/mysql/Downloads/MySQL-5.6/mysql-5.6.51-winx64.zip",
            },
            VersionDef {
                version: "5.5.62",
                url_win: "https://repo.huaweicloud.com/mysql/Downloads/MySQL-5.5/mysql-5.5.62-winx64.zip",
            },
        ],
    },
    ModuleDef {
        id: "mariadb",
        name: "MariaDB",
        category: "database",
        description: "MySQL 社区分支关系型数据库",
        website: "https://mariadb.org/download/",
        is_service: true,
        default_port: Some(3307),
        bin_name: "mariadbd.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "11.7.2",
                url_win: "https://archive.mariadb.org/mariadb-11.7.2/winx64-packages/mariadb-11.7.2-winx64.zip",
            },
            VersionDef {
                version: "11.4.5",
                url_win: "https://archive.mariadb.org/mariadb-11.4.5/winx64-packages/mariadb-11.4.5-winx64.zip",
            },
            VersionDef {
                version: "11.4.4",
                url_win: "https://archive.mariadb.org/mariadb-11.4.4/winx64-packages/mariadb-11.4.4-winx64.zip",
            },
            VersionDef {
                version: "10.11.11",
                url_win: "https://archive.mariadb.org/mariadb-10.11.11/winx64-packages/mariadb-10.11.11-winx64.zip",
            },
            VersionDef {
                version: "10.6.21",
                url_win: "https://archive.mariadb.org/mariadb-10.6.21/winx64-packages/mariadb-10.6.21-winx64.zip",
            },
            VersionDef {
                version: "10.5.28",
                url_win: "https://archive.mariadb.org/mariadb-10.5.28/winx64-packages/mariadb-10.5.28-winx64.zip",
            },
        ],
    },
    ModuleDef {
        id: "postgresql",
        name: "PostgreSQL",
        category: "database",
        description: "功能强大的开源对象关系型数据库",
        website: "https://www.postgresql.org",
        is_service: true,
        default_port: Some(5432),
        bin_name: "postgres.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "17.4",
                url_win: "https://get.enterprisedb.com/postgresql/postgresql-17.4-1-windows-x64-binaries.zip",
            },
            VersionDef {
                version: "17.2",
                url_win: "https://get.enterprisedb.com/postgresql/postgresql-17.2-1-windows-x64-binaries.zip",
            },
            VersionDef {
                version: "16.8",
                url_win: "https://get.enterprisedb.com/postgresql/postgresql-16.8-1-windows-x64-binaries.zip",
            },
            VersionDef {
                version: "16.6",
                url_win: "https://get.enterprisedb.com/postgresql/postgresql-16.6-1-windows-x64-binaries.zip",
            },
            VersionDef {
                version: "15.12",
                url_win: "https://get.enterprisedb.com/postgresql/postgresql-15.12-1-windows-x64-binaries.zip",
            },
            VersionDef {
                version: "14.17",
                url_win: "https://get.enterprisedb.com/postgresql/postgresql-14.17-1-windows-x64-binaries.zip",
            },
        ],
    },
    ModuleDef {
        id: "mongodb",
        name: "MongoDB",
        category: "database",
        description: "流行开源文档型 NoSQL 数据库",
        website: "https://www.mongodb.com/try/download/community",
        is_service: true,
        default_port: Some(27017),
        bin_name: "mongod.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "8.0.5",
                url_win: "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-8.0.5.zip",
            },
            VersionDef {
                version: "8.0.4",
                url_win: "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-8.0.4.zip",
            },
            VersionDef {
                version: "7.0.17",
                url_win: "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-7.0.17.zip",
            },
            VersionDef {
                version: "6.0.20",
                url_win: "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-6.0.20.zip",
            },
            VersionDef {
                version: "5.0.31",
                url_win: "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-5.0.31.zip",
            },
        ],
    },
    ModuleDef {
        id: "neo4j",
        name: "Neo4j",
        category: "database",
        description: "高性能原生图数据库（HTTP :7474 / Bolt :7687）",
        website: "https://neo4j.com/download-center/",
        is_service: true,
        default_port: Some(7474),
        bin_name: "neo4j.bat",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "5.26.4",
                url_win: "https://dist.neo4j.org/neo4j-community-5.26.4-windows.zip",
            },
            VersionDef {
                version: "5.25.1",
                url_win: "https://dist.neo4j.org/neo4j-community-5.25.1-windows.zip",
            },
            VersionDef {
                version: "5.24.2",
                url_win: "https://dist.neo4j.org/neo4j-community-5.24.2-windows.zip",
            },
            VersionDef {
                version: "5.23.0",
                url_win: "https://dist.neo4j.org/neo4j-community-5.23.0-windows.zip",
            },
            VersionDef {
                version: "5.20.0",
                url_win: "https://dist.neo4j.org/neo4j-community-5.20.0-windows.zip",
            },
        ],
    },
    ModuleDef {
        id: "qdrant",
        name: "Qdrant",
        category: "database",
        description: "AI 应用专用高性能向量搜索引擎（:6333）",
        website: "https://qdrant.tech",
        is_service: true,
        default_port: Some(6333),
        bin_name: "qdrant.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "1.13.4",
                url_win: "https://github.com/qdrant/qdrant/releases/download/v1.13.4/qdrant-x86_64-pc-windows-msvc.zip",
            },
            VersionDef {
                version: "1.13.2",
                url_win: "https://github.com/qdrant/qdrant/releases/download/v1.13.2/qdrant-x86_64-pc-windows-msvc.zip",
            },
            VersionDef {
                version: "1.12.6",
                url_win: "https://github.com/qdrant/qdrant/releases/download/v1.12.6/qdrant-x86_64-pc-windows-msvc.zip",
            },
            VersionDef {
                version: "1.11.5",
                url_win: "https://github.com/qdrant/qdrant/releases/download/v1.11.5/qdrant-x86_64-pc-windows-msvc.zip",
            },
            VersionDef {
                version: "1.10.1",
                url_win: "https://github.com/qdrant/qdrant/releases/download/v1.10.1/qdrant-x86_64-pc-windows-msvc.zip",
            },
        ],
    },
    // ── 缓存 & 消息队列 ──
    ModuleDef {
        id: "redis",
        name: "Redis",
        category: "cache_mq",
        description: "高性能内存键值数据库与缓存",
        website: "https://redis.io",
        is_service: true,
        default_port: Some(6379),
        bin_name: "redis-server.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "8.12.1",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/8.12.1/Redis-8.12.1-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "8.10.3",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/8.10.3/Redis-8.10.3-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "8.8.3",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/8.8.3/Redis-8.8.3-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "8.6.7",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/8.6.7/Redis-8.6.7-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "8.4.7",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/8.4.7/Redis-8.4.7-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "8.2.10",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/8.2.10/Redis-8.2.10-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "8.0.6",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/8.0.6/Redis-8.0.6-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "7.4.11",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/7.4.11/Redis-7.4.11-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "7.4.0",
                url_win: "https://gitee.com/redis-windows/redis-windows/releases/download/7.4.0/Redis-7.4.0-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "7.2.16",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/7.2.16/Redis-7.2.16-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "7.2.5",
                url_win: "https://gitee.com/redis-windows/redis-windows/releases/download/7.2.5/Redis-7.2.5-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "7.0.15",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/7.0.15/Redis-7.0.15-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "6.2.24",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/6.2.24/Redis-6.2.24-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "6.0.20",
                url_win: "https://github.com/redis-windows/redis-windows/releases/download/6.0.20/Redis-6.0.20-Windows-x64-msys2.zip",
            },
            VersionDef {
                version: "5.0.14.1",
                url_win: "https://github.com/tporadowski/redis/releases/download/v5.0.14.1/Redis-x64-5.0.14.1.zip",
            },
        ],
    },
    ModuleDef {
        id: "memcached",
        name: "Memcached",
        category: "cache_mq",
        description: "轻量高速分布式内存对象缓存系统",
        website: "https://memcached.org",
        is_service: true,
        default_port: Some(11211),
        bin_name: "memcached.exe",
        has_config: true,
        single_exe: false,
        versions: &[VersionDef {
            version: "1.6.8",
            url_win: "https://github.com/nono303/memcached/releases/download/1.6.8/memcached-1.6.8-win64.zip",
        }],
    },
    ModuleDef {
        id: "rabbitmq",
        name: "RabbitMQ",
        category: "cache_mq",
        description: "企业级 AMQP 消息队列中间件（需先装 Erlang）",
        website: "https://www.rabbitmq.com",
        is_service: true,
        default_port: Some(5672),
        bin_name: "rabbitmq-server.bat",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "4.0.7",
                url_win: "https://github.com/rabbitmq/rabbitmq-server/releases/download/v4.0.7/rabbitmq-server-windows-4.0.7.zip",
            },
            VersionDef {
                version: "3.13.7",
                url_win: "https://github.com/rabbitmq/rabbitmq-server/releases/download/v3.13.7/rabbitmq-server-windows-3.13.7.zip",
            },
        ],
    },
    // ── 语言 & 运行时 ──
    ModuleDef {
        id: "node",
        name: "Node.js",
        category: "runtime",
        description: "JavaScript 运行时环境（含 npm）",
        website: "https://nodejs.org",
        is_service: false,
        default_port: None,
        bin_name: "node.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "22.14.0",
                url_win: "https://nodejs.org/dist/v22.14.0/node-v22.14.0-win-x64.zip",
            },
            VersionDef {
                version: "20.19.0",
                url_win: "https://nodejs.org/dist/v20.19.0/node-v20.19.0-win-x64.zip",
            },
            VersionDef {
                version: "18.20.7",
                url_win: "https://nodejs.org/dist/v18.20.7/node-v18.20.7-win-x64.zip",
            },
        ],
    },
    ModuleDef {
        id: "java",
        name: "Java",
        category: "runtime",
        description: "OpenJDK 开发工具包（支持 JDK 8 / 11 / 17 / 21 / 25）",
        website: "https://dragonwell-jdk.io",
        is_service: false,
        default_port: None,
        bin_name: "java.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "25.0.5.1",
                url_win: "https://dragonwell.oss-cn-shanghai.aliyuncs.com/25.0.5.1.6%2B2/Alibaba_Dragonwell_Standard_25.0.5.1.6.2_x64_windows.zip",
            },
            VersionDef {
                version: "21.0.13",
                url_win: "https://dragonwell.oss-cn-shanghai.aliyuncs.com/21.0.13.1.14%2B2/Alibaba_Dragonwell_Standard_21.0.13.1.14.2_x64_windows.zip",
            },
            VersionDef {
                version: "17.0.21",
                url_win: "https://dragonwell.oss-cn-shanghai.aliyuncs.com/17.0.21.1.22%2B2/Alibaba_Dragonwell_Standard_17.0.21.1.22.2_x64_windows.zip",
            },
            VersionDef {
                version: "11.0.33",
                url_win: "https://dragonwell.oss-cn-shanghai.aliyuncs.com/11.0.33.1.29%2B1/Alibaba_Dragonwell_Standard_11.0.33.1.29.1_x64_windows.zip",
            },
            VersionDef {
                version: "8.0.514",
                url_win: "https://dragonwell.oss-cn-shanghai.aliyuncs.com/8.31.30/Alibaba_Dragonwell_Standard_8.31.30_x64_windows.zip",
            },
        ],
    },
    ModuleDef {
        id: "golang",
        name: "Go",
        category: "runtime",
        description: "Google 开源编译型编程语言",
        website: "https://go.dev/dl/",
        is_service: false,
        default_port: None,
        bin_name: "go.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "1.24.1",
                url_win: "https://go.dev/dl/go1.24.1.windows-amd64.zip",
            },
            VersionDef {
                version: "1.23.7",
                url_win: "https://go.dev/dl/go1.23.7.windows-amd64.zip",
            },
            VersionDef {
                version: "1.22.12",
                url_win: "https://go.dev/dl/go1.22.12.windows-amd64.zip",
            },
        ],
    },
    ModuleDef {
        id: "python",
        name: "Python",
        category: "runtime",
        description: "通用脚本与 AI 开发语言运行时",
        website: "https://www.python.org/downloads/",
        is_service: false,
        default_port: None,
        bin_name: "python.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "3.13.2",
                url_win: "https://www.python.org/ftp/python/3.13.2/python-3.13.2-embed-amd64.zip",
            },
            VersionDef {
                version: "3.12.9",
                url_win: "https://www.python.org/ftp/python/3.12.9/python-3.12.9-embed-amd64.zip",
            },
            VersionDef {
                version: "3.11.9",
                url_win: "https://www.python.org/ftp/python/3.11.9/python-3.11.9-embed-amd64.zip",
            },
        ],
    },
    ModuleDef {
        id: "php",
        name: "PHP",
        category: "runtime",
        description: "流行 Web 服务端脚本语言（NTS x64）",
        website: "https://windows.php.net",
        is_service: false,
        default_port: None,
        bin_name: "php.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "8.4.4",
                url_win: "https://windows.php.net/downloads/releases/archives/php-8.4.4-nts-Win32-vs17-x64.zip",
            },
            VersionDef {
                version: "8.3.17",
                url_win: "https://windows.php.net/downloads/releases/archives/php-8.3.17-nts-Win32-vs17-x64.zip",
            },
        ],
    },
    ModuleDef {
        id: "bun",
        name: "Bun",
        category: "runtime",
        description: "极速一体化 JavaScript / TypeScript 运行时",
        website: "https://bun.sh",
        is_service: false,
        default_port: None,
        bin_name: "bun.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "1.2.5",
                url_win: "https://github.com/oven-sh/bun/releases/download/bun-v1.2.5/bun-windows-x64.zip",
            },
            VersionDef {
                version: "1.1.45",
                url_win: "https://github.com/oven-sh/bun/releases/download/bun-v1.1.45/bun-windows-x64.zip",
            },
        ],
    },
    ModuleDef {
        id: "deno",
        name: "Deno",
        category: "runtime",
        description: "安全现代的 TypeScript / JavaScript 运行时",
        website: "https://deno.com",
        is_service: false,
        default_port: None,
        bin_name: "deno.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "2.2.4",
                url_win: "https://github.com/denoland/deno/releases/download/v2.2.4/deno-x86_64-pc-windows-msvc.zip",
            },
            VersionDef {
                version: "2.1.10",
                url_win: "https://github.com/denoland/deno/releases/download/v2.1.10/deno-x86_64-pc-windows-msvc.zip",
            },
        ],
    },
    ModuleDef {
        id: "dotnet",
        name: ".NET",
        category: "runtime",
        description: "Microsoft 跨平台 .NET SDK 与运行时",
        website: "https://dotnet.microsoft.com",
        is_service: false,
        default_port: None,
        bin_name: "dotnet.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "9.0.201",
                url_win: "https://builds.dotnet.microsoft.com/dotnet/Sdk/9.0.201/dotnet-sdk-9.0.201-win-x64.zip",
            },
            VersionDef {
                version: "8.0.407",
                url_win: "https://builds.dotnet.microsoft.com/dotnet/Sdk/8.0.407/dotnet-sdk-8.0.407-win-x64.zip",
            },
        ],
    },
    ModuleDef {
        id: "gradle",
        name: "Gradle",
        category: "runtime",
        description: "JVM / Android 现代化自动化构建工具",
        website: "https://gradle.org/releases/",
        is_service: false,
        default_port: None,
        bin_name: "gradle.bat",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "8.13",
                url_win: "https://services.gradle.org/distributions/gradle-8.13-bin.zip",
            },
            VersionDef {
                version: "8.12.1",
                url_win: "https://services.gradle.org/distributions/gradle-8.12.1-bin.zip",
            },
        ],
    },
    ModuleDef {
        id: "erlang",
        name: "Erlang",
        category: "runtime",
        description: "高并发分布式函数式语言运行时（RabbitMQ 依赖）",
        website: "https://www.erlang.org/downloads",
        is_service: false,
        default_port: None,
        bin_name: "erl.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "27.3",
                url_win: "https://github.com/erlang/otp/releases/download/OTP-27.3/otp_win64_27.3.zip",
            },
            VersionDef {
                version: "26.2.5",
                url_win: "https://github.com/erlang/otp/releases/download/OTP-26.2.5/otp_win64_26.2.5.zip",
            },
        ],
    },
    ModuleDef {
        id: "flutter",
        name: "Flutter",
        category: "runtime",
        description: "Google 跨平台 UI 开发框架 SDK",
        website: "https://flutter.dev",
        is_service: false,
        default_port: None,
        bin_name: "flutter.bat",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "3.29.2",
                url_win: "https://storage.googleapis.com/flutter_infra_release/releases/stable/windows/flutter_windows_3.29.2-stable.zip",
            },
            VersionDef {
                version: "3.27.4",
                url_win: "https://storage.googleapis.com/flutter_infra_release/releases/stable/windows/flutter_windows_3.27.4-stable.zip",
            },
        ],
    },
    ModuleDef {
        id: "perl",
        name: "Perl",
        category: "runtime",
        description: "Strawberry Perl 便携版脚本运行时",
        website: "https://strawberryperl.com",
        is_service: false,
        default_port: None,
        bin_name: "perl.exe",
        has_config: false,
        single_exe: false,
        versions: &[VersionDef {
            version: "5.40.0.1",
            url_win: "https://github.com/StrawberryPerl/Perl-Dist-Strawberry/releases/download/SP_54001_64bit_UCRT/strawberry-perl-5.40.0.1-64bit-portable.zip",
        }],
    },
    ModuleDef {
        id: "ruby",
        name: "Ruby",
        category: "runtime",
        description: "简洁优雅的面向对象动态脚本语言",
        website: "https://rubyinstaller.org",
        is_service: false,
        default_port: None,
        bin_name: "ruby.exe",
        has_config: false,
        single_exe: false,
        versions: &[VersionDef {
            version: "3.3.7",
            url_win: "https://github.com/oneclick/rubyinstaller2/releases/download/RubyInstaller-3.3.7-1/rubyinstaller-3.3.7-1-x64.7z",
        }],
    },
    ModuleDef {
        id: "rust",
        name: "Rust",
        category: "runtime",
        description: "高性能内存安全系统编程语言（rustup 引导器）",
        website: "https://www.rust-lang.org",
        is_service: false,
        default_port: None,
        bin_name: "rustup-init.exe",
        has_config: false,
        single_exe: true,
        versions: &[VersionDef {
            version: "rustup",
            url_win: "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe",
        }],
    },
    ModuleDef {
        id: "git",
        name: "Git",
        category: "runtime",
        description: "分布式版本控制系统（支持在线编辑全局 .gitconfig）",
        website: "https://git-scm.com",
        is_service: false,
        default_port: None,
        bin_name: "git.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "2.49.0",
                url_win: "https://github.com/git-for-windows/git/releases/download/v2.49.0.windows.1/MinGit-2.49.0-64-bit.zip",
            },
            VersionDef {
                version: "2.48.1",
                url_win: "https://github.com/git-for-windows/git/releases/download/v2.48.1.windows.1/MinGit-2.48.1-64-bit.zip",
            },
            VersionDef {
                version: "2.47.1",
                url_win: "https://github.com/git-for-windows/git/releases/download/v2.47.1.windows.2/MinGit-2.47.1.2-64-bit.zip",
            },
        ],
    },
    ModuleDef {
        id: "zig",
        name: "Zig",
        category: "runtime",
        description: "现代轻量级系统编程语言与 C/C++ 工具链",
        website: "https://ziglang.org/download/",
        is_service: false,
        default_port: None,
        bin_name: "zig.exe",
        has_config: false,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "0.14.0",
                url_win: "https://ziglang.org/download/0.14.0/zig-windows-x86_64-0.14.0.zip",
            },
            VersionDef {
                version: "0.13.0",
                url_win: "https://ziglang.org/download/0.13.0/zig-windows-x86_64-0.13.0.zip",
            },
        ],
    },
    // ── AI 编码 ──
    ModuleDef {
        id: "antigravity",
        name: "Antigravity CLI",
        category: "ai_coding",
        description: "Google Antigravity 命令行 AI 编程助手（agy）",
        website: "https://antigravity.google",
        is_service: false,
        default_port: None,
        bin_name: "agy",
        has_config: true,
        single_exe: false,
        versions: &[VersionDef {
            version: "latest",
            url_win: "npm:@google/antigravity",
        }],
    },
    ModuleDef {
        id: "claude-code",
        name: "Claude Code",
        category: "ai_coding",
        description: "Anthropic 官方终端 AI 编程代理（claude）",
        website: "https://docs.anthropic.com/en/docs/claude-code",
        is_service: false,
        default_port: None,
        bin_name: "claude",
        has_config: true,
        single_exe: false,
        versions: &[VersionDef {
            version: "latest",
            url_win: "npm:@anthropic-ai/claude-code",
        }],
    },
    ModuleDef {
        id: "codex",
        name: "Codex",
        category: "ai_coding",
        description: "OpenAI 官方命令行 AI 编程代理（codex）",
        website: "https://github.com/openai/codex",
        is_service: false,
        default_port: None,
        bin_name: "codex",
        has_config: true,
        single_exe: false,
        versions: &[VersionDef {
            version: "latest",
            url_win: "npm:@openai/codex",
        }],
    },
    ModuleDef {
        id: "copilot-cli",
        name: "GitHub Copilot CLI",
        category: "ai_coding",
        description: "GitHub 官方终端 AI 编程助手（copilot）",
        website: "https://github.com/features/copilot/cli",
        is_service: false,
        default_port: None,
        bin_name: "copilot",
        has_config: true,
        single_exe: false,
        versions: &[VersionDef {
            version: "latest",
            url_win: "npm:@github/copilot",
        }],
    },
    ModuleDef {
        id: "kimi",
        name: "Kimi",
        category: "ai_coding",
        description: "Moonshot Kimi Code 终端 AI 编程助手（kimi）",
        website: "https://code.kimi.com",
        is_service: false,
        default_port: None,
        bin_name: "kimi",
        has_config: true,
        single_exe: false,
        versions: &[VersionDef {
            version: "latest",
            url_win: "ps:irm https://code.kimi.com/kimi-code/install.ps1 | iex",
        }],
    },
    ModuleDef {
        id: "opencode",
        name: "OpenCode",
        category: "ai_coding",
        description: "开源多模型终端 AI 编程助手（opencode）",
        website: "https://opencode.ai",
        is_service: false,
        default_port: None,
        bin_name: "opencode",
        has_config: true,
        single_exe: false,
        versions: &[VersionDef {
            version: "latest",
            url_win: "npm:opencode-ai",
        }],
    },
    // ── 对象存储 ──
    ModuleDef {
        id: "minio",
        name: "MinIO",
        category: "storage",
        description: "兼容 S3 协议的高性能本地对象存储（控制台 :9001）",
        website: "https://min.io",
        is_service: true,
        default_port: Some(9000),
        bin_name: "minio.exe",
        has_config: true,
        single_exe: true,
        versions: &[
            VersionDef {
                version: "2025-04-22",
                url_win: "https://dl.minio.org.cn/server/minio/release/windows-amd64/minio.exe",
            },
            VersionDef {
                version: "2025-04-08",
                url_win: "https://dl.minio.org.cn/server/minio/release/windows-amd64/archive/minio.exe.RELEASE.2025-04-08T15-41-24Z",
            },
            VersionDef {
                version: "2025-03-12",
                url_win: "https://dl.minio.org.cn/server/minio/release/windows-amd64/archive/minio.exe.RELEASE.2025-03-12T18-04-18Z",
            },
            VersionDef {
                version: "2025-02-28",
                url_win: "https://dl.minio.org.cn/server/minio/release/windows-amd64/archive/minio.exe.RELEASE.2025-02-28T09-55-16Z",
            },
            VersionDef {
                version: "2025-02-07",
                url_win: "https://dl.minio.org.cn/server/minio/release/windows-amd64/archive/minio.exe.RELEASE.2025-02-07T23-21-09Z",
            },
        ],
    },
    ModuleDef {
        id: "rustfs",
        name: "RustFS",
        category: "storage",
        description: "Rust 编写的高性能 S3 兼容分布式对象存储",
        website: "https://rustfs.com",
        is_service: true,
        default_port: Some(9000),
        bin_name: "rustfs.exe",
        has_config: true,
        single_exe: false,
        versions: &[
            VersionDef {
                version: "1.0.7",
                url_win: "https://github.com/rustfs/rustfs/releases/download/1.0.7/rustfs-windows-x86_64-v1.0.7.zip",
            },
            VersionDef {
                version: "1.0.6",
                url_win: "https://github.com/rustfs/rustfs/releases/download/1.0.6/rustfs-windows-x86_64-v1.0.6.zip",
            },
        ],
    },
];

pub(super) fn find_module(id: &str) -> Result<&'static ModuleDef, String> {
    MODULES
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("不支持的软件模块: {id}"))
}

