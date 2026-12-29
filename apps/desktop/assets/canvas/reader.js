// Taken word for word from `Sources/Canvas/Reference.swift`: what is read of a page given as a reference.
(() => {
  const t = s => (s || '').replace(/\s+/g, ' ').trim()
  const cs = e => e ? getComputedStyle(e) : null
  const b = cs(document.body), h = cs(document.querySelector('h1,h2'))
  const btn = cs(document.querySelector('button, a[class*=btn], a[class*=button], [role=button]'))
  const count = {}
  for (const e of [...document.querySelectorAll('body *')].slice(0, 1500)) {
    const st = getComputedStyle(e)
    for (const c of [st.backgroundColor, st.color]) if (c && c !== 'rgba(0, 0, 0, 0)' && c !== 'transparent') count[c] = (count[c] || 0) + 1
  }
  const colors = Object.entries(count).sort((a, b) => b[1] - a[1]).slice(0, 8).map(e => e[0])
  const heads = [...document.querySelectorAll('h1,h2,h3')].slice(0, 28).map(e => e.tagName.toLowerCase() + ': ' + t(e.innerText).slice(0, 90)).filter(x => x.length > 5)
  const nav = [...new Set([...document.querySelectorAll('nav a, header a')].slice(0, 16).map(e => t(e.innerText)).filter(x => x && x.length < 30))]
  const meta = document.querySelector('meta[name=description], meta[property="og:description"]')
  return JSON.stringify({
    title: document.title, description: meta ? meta.content : '',
    font: b ? b.fontFamily + ', ' + b.fontSize : '', background: b ? b.backgroundColor : '', text: b ? b.color : '',
    heading: h ? h.fontFamily + ', ' + h.fontSize + ', peso ' + h.fontWeight + ', ' + h.color + ', interletra ' + h.letterSpacing : '',
    button: btn ? 'fondo ' + btn.backgroundColor + ', texto ' + btn.color + ', radio ' + btn.borderRadius + ', relleno ' + btn.padding : '',
    colors, heads, nav, height: document.documentElement.scrollHeight, body: t(document.body ? document.body.innerText : '').slice(0, 2200)
  })
})()
