# 三国：登塔录 · 网页版

这是同一款游戏的图形界面。进入战役后，所有选择、战斗、存档和结算都在浏览器内完成。玩家不需要终端、Rust 环境或账号。

## 第一次玩

1. 进入游戏，点 **起兵出征 → 关羽 → 五幕征途 → 群雄逐鹿**。山河种子留空不可开局；默认已随机填好。想复现测试路线，可填 `247510`。
2. 在行军图选一条可达路线。比如上面的种子，依次选第二条路、第一项奇遇、第一条路，就能进入粮车护送战。
3. **先看取胜条件，再看敌军头顶的意图。** 点目标说明查看期限与失败条件。突围、攻城、护送都有可能在武将体力尚存时失败。
4. 点敌将和手牌，底部会试算这一手的结果，再点 **出牌**。也可把手牌上拖到敌将直接打出。横划手牌可以看到后面的牌。剩余军令显示在青色圆章内；按牌堆按钮可查看抽牌、弃牌和消耗区。
5. 营寨可以升级或附魔，军市可以买牌或移除牌。点右上角 **菜单** 查看战法、行囊、战报、因缘和复盘。回看旧局面只读，不会倒带或消耗一次行动。

**其他模式**：经典三幕保留 21 层老战役；每日挑战按设备本地日期固定武将与种子；自由演武支持飞升和已解锁的挑战修饰符。章节分支在进入第一层前调整。

| 键盘 | 用途 |
| --- | --- |
| 1–9、0 | 战斗中选第 1–10 张牌，其他界面选相应编号（0 为离开或跳过） |
| T / Enter / E | 换目标、出牌或用药、结束回合 |
| P / D / H | 牌堆、牌组、玩法指引 |
| Esc | 退出弹窗、取消手牌选择或打开菜单 |

声音默认关闭，手动开启。设置可调整动效、文字大小、高对比度和结束回合确认。手机竖屏适合单手点选；横屏时战场与手牌并列。

## 进度不在云端

- 自动档、上一步备份和三个手动槽位保存在当前浏览器和网站中。换域名、换设备、换浏览器、无痕模式、清除站点数据或离线文件移位，都可能读不到原档。
- **换设备**：在菜单选“导出战役”，传送 JSON，在另一台设备的卷首选“存档 → 导入战役”。导入会替换自动档，保留手动槽位。仅导入可信的战役文件（最多 32 MiB）。战役 JSON 与本项目的 CLI 兼容，旧 V1 通过同一 Rust 迁移器读取。战功簿另行导出备查，不是可回灌的战役。
- 同一档不要在多个标签页同时操作。IndexedDB 以事务拒绝旧窗口覆盖较新的自动档；遇到冲突，先导出当前战役，再读最新自动档。禁用 IndexedDB 时回退到 localStorage；两者都不可用则仅内存游玩。存储不足或写入失败时页面会提示，请在关页前导出。
- 每次成功动作自动保存。长局记录由检查点和最多 512 步操作组成，浏览器支持时对长检查点使用 gzip。读取时通过校验和、动作重演和修订号核对进度；校验和用于发现意外损坏，不是防作弊机制。不要用普通 JSON 数字转换工具重写战役文件，否则可能损坏 64 位随机状态。

## 两种交付方式

| 构建结果 | 使用方式 |
| --- | --- |
| `dist/web/` | 整目录部署到同源静态站。支持相对路径和子目录，不使用 CDN。给玩家发站点网址即可。 |
| `dist/三国登塔录.html` | 把这一份文件交给玩家，用支持 JavaScript 和 WebAssembly 的桌面浏览器直接打开。包含规则、画面、音乐，无首次联网要求。 |

站点应以 HTTPS 提供；本地调试可用 `127.0.0.1`。请允许 WebAssembly、同源脚本和本地生成的插图。服务器应按正确类型提供 `.wasm`、`.js`、`.svg`，不要把缺失静态资源重定向成登录或首页 HTML。支持的浏览器会在首次成功加载后缓存网站资源；所有旧标签页关闭后才切换新缓存。隐私模式和内嵌浏览器可能禁用缓存、存储或下载。手机“文件预览”不等同于完整浏览器，优先打开站点地址。站点版的 `index.html` 不能脱离资源目录单独双击。

## 开发与复验

在仓库根目录，使用 Rust 1.99.1、Python 3.10+、Node.js 22。只构建游戏不需要 Node、npm 或打包器。

```sh
rustup target add wasm32-unknown-unknown
python3 scripts/build_web.py
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/web
```

访问 `http://127.0.0.1:8080/`。另开一个窗口运行回归：

```sh
cargo fmt --manifest-path web/engine/Cargo.toml -- --check
cargo clippy --locked --manifest-path web/engine/Cargo.toml \
  --target wasm32-unknown-unknown --release -- -D warnings
node web/tests/replay.mjs

# Playwright 只用于验收，装在临时目录，不影响游戏运行或发布文件。
TEST_DIR="$(mktemp -d)"
npm install --prefix "$TEST_DIR" --ignore-scripts --no-save playwright@1.62.1
node "$TEST_DIR/node_modules/playwright/cli.js" install chromium
NODE_PATH="$TEST_DIR/node_modules" node web/tests/browser.cjs
```

- `replay.mjs` 检查五武将 × 三难度、旧三幕、最大 u64 种子、非法动作和坏档的回滚、试算不推进战局、长档压缩、重演与胜负结算。
- `browser.cjs` 自启临时本地服务器，用浏览器点击/触摸而不是调用游戏内部 API。覆盖单文件、旋屏、存读档、坏档拒绝、目标失败，以及与原生版同一份 [303 步通关路线](../tests/fixtures/campaign_guanyu_247510_warlords.txt)。终局预期：第 40 层胜利，121 体力、253 金、5422 战功。可用 `TKS_BROWSER=webkit` 或 `firefox` 切换已安装的 Playwright 引擎，`TKS_BROWSER_PATH` 可指定对应浏览器路径。手机视口自动化并非真机验收。
- `web/engine/` 是独立 Rust 适配 crate，只引用根项目的游戏规则。`web/bridge.js` 只传递 UTF-8 请求、响应及不经 JS 数字解析的存档。`web/store.js` 处理本机存储；`web/app.js` 分发玩家操作；`views.js` 和 `panels.js` 只渲染界面。
- `art.js`、`cards.js` 为原创矢量人物和牌面；`scene.js` 绘制五幕动态场景；`sound.js` 用 Web Audio 合成乐音与音效。卷首题字取自 [Ma Shan Zheng](https://github.com/google/fonts/tree/main/ofl/mashanzheng)，字体来源、SHA-256 和 SIL OFL 1.1 许可见 [title.svg](../web/title.svg) 元数据，离线版也保留该声明。
