<p align="center">
<img height="200" width="200" src="./app-icon.png" alt="NeoTieba 应用图标"/>
</p>
<div align="center">


# NeoTieba

吾等在此，静候君归

<span></span>

![Version](https://img.shields.io/badge/🐢-龟速更新-red.svg) ![STARS](https://img.shields.io/github/stars/Vkango/NeoTieba?style=round-square&logo=github&color=yellow) ![FORKS](https://img.shields.io/github/forks/Vkango/NeoTieba?style=round-square&logo=github) ![Build](https://github.com/Vkango/NeoTieba/actions/workflows/prerelease.yml/badge.svg?branch=main) ![TestBuild](https://github.com/Vkango/NeoTieba/actions/workflows/test-build.yml/badge.svg?branch=main)

基于 `Tauri2.0` +  `Vue3` + `TypeScript` 为 **桌面端 + PWA** 构建的 **非官方** 贴吧客户端.

NeoTieba 以开放的态度开发, 欢迎提交 PR 以及相关探索. 感谢支持.



</div>

> [!warning]
>
> **软件不会收集你的任何个人信息.**
>
> **仅供学习交流使用, 严禁用于商业用途. 出现的任何后果作者概不负责!**
>
> 迫于学业压力, 更新~~可能~~会很缓慢 :(



## 📷 界面与功能预览

|         欢迎         |         进吧         |
| :------------------: | :------------------: |
| ![1](./assets/1.png) | ![2](./assets/2.png) |
| **看吧** | **看帖** |
| ![3](./assets/3.png) | ![4](./assets/4.png) |

> [!important]
>
> 项目侧重于看帖, 因此, 回帖、发帖等重互动型操作均不在计划内. 建议使用官方客户端/网页进行此类操作, 以免封号.



## 🚀 使用形态

| 形态                  | 适用平台                                                    |
| --------------------- | ----------------------------------------------------------- |
| **Tauri 桌面版**      | Windows / Linux / macOS                                     |
| **PWA + Rust 服务端** | 任意平台均可使用, 自行部署服务器后, 通过浏览器访问 PWA 应用 |

> [!note]
>
> **Tauri 桌面端**
>
> 当前发布构建仍以 Windows 为主.
>
> Linux + macOS 构建仍在测试中, 无法保证稳定性.
>
> **PWA 端**
>
> PWA 端分发 Docker 镜像, 可自行部署.
>
> 在公网部署的服务器, 可通过 https://tieba.vkango.top 连接. 需确保连接的服务器允许从该域名进入.



## 🐛 尝鲜与调试

本项目依托 GitHub Actions 编译. 共两个构建脚本:

| 脚本与链接                                                   | 触发方式           | 是否发布 Releases 页 | 备注                                                    |
| ------------------------------------------------------------ | ------------------ | -------------------- | ------------------------------------------------------- |
| [Prerelease](https://github.com/Vkango/NeoTieba/actions/workflows/prerelease.yml) | 由维护人员手动触发 | 是​                   | 供大多数人测试使用                                      |
| [Test Build](https://github.com/Vkango/NeoTieba/actions/workflows/test-build.yml) | 每次提交后自动触发 | 否                   | 最新构建, 不能确保稳定性, 每次构建后 30 天会被自动删除. |

### 登录方法

前往 `设置` → `账号管理` 添加账户. 支持扫码登录, 浏览器登录\*和 Cookie 登录.

如需使用 Cookie 登录, 请用本机浏览器登录百度贴吧网页版, 使用开发者工具抓取数据包, 填写到软件内.

如需扫码登录, 建议使用百度网盘扫码.

> [!warning]
>
> \* 浏览器登录仅 Tauri 桌面端支持, PWA 端不支持.

### 调试

确保具备最新的 Tauri 应用调试环境.

安装包依赖: `pnpm install`

运行 Dev 版: `pnpm tauri dev`

构建发布版: `pnpm tauri build`

构建 PWA 前端: `pnpm build:pwa`

运行 Rust 服务端: `cargo run --manifest-path src-tauri/Cargo.toml -p neotieba-server`

使用配置文件启动服务端: `neotieba-server --config config.toml`（模板见 `src-tauri/crates/neotieba-server/config.example.toml`）


## 🥰 支持

### 鸣谢

我想成为一个温柔的人， 因为曾被温柔的人那样对待过，深深了解那种被温柔相待的感觉。

个人能力有限, 项目尚有许多不成熟之处.

感谢所有贡献者的倾力支持, 也感谢每一位试用软件、提出反馈、与我交流的朋友. 能在这里遇见你们的善意, 是这个项目最大的幸运.

谢谢你们. ❤

<a href="https://github.com/Vkango/NeoTieba/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=Vkango/NeoTieba" />
</a>



### 友情链接

贴吧 Lite, 优秀的第三方贴吧 Android 客户端: [HuanCheng65/TiebaLite: 贴吧 Lite](https://github.com/HuanCheng65/TiebaLite)

TiebaDesktop, 优秀的第三方贴吧桌面客户端: [clb-128258/TiebaDesktop: 非官方的百度贴吧电脑客户端，目前支持 Windows 系统](https://github.com/clb-128258/TiebaDesktop)



### 引用及参考

本项目参考了以下项目 (或页面) 提供的源码: 

|    [贴吧 Lite](https://github.com/HuanCheng65/TiebaLite)     |  [TiebaDesktop](https://github.com/clb-128258/TiebaDesktop)  | [tbclient.protobuf](https://github.com/n0099/tbclient.protobuf) |
| :----------------------------------------------------------: | :----------------------------------------------------------: | :----------------------------------------------------------: |
|       [aiotieba](https://github.com/lumina37/aiotieba)       | [解读keep-alive](https://www.cnblogs.com/shanfeng1000/p/16692266.html) |      [Material Symbols](https://fonts.google.com/icons)      |
|                   [Vue](https://vuejs.org)                   |                   [Vite](https://vite.dev)                   |                  [Tauri](https://tauri.app)                  |
|               [Pinia](https://pinia.vuejs.org)               |         [TypeScript](https://www.typescriptlang.org)         |                  [Tokio](https://tokio.rs)                   |
| [pinia-plugin-persistedstate](https://github.com/cwahls/pinia-plugin-persistedstate) |             [esbuild](https://esbuild.github.io)             |      [Reqwest](https://github.com/seanmonstar/reqwest)       |
|        [CryptoJS](https://github.com/brix/crypto-js)         |      [vue-tsc](https://github.com/vuejs/language-tools)      |                  [Serde](https://serde.rs)                   |
|       [DOMPurify](https://github.com/cure53/DOMPurify)       | [unplugin-auto-import](https://github.com/antfu/unplugin-auto-import) |          [Prost](https://github.com/tokio-rs/prost)          |
|   [html-to-image](https://github.com/bubkoo/html-to-image)   | [unplugin-vue-components](https://github.com/antfu/unplugin-vue-components) |      [thiserror](https://github.com/dtolnay/thiserror)       |
|                [Tauri API](https://tauri.app)                |      [memmap2](https://docs.rs/memmap2/latest/memmap2/)      | [window-vibrancy](https://github.com/tauri-apps/window-vibrancy) |
|                [Axum](https://github.com/tokio-rs/axum)      |      [tower-http](https://github.com/tower-rs/tower-http)    | [toml](https://github.com/toml-rs/toml)                          |



### Tauri 桌面端与 PWA 端的对比

| 对比维度             | Tauri 桌面端                                        | PWA + Rust 服务端                                            |
| -------------------- | --------------------------------------------------- | ------------------------------------------------------------ |
| **运行形态**         | 原生桌面安装包（`msi` / `exe` / `dmg` / `deb`）     | 浏览器网页，可“添加到主屏幕”以独立窗口运行                   |
| **支持平台**         | Windows / Linux / macOS（x64 & arm64）              | 任意带现代浏览器的设备（PC / Android / iOS / 平板）          |
| **部署要求**         | 无需服务端，安装即用                                | 需自建 `neotieba-server`（二进制或 Docker）                  |
| **访问入口**         | 本地应用                                            | 公网：GitHub Pages + 自填地址与密码 内网：服务端自带前端（同源访问） |
| **网络请求与代理**   | 进程内 Rust 直接请求，支持自定义代理                | 由 `neotieba-server` 代为请求，支持服务端代理                |
| **图片 / 媒体加载**  | 自定义协议 `media://` / `archive://` 本地直出       | 走服务端 HTTP 接口 `/api/media`、`/api/archive/*`            |
| **账号登录**         | 扫码登录 / **内嵌浏览器登录** / Cookie 登录         | 扫码登录 / Cookie 登录（不支持内嵌浏览器抓 Cookie）          |
| **设置与数据持久化** | 本地文件系统（`AppLocalData`）                      | 浏览器 `localStorage` / `IndexedDB`（或服务端存储）          |
| **离线帖子归档**     | 存储在用户本地磁盘，通过 `archive://` 读取          | 存储在服务端磁盘，跨设备共享同一份归档                       |
| **保存进度推送**     | 原生事件监听（Tauri `emit` / `listen`）             | SSE 或轮询 `/api/archive/save/status`                        |
| **窗口与外观特效**   | 支持 Acrylic / Mica / Vibrancy 毛玻璃、窗口状态记忆 | 无原生毛玻璃与窗口控制，遵循浏览器窗口                       |
| **系统字体枚举**     | 支持（`list_system_fonts`）                         | 不支持，使用浏览器/系统默认字体栈                            |
| **剪贴板 / 外链**    | 原生插件（`clipboard-x`、`opener`）                 | 浏览器 API 兜底（`navigator.clipboard`、`window.open`）      |
| **鉴权与安全**       | 仅本机运行，无需额外鉴权                            | 需开启 Access Token / 密码鉴权（防开放代理）                 |
| **HTTPS 要求**       | 无                                                  | 跨设备/公网需 HTTPS；同机 `localhost` 或内网直开自带前端可用 HTTP |
| **更新方式**         | 下载新版安装包                                      | 前端：Pages 自动更新（或更新镜像）；后端：更新二进制/镜像    |
| **适用人群**         | 追求开箱即用、原生桌面体验的个人用户                | 希望多端（含手机）访问、在 NAS/VPS 自托管的进阶用户          |
