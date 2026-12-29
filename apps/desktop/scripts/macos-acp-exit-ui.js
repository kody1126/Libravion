// Inserted only into a hidden, disposable WebView. Never click a launch,
// approval, account, or login button. Check the real IPC and exit lifecycle.
  async function run() {
    await until('desktop', () => one('.mac-shell'))
    await until('local', () => button('暂时跳过'))
    await click('skip', () => button('暂时跳过'))
    const waiting = innerWidth === 1024
    const state = waiting ? '退出待核对' : '进程仍在运行'
    const chip = await until('chip', () => one('#agent-dock-antigravity')?.title.includes(state) &&
      one('#agent-dock-antigravity'))
    expect('noQuota', chip.title.includes('额度未知') && !chip.querySelector('.status-dot.is-ready'))
    await click('details', () => chip)
    const popover = await until('detailsOpen', () => one('#agent-dock-details'))
    expect('sameStatus', popover.textContent.includes(state) && !popover.textContent.includes('检查安装'))
    await click('manage', () => button('管理 Agent 与账户', popover))
    const card = await until('agent', () => one('article[aria-label="Antigravity 连接管理"]'))
    const seen = () => card.textContent
    const privateUi = /RAW_SHOULD|启用本机运行|连接运行时|对话未启用|读取模型与额度|可对话|已授权 · 可连接/
    await until('receipt', () => seen().includes(waiting ? '退出待核对' : '进程仍在运行'))
    expect('unsettled', !privateUi.test(seen()) && !!button('断开并核对',card))
    if (waiting) expect('handshake', seen().includes('ACP 初始化失败'))
    await click('poll', () => button('刷新连接状态',card))
    if (waiting) {
      await click('earlyStop', () => button('断开并核对',card))
      await until('denied', () => button('刷新连接状态',card) && !button('刷新连接状态',card).disabled)
      expect('kept', !privateUi.test(seen()) && seen().includes('退出待核对'))
      await until('late', () => button('确认断开',card))
    }
    expect('unchanged', !privateUi.test(seen()) && card.scrollWidth <= card.clientWidth+1)
    await click('release', () => button(waiting ? '确认断开' : '断开并核对',card))
    await until('released', () => !button('刷新连接状态',card) && seen().includes(waiting ? '连接失败' : '对话未启用'))
    expect('noretry', !seen().includes('RAW_SHOULD') && !button('连接运行时',card))
    return 'OK-' + innerWidth + (waiting ? '-synthetic-handshake-fail-kept-group-early-refused-late-confirm' : '-synthetic-live-peer-no-consent-stop')
  }
