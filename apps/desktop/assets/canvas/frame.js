// Taken word for word from `Sources/Canvas/CanvasPage.swift`.
const parse=t=>new DOMParser().parseFromString(t,'text/html');
const whole=d=>'<!doctype html>\n'+d.documentElement.outerHTML+'\n';
// Runs inside each design: how tall it is, what is under a point, what was pressed, and how it looks in each state. Nothing else.
const spy=`(()=>{const own=e=>{while(e&&e.nodeType===1&&!e.hasAttribute('data-b'))e=e.parentElement;return e};
const brief=t=>{t=t.trim().replace(/\\s+/g,' ');return t.length>34?t.slice(0,34).replace(/\\s+\\S*$/,'')+'…':t};
const tell=e=>{const r=e.getBoundingClientRect(),h=e.matches('section,article,header,footer,main,nav,aside,form,div')&&e.querySelector('h1,h2,h3,h4'),t=brief(e.getAttribute('aria-label')||(h?h.innerText:'')||e.innerText||e.getAttribute('alt')||'');return{n:+e.dataset.b,tag:e.tagName.toLowerCase(),name:t,x:r.x,y:r.y,w:r.width,h:r.height}};
const out=m=>parent.postMessage(Object.assign({bruh:1},m),'*');
const chain=e=>{const all=[];for(e=own(e);e&&e.nodeType===1;e=e.parentElement)if(e.dataset.b!==undefined)all.push(+e.dataset.b);return all};
const words=e=>{const b=e&&e.closest&&e.closest('a,button,[role=button],[role=link],summary');return b?(b.getAttribute('aria-label')||b.innerText||'').trim().slice(0,60):''};
let made=0;const rules=()=>{if(made)return;made=1;const walk=(list,home)=>{for(let i=list.length-1;i>=0;i--){const r=list[i];if(r.cssRules&&r.insertRule)walk(r.cssRules,r);
 if(r.selectorText&&/:(hover|active|focus)/.test(r.selectorText)){const s=r.selectorText.replace(/:hover/g,'[data-st~=hover]').replace(/:active/g,'[data-st~=active]').replace(/:focus(-visible|-within)?/g,'[data-st~=focus]');try{home.insertRule(s+'{'+r.style.cssText+'}',i+1)}catch(x){}}}};for(const s of [...document.styleSheets])try{walk(s.cssRules,s)}catch(x){}};
const asks='a,button,[role=button],[aria-describedby],[data-tip],[data-tooltip]';let held=[];
const mood=(k,n)=>{rules();for(const e of held){e.removeAttribute('data-st');if(e.dataset.off){delete e.dataset.off;e.disabled=false}if(e.matches(asks))for(const t of['mouseleave','pointerleave','mouseout'])e.dispatchEvent(new MouseEvent(t,{bubbles:t==='mouseout'}))}held=[];if(!k)return;
 if(n==null)held=[...document.body.querySelectorAll('*')];else{let e=document.querySelector('[data-b="'+Number(n)+'"]');if(!e)return;held=[...e.querySelectorAll('*')];for(;e&&e!==document.body;e=e.parentElement)held.push(e)}
 for(const e of held){if(k==='disabled'){if('disabled' in e&&!e.disabled){e.disabled=true;e.dataset.off=1}continue}e.setAttribute('data-st',k==='active'?'hover active':k);if(k!=='focus'&&e.matches(asks))for(const t of['pointerenter','mouseenter','mouseover'])e.dispatchEvent(new MouseEvent(t,{bubbles:t==='mouseover'}))}};
let live=0,over=null;
addEventListener('message',m=>{const d=m.data;if(!d||!d.bruh)return;if(d.live!==undefined){live=d.live;return}if(d.mood!==undefined)return mood(d.mood,d.n);let e=d.at?own(document.elementFromPoint(d.at[0],d.at[1])):document.querySelector('[data-b="'+Number(d.find)+'"]');if(e&&(e===document.body||e===document.documentElement))e=null;out({re:d.re,el:e?tell(e):null})});
addEventListener('click',e=>{if(!live)return;const a=e.target.closest&&e.target.closest('a[href]');if(a){e.preventDefault();const h=a.getAttribute('href'),t=h[0]==='#'&&h.length>1&&document.getElementById(h.slice(1));if(t&&live===2)t.scrollIntoView({behavior:matchMedia('(prefers-reduced-motion:reduce)').matches?'auto':'smooth'})}out({tap:chain(e.target),words:words(e.target)})},true);
addEventListener('submit',e=>e.preventDefault(),true);
addEventListener('pointerover',e=>{if(!live||e.target===over)return;over=e.target;out({over:chain(e.target)})},true);
addEventListener('keydown',e=>{if(live&&e.key==='Escape')out({esc:1})});
addEventListener('wheel',e=>{if(live!==1)return;for(let a=e.target;a&&a!==document.body&&a.nodeType===1;a=a.parentElement){const s=getComputedStyle(a);if(/(auto|scroll)/.test(s.overflowY)&&a.scrollHeight>a.clientHeight+1&&(e.deltaY>0?a.scrollTop+a.clientHeight<a.scrollHeight-1:a.scrollTop>0))return;if(/(auto|scroll)/.test(s.overflowX)&&a.scrollWidth>a.clientWidth+1&&Math.abs(e.deltaX)>Math.abs(e.deltaY))return}e.preventDefault();out({wheel:[e.deltaX,e.deltaY,e.ctrlKey||e.metaKey?1:0,e.clientX,e.clientY]})},{passive:false});
let last=0;const size=()=>{const b=document.body;if(!b)return;const m=getComputedStyle(b),r=b.getBoundingClientRect();let h=r.bottom+scrollY+(parseFloat(m.marginBottom)||0);const s=document.documentElement.scrollHeight;if(s>innerHeight+1)h=Math.max(h,s);h=Math.ceil(h);if(Math.abs(h-last)>1){last=h;out({size:h})}};
addEventListener('load',()=>{size();new ResizeObserver(size).observe(document.body);setTimeout(size,400)})})()`;
// On the canvas the frame is as tall as the design, so a height measured from the window would grow without end. On the stage it has a window of its own.
function dress(html,tall,free){const d=parse(html);[...d.body.querySelectorAll('*')].forEach((e,i)=>e.setAttribute('data-b',i));
 d.querySelectorAll('meta[http-equiv],base').forEach(e=>e.remove());
 const c=d.createElement('meta');c.httpEquiv='Content-Security-Policy';c.content="default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src bruh-canvas: data: blob:; font-src data:; media-src data: blob:; form-action 'none'";d.head.prepend(c);
 if(!free){const px=t=>t.replace(/(-?[\d.]+)\s*[sdl]?vh\b/g,(m,n)=>(n*tall/100)+'px');
 d.querySelectorAll('style').forEach(s=>s.textContent=px(s.textContent));d.body.querySelectorAll('[style*="vh"]').forEach(e=>e.setAttribute('style',px(e.getAttribute('style'))))}
 const s=d.createElement('script');s.textContent=spy;d.head.append(s);const q=d.createElement('style');q.textContent=free?'':'html{overflow:hidden}';d.head.append(q);return whole(d)}
// Which way out of a screen answers to what was pressed: the closest element first, then the whole screen, and at last a button with the name of another screen.
const plain=t=>t.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase().replace(/[^a-z0-9]+/g,' ').trim();
function wayOut(hops,id,text,m,names){const own=hops.filter(h=>h.from===id&&h.when===(m.tap?'press':'over'));if(own.length){const d=parse(text),all=[...d.body.querySelectorAll('*')];
  for(const n of m.tap||m.over)for(const h of own){if(!h.path)continue;let e=null;try{e=d.body.querySelector(h.path)}catch(x){}if(e&&all.indexOf(e)===n)return h}
  const any=own.find(h=>!h.path);if(any)return any}
 if(m.tap&&m.words){const w=plain(m.words),to=w&&Object.keys(names).find(k=>k!==id&&plain(names[k])===w);if(to)return{to,how:'push'}}return null}
