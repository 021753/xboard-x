-- Xboard Web 数据库初始化脚本，适用于 MySQL 8。已有表保持不变。
-- 首次请求 API 时，后台会初始化管理员、套餐和应用配置。
SET NAMES utf8mb4;

CREATE DATABASE IF NOT EXISTS `xboard` DEFAULT CHARACTER SET utf8mb4;
USE `xboard`;

CREATE TABLE IF NOT EXISTS xb_community (
  id TINYINT UNSIGNED PRIMARY KEY COMMENT '官网配置单例',
  revision INT UNSIGNED NOT NULL DEFAULT 0 COMMENT '保存版本号',
  content MEDIUMTEXT NOT NULL COMMENT '仓库地址和交流群 JSON'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='官网社区设置';

CREATE TABLE IF NOT EXISTS xb_users (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '用户ID',
  username VARCHAR(120) NOT NULL UNIQUE COMMENT '登录用户名',
  password_hash VARCHAR(128) NOT NULL COMMENT '密码哈希值',
  salt VARCHAR(64) NOT NULL COMMENT '密码哈希盐值',
  nickname VARCHAR(64) DEFAULT NULL COMMENT '用户昵称',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '注册时间',
  role VARCHAR(16) NOT NULL DEFAULT 'user' COMMENT '账号角色，user为普通用户，admin为管理员',
  email VARCHAR(120) DEFAULT NULL COMMENT '绑定邮箱',
  status VARCHAR(16) NOT NULL DEFAULT 'active' COMMENT '账号状态，active表示正常',
  last_login_at DATETIME DEFAULT NULL COMMENT '最近登录时间',
  plan_slug VARCHAR(32) NOT NULL DEFAULT 'free' COMMENT '会员套餐标识，对应xb_plans.slug',
  plan_expires_at DATETIME DEFAULT NULL COMMENT '会员到期时间'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='用户账号与会员信息';

CREATE TABLE IF NOT EXISTS xb_sessions (
  token VARCHAR(64) PRIMARY KEY COMMENT '会话令牌',
  user_id BIGINT NOT NULL COMMENT '用户ID',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '登录时间',
  device_name VARCHAR(120) DEFAULT '' COMMENT '登录设备名称',
  platform VARCHAR(32) DEFAULT '' COMMENT '客户端平台',
  last_seen DATETIME DEFAULT NULL COMMENT '最近活跃时间',
  ip VARCHAR(64) DEFAULT '' COMMENT '登录IP地址',
  location VARCHAR(120) DEFAULT '' COMMENT 'IP归属地',
  INDEX idx_user (user_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='客户端登录会话';

CREATE TABLE IF NOT EXISTS xb_login_logs (
  id BIGINT AUTO_INCREMENT PRIMARY KEY COMMENT '日志ID',
  user_id BIGINT NOT NULL COMMENT '用户ID',
  action VARCHAR(32) NOT NULL DEFAULT 'login' COMMENT '操作类型，如login表示登录',
  device_name VARCHAR(120) DEFAULT '' COMMENT '设备名称',
  platform VARCHAR(32) DEFAULT '' COMMENT '客户端平台',
  ip VARCHAR(64) DEFAULT '' COMMENT '操作IP地址',
  location VARCHAR(120) DEFAULT '' COMMENT 'IP归属地',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '操作时间',
  INDEX idx_user_time (user_id, created_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='用户登录日志';

CREATE TABLE IF NOT EXISTS xb_connections (
  id VARCHAR(64) NOT NULL COMMENT '用户范围内的连接ID',
  user_id BIGINT NOT NULL COMMENT '所属用户ID',
  profile_type VARCHAR(32) NOT NULL COMMENT '连接类型',
  name VARCHAR(128) NOT NULL COMMENT '连接显示名称',
  host VARCHAR(255) NOT NULL COMMENT '目标主机地址',
  port INT NOT NULL COMMENT '目标端口号',
  username VARCHAR(128) DEFAULT '' COMMENT '连接用户名',
  password TEXT COMMENT '连接密码字段，V2同步时存放整条连接配置的密文',
  database_name TEXT COMMENT '目标数据库名称',
  redis_db BIGINT DEFAULT NULL COMMENT 'Redis逻辑库编号',
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP COMMENT '连接配置更新时间',
  PRIMARY KEY (user_id, id),
  INDEX idx_user (user_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='用户的云端连接配置';

CREATE TABLE IF NOT EXISTS xb_email_codes (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '验证码记录ID',
  email VARCHAR(120) NOT NULL COMMENT '接收邮箱',
  purpose VARCHAR(32) NOT NULL COMMENT '验证用途，register为注册，reset为重置密码',
  code_hash VARCHAR(128) NOT NULL COMMENT '验证码哈希值',
  expires_at DATETIME NOT NULL COMMENT '验证码失效时间',
  used_at DATETIME DEFAULT NULL COMMENT '使用时间，空值表示尚未使用',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '生成时间',
  attempts INT NOT NULL DEFAULT 0 COMMENT '验证尝试次数',
  INDEX idx_email_purpose (email, purpose),
  INDEX idx_created (created_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='邮箱验证码与验证记录';

CREATE TABLE IF NOT EXISTS xb_feedback (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '反馈ID',
  content TEXT NOT NULL COMMENT '反馈内容',
  contact VARCHAR(150) NOT NULL DEFAULT '' COMMENT '用户联系方式',
  image_url VARCHAR(2048) DEFAULT NULL COMMENT '反馈截图地址',
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP COMMENT '提交时间'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='用户反馈';

CREATE TABLE IF NOT EXISTS xb_ads (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '广告ID',
  title VARCHAR(120) NOT NULL COMMENT '广告标题',
  slot VARCHAR(40) NOT NULL COMMENT '广告位标识',
  content VARCHAR(500) NOT NULL COMMENT '广告文案',
  link VARCHAR(500) DEFAULT '' COMMENT '广告跳转链接',
  image VARCHAR(500) DEFAULT '' COMMENT '广告图片地址',
  status VARCHAR(16) NOT NULL DEFAULT 'active' COMMENT '投放状态，active表示启用',
  start_at DATE DEFAULT NULL COMMENT '投放开始日期',
  end_at DATE DEFAULT NULL COMMENT '投放结束日期',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '创建时间'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='广告投放配置';

CREATE TABLE IF NOT EXISTS xb_visits (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '访问记录ID',
  path VARCHAR(180) NOT NULL COMMENT '访问路径',
  page VARCHAR(40) DEFAULT '' COMMENT '页面标识',
  source VARCHAR(16) DEFAULT 'web' COMMENT '访问来源，web表示网站',
  referrer VARCHAR(180) DEFAULT '' COMMENT '来源页面地址',
  visitor_id VARCHAR(64) NOT NULL COMMENT '访客标识，用于统计独立访客',
  username VARCHAR(64) DEFAULT '' COMMENT '访问时的用户名',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '访问时间',
  ip VARCHAR(64) DEFAULT '' COMMENT '访客IP地址',
  INDEX idx_created (created_at),
  INDEX idx_path (path),
  INDEX idx_source (source),
  INDEX idx_source_created (source, created_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='页面访问记录';

CREATE TABLE IF NOT EXISTS xb_ad_clicks (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '点击记录ID',
  ad_id BIGINT NOT NULL COMMENT '广告ID，对应xb_ads.id',
  slot VARCHAR(40) DEFAULT '' COMMENT '点击所在广告位',
  source VARCHAR(40) DEFAULT '' COMMENT '点击来源',
  visitor_id VARCHAR(64) DEFAULT '' COMMENT '访客标识',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '点击时间',
  INDEX idx_ad (ad_id),
  INDEX idx_created (created_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='广告点击记录';

CREATE TABLE IF NOT EXISTS xb_admin_sessions (
  token VARCHAR(64) PRIMARY KEY COMMENT '管理员会话令牌',
  user_id BIGINT NOT NULL COMMENT '管理员用户ID',
  expires_at DATETIME NOT NULL COMMENT '会话失效时间',
  INDEX idx_user (user_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='管理后台登录会话';

CREATE TABLE IF NOT EXISTS xb_releases (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '发布ID',
  version VARCHAR(32) NOT NULL COMMENT '客户端版本号',
  platform VARCHAR(16) NOT NULL COMMENT '目标操作系统',
  channel VARCHAR(24) NOT NULL COMMENT '发布渠道',
  filename VARCHAR(180) NOT NULL COMMENT '安装包文件名',
  filepath VARCHAR(255) NOT NULL COMMENT '安装包存储路径',
  size_bytes BIGINT DEFAULT 0 COMMENT '安装包大小，单位为字节',
  notes VARCHAR(500) DEFAULT '' COMMENT '版本更新说明',
  force_update TINYINT(1) DEFAULT 0 COMMENT '是否强制更新，1为是，0为否',
  status VARCHAR(16) DEFAULT 'active' COMMENT '发布状态，active表示启用',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '创建时间',
  sha256 VARCHAR(64) DEFAULT '' COMMENT '安装包SHA-256校验值',
  INDEX idx_pub (status, platform, channel, id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='桌面客户端安装包发布记录';

CREATE TABLE IF NOT EXISTS xb_downloads (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '下载记录ID',
  release_id BIGINT NOT NULL COMMENT '发布ID，对应xb_releases.id',
  version VARCHAR(32) NOT NULL COMMENT '下载的版本号',
  platform VARCHAR(16) NOT NULL COMMENT '目标操作系统',
  channel VARCHAR(24) NOT NULL COMMENT '发布渠道',
  filename VARCHAR(180) NOT NULL COMMENT '下载文件名',
  ip VARCHAR(64) DEFAULT '' COMMENT '下载请求IP地址',
  user_agent VARCHAR(255) DEFAULT '' COMMENT '请求的User-Agent信息',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '下载时间',
  INDEX idx_created (created_at),
  INDEX idx_release (release_id),
  INDEX idx_version (version)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='客户端安装包下载记录';

CREATE TABLE IF NOT EXISTS xb_sync_state (
  user_id BIGINT PRIMARY KEY COMMENT '用户ID，每个账号一条记录',
  marker MEDIUMTEXT NOT NULL COMMENT '加密同步标记，包含连接ID列表和删除记录'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='用户连接的加密同步状态';

CREATE TABLE IF NOT EXISTS xb_notes (
  id VARCHAR(64) NOT NULL COMMENT '用户范围内的笔记或目录ID',
  user_id BIGINT NOT NULL COMMENT '所属用户ID',
  title VARCHAR(200) NOT NULL DEFAULT '' COMMENT '标题',
  content MEDIUMTEXT COMMENT '笔记正文或编辑器数据',
  pinned TINYINT(1) NOT NULL DEFAULT 0 COMMENT '是否置顶，1为是，0为否',
  deleted TINYINT(1) NOT NULL DEFAULT 0 COMMENT '删除标记，1表示已删除，0表示正常',
  updated_ms BIGINT NOT NULL COMMENT '最后修改时间，Unix时间戳，单位为毫秒',
  kind VARCHAR(24) NOT NULL DEFAULT 'markdown' COMMENT '文档类型，如markdown、doc、mind',
  parent_id VARCHAR(64) NOT NULL DEFAULT '' COMMENT '父目录ID，空字符串表示顶层',
  PRIMARY KEY (user_id, id),
  INDEX idx_notes_user_time (user_id, updated_ms)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='云笔记与目录结构';

CREATE TABLE IF NOT EXISTS xb_plans (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '套餐ID',
  slug VARCHAR(32) NOT NULL UNIQUE COMMENT '套餐唯一标识',
  name VARCHAR(64) NOT NULL COMMENT '套餐名称',
  subtitle VARCHAR(180) DEFAULT '' COMMENT '套餐副标题',
  price DECIMAL(10,2) NOT NULL DEFAULT 0 COMMENT '套餐价格，单位为元',
  period_label VARCHAR(64) DEFAULT '' COMMENT '计费周期显示文本',
  duration_days INT DEFAULT NULL COMMENT '套餐有效天数',
  device_limit INT NOT NULL DEFAULT 1 COMMENT '允许登录的设备数量上限',
  storage_mb INT NOT NULL DEFAULT 100 COMMENT '存储空间上限，单位为MB',
  features TEXT COMMENT '套餐权益说明',
  recommended TINYINT(1) NOT NULL DEFAULT 0 COMMENT '是否推荐，1为是，0为否',
  status VARCHAR(16) NOT NULL DEFAULT 'active' COMMENT '套餐状态，active表示启用',
  sort_order INT NOT NULL DEFAULT 0 COMMENT '展示顺序',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '创建时间',
  dev_conn_limit INT NOT NULL DEFAULT 0 COMMENT '开发类连接数量上限',
  ops_conn_limit INT NOT NULL DEFAULT 0 COMMENT '运维类连接数量上限'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='会员套餐与使用额度';

CREATE TABLE IF NOT EXISTS xb_orders (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '订单ID',
  order_no VARCHAR(32) NOT NULL UNIQUE COMMENT '商户订单号',
  plan_id BIGINT NOT NULL COMMENT '购买的套餐ID',
  email VARCHAR(120) NOT NULL COMMENT '下单邮箱',
  amount DECIMAL(10,2) NOT NULL DEFAULT 0 COMMENT '订单金额，单位为元',
  status VARCHAR(16) NOT NULL DEFAULT 'paid' COMMENT '订单状态，如paid为已支付，cancelled为已取消',
  license_code VARCHAR(32) DEFAULT '' COMMENT '订单关联的兑换码',
  user_id BIGINT DEFAULT NULL COMMENT '关联用户ID',
  note VARCHAR(200) DEFAULT '' COMMENT '订单备注',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '下单时间',
  paid_at DATETIME DEFAULT NULL COMMENT '支付成功时间',
  pay_type VARCHAR(16) DEFAULT '' COMMENT '支付方式',
  trade_no VARCHAR(64) DEFAULT '' COMMENT '支付平台交易号',
  pay_url TEXT COMMENT '支付链接',
  qrcode TEXT COMMENT '支付二维码内容',
  query_token VARCHAR(64) DEFAULT '' COMMENT '订单查询令牌',
  INDEX idx_created (created_at),
  INDEX idx_email (email)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='会员套餐订单与支付信息';

CREATE TABLE IF NOT EXISTS xb_licenses (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '兑换码记录ID',
  code VARCHAR(32) NOT NULL UNIQUE COMMENT '唯一兑换码',
  plan_id BIGINT NOT NULL COMMENT '可兑换的套餐ID',
  order_id BIGINT DEFAULT NULL COMMENT '关联订单ID',
  status VARCHAR(16) NOT NULL DEFAULT 'unused' COMMENT '兑换状态，unused为未使用，used为已使用',
  used_user_id BIGINT DEFAULT NULL COMMENT '使用兑换码的用户ID',
  used_at DATETIME DEFAULT NULL COMMENT '兑换时间',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '生成时间',
  duration_days INT DEFAULT NULL COMMENT '自定义有效天数',
  note VARCHAR(200) DEFAULT '' COMMENT '兑换码备注',
  INDEX idx_status (status)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='会员兑换码及使用记录';

CREATE TABLE IF NOT EXISTS xb_app_config (
  k VARCHAR(64) PRIMARY KEY COMMENT '配置键名',
  v VARCHAR(255) NOT NULL DEFAULT '' COMMENT '配置值',
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP COMMENT '配置更新时间'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='应用配置项';

CREATE TABLE IF NOT EXISTS xb_soft_versions (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '版本记录ID',
  soft_id VARCHAR(40) NOT NULL COMMENT '软件标识',
  os VARCHAR(16) NOT NULL DEFAULT 'win' COMMENT '目标操作系统',
  arch VARCHAR(16) NOT NULL DEFAULT 'x86' COMMENT '处理器架构',
  version VARCHAR(40) NOT NULL COMMENT '软件版本号',
  m_version VARCHAR(40) DEFAULT '' COMMENT '主版本标识',
  url VARCHAR(512) NOT NULL COMMENT '原始下载地址',
  mirror_url VARCHAR(512) DEFAULT '' COMMENT '镜像下载地址',
  status VARCHAR(16) NOT NULL DEFAULT 'active' COMMENT '版本状态，active表示启用',
  sort_order INT NOT NULL DEFAULT 0 COMMENT '展示顺序',
  source VARCHAR(32) NOT NULL DEFAULT 'sync' COMMENT '版本来源，sync表示同步导入',
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP COMMENT '更新时间',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '创建时间',
  UNIQUE KEY uniq_soft_ver (soft_id, os, arch, version),
  INDEX idx_soft_os (soft_id, os, status)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='软件版本与下载源';

-- 默认共用主库。若配置了 XB_TUNNEL_DB_HOST，请在独立隧道库中执行此段。
CREATE TABLE IF NOT EXISTS domain_configs (
  id BIGINT PRIMARY KEY AUTO_INCREMENT COMMENT '域名配置ID',
  name VARCHAR(120) NOT NULL DEFAULT '' COMMENT '配置名称',
  domain VARCHAR(191) NOT NULL COMMENT '根域名',
  zone_id VARCHAR(128) NOT NULL DEFAULT '' COMMENT 'DNS区域ID',
  account_id VARCHAR(128) NOT NULL DEFAULT '' COMMENT '服务商账号ID',
  api_token VARCHAR(512) NOT NULL DEFAULT '' COMMENT '域名服务API令牌',
  is_default TINYINT(1) NOT NULL DEFAULT 0 COMMENT '是否为默认配置，1为是，0为否',
  sort_order INT NOT NULL DEFAULT 0 COMMENT '展示顺序',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP COMMENT '创建时间',
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP COMMENT '更新时间',
  UNIQUE KEY uniq_tunnel_domain (domain)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='内网穿透域名配置';
