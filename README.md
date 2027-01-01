<p align="center">
  <img height="200" width="200" src="./app-icon.png" alt="NeoTieba 应用图标" />
</p>
<div align="center">

# NeoTieba

吾等在此, 静候君归

![Version](https://img.shields.io/badge/🐢-龟速更新-red.svg)
![STARS](https://img.shields.io/github/stars/Vkango/NeoTieba?style=round-square&logo=github&color=yellow)
![FORKS](https://img.shields.io/github/forks/Vkango/NeoTieba?style=round-square&logo=github)
![License](https://img.shields.io/badge/license-AGPL--3.0-blue.svg)
![Build](https://github.com/Vkango/NeoTieba/actions/workflows/prerelease.yml/badge.svg?branch=main)
![TestBuild](https://github.com/Vkango/NeoTieba/actions/workflows/test-build.yml/badge.svg?branch=main)
![Pages](https://github.com/Vkango/NeoTieba/actions/workflows/deploy-pages.yml/badge.svg?branch=main)

基于 `Tauri 2.0` + `Vue 3` + `TypeScript` 构建的 **非官方** 贴吧客户端, 支持 **桌面端** 与 **PWA (自建 Rust 服务端)**. 

NeoTieba 以开放的态度开发, 欢迎提交 PR 以及相关探索, 感谢支持! 

</div>

> [!warning]
>
> **软件不会收集你的任何个人信息.**
>
> **仅供学习交流使用, 严禁用于商业用途. 出现的任何后果作者概不负责！**
>
> 迫于学业压力, 更新~~可能~~会很缓慢 :(


## 📷 界面与功能预览

|         欢迎         |         进吧         |
| :------------------: | :------------------: |
| ![1](./assets/1.png) | ![2](./assets/2.png) |
|       **看吧**       |       **看帖**       |
| ![3](./assets/3.png) | ![4](./assets/4.png) |

> [!important]
>
> 项目侧重于看帖, 因此回帖、发帖等重互动型操作均不在计划内. 建议使用官方客户端 / 网页进行此类操作, 以免封号. 


## 🚀 使用形态

同一套代码同步构建两种形态, 按需选择即可:

| 形态                  | 适用平台                                       | 特点                                                         |
| --------------------- | ---------------------------------------------- | ------------------------------------------------------------ |
| **Tauri 桌面版**      | Windows / Linux / macOS (x64 & arm64)         | 开箱即用, 支持原生毛玻璃特效、窗口记忆与本地离线归档         |
| **PWA + Rust 服务端** | 任意现代浏览器 / 手机桌面 (PC / Android / iOS)| 轻量 `neotieba-server` 后端, 支持 Docker 或二进制自部署, 可跨设备共享归档 |

> [!note]
>
> - **Tauri 桌面端**: 当前发布构建仍以 Windows 为主, Linux / macOS 构建仍在测试中, 无法保证稳定性. 
>
> - **PWA 端**: 项目不提供官方公共服务器. 自建服务端后: 
>
>   - **公网 HTTPS 访问**: 可通过 [https://tieba.vkango.top](https://tieba.vkango.top) 填入服务器地址与 Token 连接 (服务端默认已允许该域名 CORS); 
>
>   - **内网 / 局域网访问**: 直接访问服务端自带的前端页面即可 (同源访问, 免 HTTPS、免 CORS). 

## 🛠️ 下载、部署与调试

### 下载与自动构建

本项目依托 GitHub Actions 编译, 共三个工作流: 

| 工作流                                                                                   | 触发方式             | 产物                                                     | 备注                                                     |
| ---------------------------------------------------------------------------------------- | -------------------- | -------------------------------------------------------- | -------------------------------------------------------- |
| [Prerelease](https://github.com/Vkango/NeoTieba/actions/workflows/prerelease.yml)        | 维护人员手动触发     | 6 平台 Tauri 安装包 + 5 平台 `neotieba-server` + Docker 镜像 | 发布到 Releases 页与 GHCR, 供测试使用                    |
| [Test Build](https://github.com/Vkango/NeoTieba/actions/workflows/test-build.yml)        | 每次提交后自动触发   | PWA 构建检查 + 服务端二进制 + Tauri 安装包               | 最新构建, 不保证稳定性, artifact 保留 30 天              |
| [Deploy PWA Pages](https://github.com/Vkango/NeoTieba/actions/workflows/deploy-pages.yml)| `main` 分支 push / 手动 | 静态 PWA 页面                                            | 部署至 [https://tieba.vkango.top](https://tieba.vkango.top) |

### 自部署服务端 (`neotieba-server`)

#### 方式一: Docker Compose (推荐)

参考仓库根目录的 [docker-compose.example.yml](./docker-compose.example.yml): 

```yaml
services:
  neotieba-server:
    image: ghcr.io/vkango/neotieba-server:latest
    container_name: neotieba-server
    restart: unless-stopped
    ports:
      - "8080:8080"
    environment:
      NEOTIEBA_TOKEN: "change-me-to-a-strong-password"
      NEOTIEBA_CORS_ORIGINS: "https://tieba.vkango.top"
    volumes:
      - ./data:/data
```

启动后即可: 
- 内网直接访问 `http://<设备IP>:8080`; 
- 或在公网反代 HTTPS 后, 通过 `https://tieba.vkango.top` → `设置` → `服务器` 填入地址与 Token 连接. 

#### 方式二: 二进制 + `config.toml`

从 Releases 下载对应平台的 `neotieba-server`, 参考 [config.example.toml](./src-tauri/crates/neotieba-server/config.example.toml) 创建 `config.toml`: 

```bash
neotieba-server --config config.toml
```

配置优先级为: **内置默认值 < `config.toml` < `NEOTIEBA_*` 环境变量**. 

### 登录方法

前往 `设置` → `账号管理` 添加账户, 支持 **扫码登录**、**浏览器登录\*** 和 **Cookie 登录**. 

- 如需使用 Cookie 登录, 请用本机浏览器登录百度贴吧网页版, 使用开发者工具抓取 `BDUSS` / `STOKEN` 填写到软件内. 
- 如需扫码登录, 建议使用百度网盘扫码. 

> [!warning]
>
> \* 浏览器登录仅 **Tauri 桌面端** 支持, PWA 端请使用扫码或 Cookie 登录. 

### 本地开发与调试

确保已安装 Node.js / pnpm 与 Rust 工具链 (桌面端还需 Tauri 运行环境): 

```bash
# 安装前端依赖
pnpm install

# 桌面端 (Tauri)
pnpm tauri dev          # 开发调试
pnpm tauri build        # 构建发布包

# PWA 前端
pnpm build:pwa          # 构建静态 PWA 到 ./dist

# Rust 服务端
cargo run --manifest-path src-tauri/Cargo.toml -p neotieba-server
```

## 🥰 支持

### 鸣谢

我想成为一个温柔的人, 因为曾被温柔的人那样对待过, 深深了解那种被温柔相待的感觉. 

个人能力有限, 项目尚有许多不成熟之处. 

感谢所有贡献者的倾力支持, 也感谢每一位试用软件、提出反馈、与我交流的朋友. 能在这里遇见你们的善意, 是这个项目最大的幸运. 

谢谢你们. ❤

<a href="https://github.com/Vkango/NeoTieba/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=Vkango/NeoTieba" />
</a>

### 友情链接

- 贴吧 Lite, 优秀的第三方贴吧 Android 客户端: [HuanCheng65/TiebaLite](https://github.com/HuanCheng65/TiebaLite)
- TiebaDesktop, 优秀的第三方贴吧桌面客户端: [clb-128258/TiebaDesktop](https://github.com/clb-128258/TiebaDesktop)

### 引用及参考

本项目参考或使用了以下项目: 

|    [贴吧 Lite](https://github.com/HuanCheng65/TiebaLite)     |  [TiebaDesktop](https://github.com/clb-128258/TiebaDesktop)  | [tbclient.protobuf](https://github.com/n0099/tbclient.protobuf) |
| :----------------------------------------------------------: | :----------------------------------------------------------: | :-------------------------------------------------------------: |
|       [aiotieba](https://github.com/lumina37/aiotieba)       | [解读keep-alive](https://www.cnblogs.com/shanfeng1000/p/16692266.html) |      [Material Symbols](https://fonts.google.com/icons)         |
|                   [Vue](https://vuejs.org)                   |                   [Vite](https://vite.dev)                   |                  [Tauri](https://tauri.app)                     |
|               [Pinia](https://pinia.vuejs.org)               |         [TypeScript](https://www.typescriptlang.org)         |                  [Tokio](https://tokio.rs)                      |
| [pinia-plugin-persistedstate](https://github.com/cwahls/pinia-plugin-persistedstate) |             [esbuild](https://esbuild.github.io)             |      [Reqwest](https://github.com/seanmonstar/reqwest)          |
|        [CryptoJS](https://github.com/brix/crypto-js)         |      [vue-tsc](https://github.com/vuejs/language-tools)      |                  [Serde](https://serde.rs)                      |
|       [DOMPurify](https://github.com/cure53/DOMPurify)       | [unplugin-auto-import](https://github.com/unplugin/unplugin-auto-import) |          [Prost](https://github.com/tokio-rs/prost)             |
|   [html-to-image](https://github.com/bubkoo/html-to-image)   | [unplugin-vue-components](https://github.com/unplugin/unplugin-vue-components) |      [thiserror](https://github.com/dtolnay/thiserror)          |
|                [Tauri API](https://tauri.app)                |      [memmap2](https://docs.rs/memmap2/latest/memmap2/)      | [window-vibrancy](https://github.com/tauri-apps/window-vibrancy)|
|                [Axum](https://github.com/tokio-rs/axum)      |      [tower-http](https://github.com/tower-rs/tower-http)    | [toml](https://github.com/toml-rs/toml)                         |

---

## 📄 开源协议

本项目采用 **[GNU Affero General Public License v3.0 (AGPL-3.0)](./LICENSE)** 协议开源. 
