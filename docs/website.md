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

Both routes use the [same HTML template](../site/index.html) and localized panel images. Keep the keys in both dictionaries in sync. Switching languages preserves the section and loop preference.

中英文页使用[同一份模板](../site/index.html)，各自展示对应语言的客户端截图。两份词典的键需要保持一致。切换语言时保留当前章节和循环播放设置。

## Homepage animation · 首页动图

The hero shows one pre-rendered Rift Peak loop. Its shortcut strip lists F3, F6, F8 and F9 for the Windows app. The short mobile labels share the same keys. It has no keyboard listener, live 3D renderer or document simulator. The browser loads the 768 × 576 animated WebP while the hero is visible and restores the opening frame when playback stops. The 640 × 480 GIF opens only on request. Reduced motion and data saving turn autoplay off by default. With JavaScript disabled, the poster and GIF link remain available.

首页只播放「斩日」。下方的 F3、F6、F8 和 F9 仅用于说明 Windows 面板快捷键，窄屏显示简短名称。进入首屏时按需加载 768 × 576 动态 WebP，移出视口、切到后台或取消循环时显示首帧。点击「查看 GIF」才加载 640 × 480 的 GIF 原文件。减弱动效和省流量模式默认关闭自动播放。禁用 JavaScript 后仍可查看首帧和 GIF。页面没有键盘监听、实时三维渲染或模拟文稿。

### Music · 电子律动

The **Music** button loads the local MP3 on demand. The site does not remember sound across visits. Turning off looping, scrolling the animation out of view or hiding the page stops playback and clears the switch. The GIF itself is silent.

音乐默认关闭，点击「音乐」才加载音轨。关闭循环、动图滚出屏幕或页面转入后台后，音乐停止，返回页面需要手动重新打开。减弱动效或省流量模式下要先开启循环。GIF 原件不含音轨。

The optional Rust test renders the desktop synthesizer with a synthetic strike every 125 ms. Hit 16 falls at 800 ms in the two-second loop. The bass accent follows four 60 Hz frames later. The score spans four loops with a short tail blend. Regenerate only when the clip or score changes.

从仓库根目录运行以下命令，可用桌面版同款合成器重新生成 8 秒音轨。普通网站构建直接复制 MP3，无需 Rust 或 FFmpeg。

```powershell
. .\scripts\env.ps1
cargo test --locked --offline --lib music::score::tests::website_loop -- --ignored --exact
ffmpeg -nostdin -v error -y -i target/music/peak-loop.wav -map_metadata -1 -c:a libmp3lame -b:a 160k site/assets/peak-loop.mp3
```

## Assets and browser checks · 素材与浏览器验证

[site-gifs.mjs](../scripts/site-gifs.mjs) renders the homepage clip and README examples from the same mesh and shaders used to [bake the desktop atlas](../scripts/bake-peak.cjs). It uses local Playwright, WebGL 2 Chromium and FFmpeg with libwebp_anim. Add `--encode-only` to reuse the PNG frames in `target/peak-gallery`. The site ships just the first loop, opening still, matching GIF and optional soundtrack.

[动图脚本](../scripts/site-gifs.mjs)使用客户端同版模型和着色器。首帧取自第一段的第 0 帧。README 保留桌面程序的各段效果示例，网站构建仅收录第一段及对应音轨。分享图由 [site-art.cjs](../scripts/site-art.cjs) 生成。以下可选步骤需要本地 Playwright 和支持 WebGL 2 的 Chromium，可用 `KEYBOOM_CHROMIUM` 指定浏览器路径。生成动图还需要带 libwebp_anim 的 FFmpeg。

```powershell
node scripts/site-gifs.mjs
node scripts/site-browser.cjs
```

## Maintenance · GitHub 维护

The [build](../scripts/site.mjs) creates a clean `target/pages-*` directory containing only the listed assets and generated pages. With `GITHUB_REPOSITORY` set, GitHub links point to that repository. An HTTPS `PAGES_BASE_URL` adds canonical URLs, alternate languages, absolute share metadata and a two-page sitemap. A local build without these variables invents no public URL.

[CI](../.github/workflows/ci.yml) 分开运行 Windows 检查和双语站点检查。构建只输出清单内的资源与生成页面。配置仓库名和 Pages 基址后才生成仓库链接、规范网址、双向语言链接、分享图绝对路径和站点地图。子路径取自 Pages 配置，避免写死账号或域名。

[Pages](../.github/workflows/pages.yml) is manual. An unchecked run only verifies CI. Deployment requires the default branch of a public repository, explicit `deploy_pages`, passing checks and Pages configured for GitHub Actions. Only the deploy job has write and OIDC permissions. There is no client download or release task.

普通推送和 PR 只检查。部署需在公开仓库默认分支手动勾选 `deploy_pages`，通过检查并已将 Pages 来源设为 GitHub Actions。构建作业只读，部署作业单独获得 Pages 写权限与 OIDC 权限。站点不包含客户端包、开发截图、排除名单、原始测试记录或下载入口。
