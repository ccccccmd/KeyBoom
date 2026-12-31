# Website · 官网

The [website](../site/index.html) is a static preview of the Windows client. Open it locally to switch themes and play the two silent clips. The entrance and scroll effects load only over HTTP or HTTPS.

直接打开[本地首页](../site/index.html)即可切换主题和播放两段无声演示。网页只在 HTTP 或 HTTPS 环境中加载进场和滚动动效。

## Build · 构建

Use Node.js 22 from the repository root. No package installation is required.

在仓库根目录使用 Node.js 22 运行以下命令，无需安装前端依赖。

```powershell
node --check site/assets/site.js
node --test scripts/site.test.mjs
node scripts/site.mjs
```

The [build script](../scripts/site.mjs) creates a fresh directory under `target/` with the page and an explicit list of web assets. Keep this list and the tests in sync with changes to the media. The Windows executable and benchmark output stay out of the site.

[构建脚本](../scripts/site.mjs)在 `target/` 下创建独立目录，只复制首页和明确列出的网页资源。修改媒体时同步更新清单与测试。客户端可执行文件和性能测试输出不放入网站。

## Deployment · 部署

The [Pages workflow](../.github/workflows/pages.yml) reuses [CI](../.github/workflows/ci.yml). Deployment requires a manual run on the default branch with `deploy_pages` enabled and all checks passing. The build derives the repository link from `GITHUB_REPOSITORY` and the canonical and social preview URLs from `PAGES_BASE_URL`.

[Pages 工作流](../.github/workflows/pages.yml)复用 [CI 检查](../.github/workflows/ci.yml)。部署需要在默认分支手动运行、勾选 `deploy_pages` 并通过检查。仓库链接和分享图地址在部署时生成。普通推送只运行检查。
