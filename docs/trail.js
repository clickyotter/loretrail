const examples = [
  [
    'Codex',
    '修复上传 403，排查临时凭证失效',
    '根因是复用过期凭证。刷新后小文件上传已通过，大文件还需复测。',
    '确认采用提前两分钟刷新，待办是验证断点续传。',
    '上传时提前两分钟刷新临时凭证，并复测断点续传。',
    'codex/sessions/rollout-demo-403.jsonl',
    5,
  ],
  [
    'Codex · 子会话',
    '验证上传 403 的重试边界',
    '在验证重试逻辑时复现了令牌失效。',
    '复现了失效令牌，建议保留重试上限的回归用例。',
    '保留覆盖失效令牌和重试上限的回归用例。',
    'codex/sessions/rollout-demo-child.jsonl',
    4,
  ],
  [
    'Claude Code',
    '上传 403 的复测清单',
    '测试记录中列出了需要一起检查的场景。',
    '经验是同时验证超时、并发和跨窗口刷新，测试报告已保存到 qa/upload.md。',
    '复测时覆盖超时、并发和跨窗口刷新。',
    'claude/retry.jsonl',
    2,
  ],
]
const el = (id) => document.getElementById(id)
const input = el('search'),
  matches = el('matches'),
  detail = el('detail')
const saved = new Set()
function select(index, view = 'read', focus = false) {
  for (const item of matches.children) {
    const id = Number(item.dataset.index)
    item.setAttribute('aria-pressed', id === index)
    item.classList.toggle('saved', saved.has(id))
  }
  if (!examples[index]) {
    detail.innerHTML =
      '<h3>没有找到相关会话</h3><p>试试搜索「重试」「上传 403」或「Claude」。</p><button class="source">显示全部示例</button>'
    detail.querySelector('button').onclick = () => {
      input.value = ''
      search()
      input.focus()
    }
    return
  }
  // All message text and paths below come from the three public fixtures, never the search field.
  const [provider, title, context, quote, decision, file, line] = examples[index]
  const knowledge = view === 'saved'
  const source = view === 'source'
  const step = knowledge ? 1 : source ? 2 : 0
  const steps = ['查找会话', '采纳知识', '回到原话']
    .map((label, n) => `<li ${n === step ? 'aria-current="step"' : ''}><span>${n < step ? '✓' : n + 1}</span>${label}</li>`)
    .join('')
  detail.innerHTML = `
    <ol aria-label="体验步骤">${steps}</ol>
    <h3 tabindex="-1">${knowledge ? '已采纳为知识' : source ? '已定位到原始消息' : title}</h3>
    <p>${knowledge ? '整理后的笔记与原始摘录分别保留。' : source ? title : context}</p>
    <blockquote>
      <small>${knowledge ? '知识库 · 上传服务' : provider + ' · 记录 0' + line}</small>
      ${knowledge ? decision : quote}
    </blockquote>
    <div class="detail-actions">
      <button class="accept">${knowledge ? '回到原始证据' : saved.has(index) ? '查看已采纳的知识' : '采纳为知识'} <svg aria-hidden="true" class="icon"><use href="#i-arrow"/></svg></button>
      ${knowledge ? '<button id="remove">撤销采纳</button>' : ''}
      ${source ? `<a class="source" href="https://github.com/clickyotter/loretrail/blob/main/fixtures/providers/${file}#L${line}" target="_blank" rel="noopener noreferrer">核对示例源文件 · 记录 ${line} ↗</a>` : ''}
    </div>`
  detail.querySelector('.accept').onclick = () => {
    saved.add(index)
    select(index, knowledge ? 'source' : 'saved', true)
  }
  if (knowledge)
    el('remove').onclick = () => {
      saved.delete(index)
      select(index, 'read', true)
    }
  if (focus) detail.querySelector('h3').focus({ preventScroll: true })
}
function search() {
  const tokens = input.value.trim().toLowerCase().split(/\s+/)
  matches.replaceChildren()
  examples.forEach((data, i) => {
    if (!tokens.every((q) => data.slice(0, 4).join(' ').toLowerCase().includes(q))) return
    const btn = document.createElement('button')
    btn.dataset.index = i
    const mark = i === 2 ? 'claude' : 'codex'
    btn.innerHTML = `<small><svg class="icon" aria-hidden="true"><use href="#i-${mark}"/></svg>${data[0]}<span>已采纳</span></small>${data[1]}`
    btn.onclick = () => {
      select(i)
      if (matchMedia('(max-width: 760px)').matches) detail.scrollIntoView({ block: 'nearest' })
    }
    matches.append(btn)
  })
  el('total').textContent = matches.children.length + ' 个匹配会话'
  select(matches.children.length ? Number(matches.firstChild.dataset.index) : -1)
}
function reset() {
  input.value = '上传 403'
  saved.clear()
  search()
}
input.oninput = search
el('reset').onclick = reset
el('replay').onclick = () => {
  input.value = '上传 403'
  search()
  select(0, 'source')
}
for (const button of document.querySelectorAll('.code button')) {
  const code = button.parentElement.querySelector('pre code')
  let timer
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(code.textContent)
      button.textContent = '已复制'
    } catch {
      window.getSelection()?.selectAllChildren(code)
      button.textContent = '手动复制'
    }
    clearTimeout(timer)
    timer = setTimeout(() => (button.textContent = '复制命令'), 2400)
  }
}
reset()


const toggle = el('toggle')
const menu = el('menu')
function setMenu(open) {
  toggle.setAttribute('aria-expanded', open)
  menu.classList.toggle('expanded', open)
}
toggle.onclick = (event) => {
  const open = !menu.classList.contains('expanded')
  setMenu(open)
  if (open && event.detail === 0) menu.querySelector('a').focus()
}
document.addEventListener('click', (event) => {
  if (!toggle.contains(event.target)) setMenu(false)
})
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && menu.classList.contains('expanded')) {
    setMenu(false)
    toggle.focus()
  }
})
document.addEventListener('focusin', (event) => {
  if (!event.target.closest('header')) setMenu(false)
})

// The outlines follow the nine rectangles of architecture-zh-CN.svg in its original viewBox.
const docs = 'https://github.com/clickyotter/loretrail/blob/main/docs/'
const modules = [
  [40, 40, '本机会话', '桌面版启动时检查当前账号的已知历史目录，空闲时每 45 秒检查一次。你也可以手动添加目录，或在数据来源中暂停自动发现。', '查看来源', '#support'],
  [422, 40, '26 类只读适配器', '读取器按客户端格式解析记录，检查项目范围并过滤敏感信息。少数格式需要先导出文件或创建离线快照。', '支持格式与限制', docs + 'compatibility.md'],
  [804, 40, '本地索引', 'SQLite 默认只保留会话元数据。按目录开启正文检索后，才会建立相应的全文索引。数据库未整库加密。', '了解存储范围', '#privacy'],
  [804, 217, '检索与分类', '在本机查找关键词、标记重复会话、查看评分依据。搜索和规则分析都不需要模型密钥。', '动手搜索', '#demo'],
  [422, 217, '会话审阅', '在桌面端或命令行核对上下文。决定值得保留时，可以把它记成一条知识，保留引用和原始消息的位置。', '体验审阅', '#demo'],
  [40, 217, '可选 AI 助手', '在桌面端核对片段和目标后再发送。模型可以提出带引用的草稿和清理建议，不能替你执行删除。', '选择接入方式', '#ai'],
  [40, 435, '知识库', '保存决策、事实、经验、成果或待办，回看时重新核对消息。独立 CLI 可将一个项目的知识限时分享给智能体，会话片段须单独开启。', '查看 CLI 接入指南', docs + 'cli.md'],
  [422, 435, '本地整理', '确认预览后，可以在知迹里归档或隐藏会话，之后仍可恢复。操作会留下审计记录，不会改动客户端里的原始历史。', '查看数据隐私', '#privacy'],
  [804, 435, 'Codex 原生操作', '只有 Codex 支持单独授权的原生操作。逐条预览并确认后，通过 app-server 执行并回查结果。永久删除还需输入确认文字。', '查看必要条件', docs + 'compatibility.md#native-codex-actions'],
]
const inspector = el('inspector')
const diagram = document.querySelector('.diagram')
const compactNames = ['本机会话', '只读接入', '本地索引', '检索分类', '会话审阅', 'AI 助手', '知识库', '本地整理', 'Codex 原生']
const hotspots = modules.map(([x, y, name], i) => {
  const node = document.createElement('button')
  node.style.left = x / 1112 * 100 + '%'
  node.style.top = y / 609 * 100 + '%'
  node.style.width = 268 / 1112 * 100 + '%'
  node.style.height = (y === 435 ? 134 : 120) / 609 * 100 + '%'
  node.setAttribute('aria-label', name)
  node.dataset.label = compactNames[i]
  node.setAttribute('aria-controls', 'explanation')
  node.onclick = () => showModule(i)
  diagram.append(node)
  return node
})
let activeModule = 0
function showModule(index) {
  activeModule = (index + modules.length) % modules.length
  const [, , name, description, action, href] = modules[activeModule]
  hotspots.forEach((button, i) => button.setAttribute('aria-pressed', i === activeModule))
  inspector.style.setProperty('--current', getComputedStyle(hotspots[activeModule]).color)
  el('position').textContent = String(activeModule + 1).padStart(2, '0') + ' / 09'
  el('node-name').textContent = name
  el('node-description').textContent = description
  el('node-link').textContent = action + (href.startsWith('#') ? ' →' : ' ↗')
  el('node-link').href = href
}
el('back').onclick = () => showModule(activeModule - 1)
el('next').onclick = () => showModule(activeModule + 1)
inspector.hidden = false
showModule(0)
function revealSources() {
  if (location.hash === '#support') el('support').open = true
}
el('node-link').onclick = () => {
  if (el('node-link').hash === '#support') el('support').open = true
}
window.addEventListener('hashchange', revealSources)
revealSources()

// Only the six first-party, static palettes affect this in-page demo.
const workbench = document.querySelector('.workbench')
function previewPalette(link) {
  const card = link.closest('.sample')
  for (const key of ['canvas', 'surface', 'nav', 'ink', 'accent', 'blue', 'violet', 'edge', 'tint']) {
    workbench.style.setProperty('--' + key, card.style.getPropertyValue('--' + key))
  }
  el('preview-name').textContent = card.querySelector(':scope > div > b').textContent
  el('preview-name').parentElement.setAttribute('aria-label', '选择演示主题，当前为' + el('preview-name').textContent)
  document.querySelectorAll('.mini').forEach((mini) => {
    if (link === mini) mini.setAttribute('aria-current', 'true')
    else mini.removeAttribute('aria-current')
  })
}
for (const link of document.querySelectorAll('.mini[data-palette]')) {
  link.addEventListener('click', () => previewPalette(link))
}
previewPalette(document.querySelector('[data-palette="orbit"]'))

// A few points of light run along the illustration, only while it is visible.
const stream = el('stream')
const field = stream.ownerSVGElement
const motion = matchMedia('(prefers-reduced-motion: reduce)')
function syncLight() {
  field.querySelectorAll('circle').forEach((dot) => dot.remove())
  if (motion.matches) return
  for (let i = 0; i < 10; i++) {
    const dot = document.createElementNS(field.namespaceURI, 'circle')
    dot.setAttribute('r', i % 3 ? '2.5' : '4')
    dot.setAttribute('fill', '#e3ffff')
    const travel = document.createElementNS(field.namespaceURI, 'animateMotion')
    travel.setAttribute('path', stream.getAttribute('d'))
    travel.setAttribute('dur', '13s')
    travel.setAttribute('begin', -i * 1.72 + 's')
    travel.setAttribute('repeatCount', 'indefinite')
    dot.append(travel)
    field.append(dot)
  }
}
syncLight()
motion.addEventListener('change', syncLight)
new IntersectionObserver(([entry]) => {
  if (entry.isIntersecting) field.unpauseAnimations()
  else field.pauseAnimations()
}).observe(field)
