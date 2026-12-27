  // Test-only driver inserted in the existing hidden Tauri smoke harness.
  // Only real DOM dimensions are observed. No provider or auth button is pressed.
  async function run() {
    const veto = innerWidth === 1024
    const inside = (element, parent = null) => {
      const box = element.getBoundingClientRect()
      const outer = parent?.getBoundingClientRect() ?? { left: 0, top: 0, right: innerWidth, bottom: innerHeight }
      return box.width > 0 && box.height > 0 && box.left >= outer.left - 1 && box.right <= outer.right + 1 &&
        box.top >= outer.top - 1 && box.bottom <= outer.bottom + 1
    }
    const fits = element => element.scrollWidth <= element.clientWidth + 1
    const popup = element => element && inside(element) && fits(element)
    const key = (target, key, flags = {}) =>
      target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...flags }))
    await until('desktop', () => one('.alpha2'))
    await showRail()
    await until('discovery', () => one('.mac-connection-prompt')?.textContent.includes(
      veto ? '本次启动已限制' : '已核验 Codex'))
    expect('entry', !!button('连接 Codex') === !veto && !!one('button[aria-label="选择 Agent，当前为 Codex"]'))
    if (veto) await click('light', () => label('切换至浅色主题'))

    const chips = all('button.alpha2-agent-chip')
    expect('five', chips.length === 5)
    for (const trigger of chips) {
      trigger.click()
      const layer = await until('status', () => one('#agent-dock-details'))
      await pause(100)
      expect('anchor', popup(layer) && layer.getBoundingClientRect().bottom <= trigger.getBoundingClientRect().top &&
        layer.getBoundingClientRect().right >= trigger.getBoundingClientRect().left)
      expect('chipFocus', document.activeElement === trigger)
      key(document.activeElement, 'Escape')
      await until('dismiss', () => !one('#agent-dock-details'))
    }
    const picker = one('button[aria-label^="选择 Agent"]')
    picker.click()
    await pause(150)
    const options = one('.agent-picker-pop')
    expect('picker', popup(options) && getComputedStyle(options).overflowY === 'auto')
    expect('pickerFocus', document.activeElement === picker)
    key(document.activeElement, 'Escape')
    await until('closePicker', () => !one('.agent-picker-pop'))
    await click('search', () => button('搜索'))
    expect('searchFit', popup(dialog()))
    dialog().dispatchEvent(new Event('cancel', { cancelable: true }))
    await until('return', () => !dialog())
    await click('inbox', () => button('收件箱'))
    expect('inboxFit', popup(one('.alpha2-palette')))
    await click('cancel', () => label('关闭收件箱'))
    await click('dock', () => label('账户与设置'))
    const account = one('#agent-dock-profile-panel')
    expect('dockFit', popup(account) && inside(account.querySelector('kbd'), account) &&
      label('设置').getAttribute('aria-keyshortcuts') === 'Meta+,')
    expect('profileFocus', document.activeElement === label('账户与设置'))
    key(document.activeElement, 'Escape')
    await until('closeProfile', () => !one('#agent-dock-profile-panel'))
    await click('reopen', () => label('账户与设置'))
    await click('settings', () => label('设置'))
    const content = one('.alpha2-content')
    const tabs = all('.alpha2-settings-nav button')
    const layout = () => checkWidth() && fits(content) && tabs.length === 4 &&
      tabs.every(tab => inside(tab, content)) && inside(one('.alpha2-settings-body h2'), content) &&
      all('.alpha2-settings-section, .alpha2-card, .alpha2-diag-section, .control').every(fits)
    expect('general', layout())
    await click('drawer', () => one('button.alpha2-activity-pill'))
    await until('drawerOpen', () => one('.alpha2-drawer'))
    for (const index of [1, 2, 3, 0]) {
      content.scrollTop = content.scrollHeight
      await pause(50)
      tabs[index].click()
      await pause(120)
      expect('tab' + index, layout() && content.scrollTop === 0 &&
        tabs[index].getAttribute('aria-current') === 'true')
      if (index === 1) {
        const panel = await until('accounts', () => one('.agent-account'))
        await until('verified', () => panel.textContent.includes('独立版 0.179.0'))
        expect('choice', !!button('连接 Codex', panel) === !veto && panel.textContent.includes('隔离聊天未启用'))
        expect('cards', panel.querySelectorAll('article').length === 5)
        for (const more of panel.querySelectorAll('button[aria-expanded="false"], details > summary')) more.click()
        await pause(150)
        const buttons = [...panel.querySelectorAll('button[id^="agent-account-"]')]
        expect('noRun', buttons.length >= 5 && buttons.every(control => control.disabled))
        expect('expanded', layout() && [...panel.querySelectorAll('article')].every(fits))
        await click('inspect', () => button('重新检查', panel))
        await until('repeat', () => panel.textContent.includes('独立版 0.179.0') &&
          panel.textContent.includes('隔离聊天未启用'))
      }
    }
    await click('close', () => label('收起活动抽屉'))
    window.dispatchEvent(new Event('libravion:open-agent-settings'))
    await until('agentMenu', () => one('.agent-account'))
    window.dispatchEvent(new Event('libravion:open-settings'))
    await until('generalMenu', () => one('.software-update-settings-card') && layout())
    return 'OK-' + innerWidth + '-startup-settings4-agents5-picker-profile-search-inbox-drawer-switch-refresh'
  }
