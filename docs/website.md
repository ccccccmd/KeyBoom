# Website · 官网

## Preview · 本地预览

Run with Node.js 22 from the repository root. No package installation or server is required for a normal build. The HTML files under `site/` are templates. Open one of the two **generated** paths printed by the last command.

在仓库根目录用 Node.js 22 执行以下命令。日常构建无需安装前端依赖或启动服务器。`site/` 中的 HTML 是模板，请直接打开最后一条命令打印的中文或英文文件。

```powershell
node --test scripts/site.test.mjs
node scripts/site.mjs
```

| Language · 语言 | Local build · 生成文件 | Pages path · 相对项目根路径 | Copy · 文案 |
|---|---|---|---|
| English | `index.html` | `./` | [en.json](../site/en.json) |
| 简体中文 | `zh-CN/index.html` | `./zh-CN/` | [zh.json](../site/zh.json) |

Both homepages and desktop simulations are static HTML. Update the same keys in both dictionaries and keep the shared [home](../site/index.html) and [desktop](../site/assets/peak/index.html) templates free of language-specific copy. Switching languages keeps the current section, effect, corner and GIF playback setting. Windows screenshots show the actual Chinese interface.

首页和桌面模拟都在构建时生成。两个语言文件的键必须一致。切换语言时，页面保留当前章节、主题、桌角位置和动图播放设置。英文页也使用中文客户端的实际截图。新增文案请同步更新两份词典。

## Interaction · 试打

Type, press Space or Enter, or tap the peak. The 16th hit splits the peak. Hits during the burst charge the next round. The cover has no running animation. The first hit uses a rendered sample while the worker creates the 3D scene. Browsers without worker WebGL use still frames. Reduced motion keeps the charge meter without moving the mountain. Choose a corner and click the sample document to try the desktop view. Switch between light and dark paper or turn on sound. Press Esc to close the preview.

在首屏敲键、按空格或回车，也可以点山峰。第 16 击触发日蚀爆裂，爆裂中的敲击计入下一轮。封面静止，首击先显示渲染样帧，后台线程就绪后接管三维画面。画面回到待机后停止逐帧绘制，空闲 15 秒释放线程。没有离屏 WebGL 时使用关键帧，减弱动效模式保留计数。在「桌角预览」选好位置，点文稿即可试打。预览里能换角、切换纸张明暗或开启敲击声。按 Esc 返回。

The homepage only responds in the visible trial area. No typed text is saved, displayed or sent to the worker. Each hit reveals one character of the preset 16-character line. No external fonts, analytics or audio services are required.

首屏试打仅在山体可见时生效。页面不记录或回显输入，后台线程只接收动画状态，模拟文稿里的最后一句预先写好，每击显示一个字符，第 16 击显示完整句子。站点没有外部字体、统计脚本或在线音频服务。

## Effects gallery · 特效演示

The gallery starts with Thunderstrike and loops one GIF at a time. If the GIF fails to load, the page shows a still image and a retry button. It switches back to a still when out of view, when the tab is hidden or when the desktop preview is open. With reduced motion, visitors can start the loop explicitly.

演示区默认选中雷霆熔金，只播放当前主题的 GIF。加载失败时显示静态图和重试按钮。滚出视口、切到后台或打开桌面比例预览时恢复静帧。取消「循环播放」可以停在海报上。系统开启减弱动效时，默认不播放。

Regenerate the three GIFs on Windows with D3D11 and FFmpeg on PATH. With the default preview path, run the following commands from the repository root. If `KEYBOOM_PREVIEW` is set, pass that directory as the first argument to `site-gifs.mjs`.

更新动图需要支持 D3D11 的 Windows 机器和 FFmpeg。使用默认输出目录时，在仓库根目录运行以下命令。如果设置了 `KEYBOOM_PREVIEW`，将对应目录作为 `site-gifs.mjs` 的第一个参数。

```powershell
cargo test --offline --locked --lib gpu::preview::peak_clip -- --ignored --exact
cargo test --offline --locked --lib gpu::preview::render -- --ignored --exact
node scripts/site-gifs.mjs
```

## Visuals and browser checks · 素材与浏览器验证

- [site-art.cjs](../scripts/site-art.cjs) renders both mountain covers, the corner preview, the fallback frames and the 1280 × 640 share card. The background is a separate [static image](../site/assets/range.webp). [bake-peak.cjs](../scripts/bake-peak.cjs) renders the desktop atlas and panel artwork. Use the same revision of the shared mesh and shaders for both.
- 首页素材和桌面图集应取自同一版山体与着色器。[裂峰](../site/assets/peak.gif)、[雷霆](../site/assets/storm.gif)、[剑气](../site/assets/blade.gif) 的 GIF、海报和缩略图取自 D3D11 离屏演示，面板图由客户端绘制。禁止用真实桌面、账号或输入内容作为演示素材。
- The optional [browser checks](../scripts/site-browser.cjs) use local files and a loopback project path. They exercise typing, touch, language switching, media, dialog focus, reduced motion and fallback.
- 下列可选步骤需要能被 Node.js 加载的 Playwright 和本地 Chromium，可用 `KEYBOOM_CHROMIUM` 指定浏览器路径。浏览器验证使用合成敲击，仅连接本机回环地址。

```powershell
node scripts/site-art.cjs
node scripts/site-browser.cjs
```

## Maintenance · GitHub 维护

The [build](../scripts/site.mjs) creates a clean `target/pages-*` directory containing only the listed assets and generated pages. With `GITHUB_REPOSITORY` set, GitHub links point to that repository. An HTTPS `PAGES_BASE_URL` adds canonical URLs, alternate languages, absolute share metadata and a two-page sitemap. A local build without these variables invents no public URL.

[CI](../.github/workflows/ci.yml) 分开运行 Windows 检查和双语站点检查。构建只输出清单内的资源与生成页面。配置仓库名和 Pages 基址后才生成仓库链接、规范网址、双向语言链接、分享图绝对路径和站点地图。子路径取自 Pages 配置，避免写死账号或域名。

[Pages](../.github/workflows/pages.yml) is manual. An unchecked run only verifies CI. Deployment requires the default branch of a public repository, explicit `deploy_pages`, passing checks and Pages configured for GitHub Actions. Only the deploy job has write and OIDC permissions. There is no client download or release task.

普通推送和 PR 只检查。部署需在公开仓库默认分支手动勾选 `deploy_pages`，通过检查并已将 Pages 来源设为 GitHub Actions。构建作业只读，部署作业单独获得 Pages 写权限与 OIDC 权限。站点不包含客户端包、开发截图、排除名单、原始测试记录或下载入口。
