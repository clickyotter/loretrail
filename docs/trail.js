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
let chosen = 0
const saved = new Set()
function select(index, view = 'read', focus = false) {
  chosen = index
  const row = examples[chosen]
  for (const item of matches.children)
    item.setAttribute('aria-pressed', Number(item.dataset.index) === chosen)
  if (!row) {
    detail.innerHTML =
      '<h3>没有找到相关会话</h3><p>可以搜索「重试」「上传 403」或「Claude」。</p><button class="source">恢复示例</button>'
    detail.querySelector('button').onclick = reset
    return
  }
  const [provider, title, context, quote, decision, file, line] = row
  const knowledge = view === 'saved',
    source = view === 'source'
  detail.innerHTML = `<small>${knowledge ? '知识库 · 已采纳' : source ? '原始消息 · 已定位' : '会话详情'} &nbsp; / &nbsp; ${provider}</small>
 <h3 tabindex="-1">${knowledge ? '已保存这条决定' : title}</h3>
 <p>${knowledge ? '整理后的笔记与原始摘录分别保留。' : context}</p>
 <blockquote>${knowledge ? decision : quote}</blockquote>
 <button class="accept">${knowledge ? '回到原始证据 ↗' : saved.has(index) ? '查看已采纳的知识' : '采纳为知识 →'}</button>
 ${knowledge ? '<button id="remove">撤销采纳</button>' : ''}
 ${source ? `<a class="source" href="https://github.com/clickyotter/loretrail/blob/main/fixtures/providers/${file}#L${line}" target="_blank" rel="noopener noreferrer">核对示例源文件 · 记录 ${line} ↗</a>` : ''}`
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
    btn.innerHTML = data[1] + '<small>' + data[0] + '</small>'
    btn.onclick = () => {
      select(i)
      if (matchMedia('(max-width:780px)').matches) detail.scrollIntoView({ block: 'nearest' })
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
el('copy').onclick = async () => {
  const code = document.querySelector('pre code')
  try {
    await navigator.clipboard.writeText(code.textContent)
    el('copy').textContent = '已复制'
  } catch {
    const selection = window.getSelection()
    selection.selectAllChildren(code)
    el('copy').textContent = '已选中，请手动复制'
  }
  setTimeout(() => (el('copy').textContent = '复制命令'), 2400)
}
reset()

// Points follow two closed paths drawn in the same coordinate space as the light trails.
const field = document.querySelector('.flux svg')
const motion = window.matchMedia('(prefers-reduced-motion: reduce)')
const ns = 'http://www.w3.org/2000/svg'
function syncLight() {
  field.querySelectorAll('circle').forEach((el) => el.remove())
  if (motion.matches) return
  for (let i = 0; i < 24; i++) {
    const dot = document.createElementNS(ns, 'circle')
    dot.setAttribute('r', i % 5 ? '1.9' : '3.5')
    dot.setAttribute('fill', i % 3 ? '#bffaff' : '#ffffff')
    const travel = document.createElementNS(ns, 'animateMotion')
    travel.setAttribute('path', document.getElementById(i % 3 ? 'track' : 'orbit').getAttribute('d'))
    travel.setAttribute('dur', (i % 3 ? 10 : 14) + 's')
    travel.setAttribute('begin', -i * 1.731 + 's')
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

// Only the six first-party, static palettes affect this in-page demo.
const workbench = document.querySelector('.workbench')
function previewPalette(link) {
  const card = link.closest('.sample')
  for (const key of ['canvas', 'surface', 'nav', 'ink', 'accent', 'blue', 'violet', 'edge', 'tint']) {
    workbench.style.setProperty('--' + key, card.style.getPropertyValue('--' + key))
  }
  workbench.classList.add('themed')
  el('preview-name').textContent = card.querySelector('.mini-body b').textContent
}
for (const link of document.querySelectorAll('.mini[data-palette]')) {
  link.addEventListener('click', () => previewPalette(link))
}
previewPalette(document.querySelector('[data-palette="orbit"]'))
