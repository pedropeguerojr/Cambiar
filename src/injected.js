// Runs in each page, in the page's own world: it needs the globals sites leave there. So the page
// can see all of this and can send the same messages, and the app checks everything it's told.
(() => {
  if (window.__ts) return;
  const SKIP = new Set(['SCRIPT','STYLE','NOSCRIPT','TEMPLATE','HEAD','META','LINK','TITLE','IFRAME',
    'CANVAS','VIDEO','AUDIO','IMG','PICTURE','SOURCE','BR','HR','OBJECT','EMBED','svg','path','g']);
  const HEADING = 'h1,h2,h3,h4,h5,h6,[role="heading"]';
  const CODE = 'pre,code,kbd,samp,tt';
  const ROLES = ['head', 'body'];
  const configs = {};            // role -> { name, generic, scale, lineHeight, tracking }
  const sizes = { head: new Set(), body: new Set() };
  const originalStack = {};
  let stats = {};
  let sheet = null, styleEl = null;
  let headMin = 24;

  function resetStats() {
    stats = {};
    for (const r of ROLES) stats[r] = { chars: 0, tags: {}, variants: {}, stacks: {}, sizes: {}, lead: 0, sample: '' };
  }
  resetStats();

  function measureBase() {
    const base = parseFloat(getComputedStyle(document.body || document.documentElement).fontSize) || 16;
    // Text noticeably larger than body copy counts as a headline even without an <h1>-<h6> tag.
    headMin = Math.max(22, base * 1.45);
  }

  function ensureSheet() {
    if (sheet || styleEl) return;
    try {
      sheet = new CSSStyleSheet();
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    } catch (e) {
      sheet = null;
      styleEl = document.createElement('style');
      styleEl.id = '__ts_style';
      (document.head || document.documentElement).appendChild(styleEl);
    }
  }

  const round = (v) => Math.round(v * 100) / 100;

  // Picked elements: id -> { id, el, similar (selector for elements like it), scope ('one'|'all'),
  // sizes (Set of original px sizes), stack (original font-family) }
  const picks = {};
  let pickCount = 0;
  // The picked element and any layered copies of it carry data-ts-pick; "all" adds elements like it.
  const pickSelector = (p) => (p.scope === 'all' && p.similar)
    ? `${p.similar}, [data-ts-pick="${p.id}"]` : `[data-ts-pick="${p.id}"]`;
  // Two ID-level :not()s beat the headline/body rules, whatever their specificity.
  const BOOST2 = ':not(#__ts_a):not(#__ts_b)';
  const NOT_CODE = ':not(pre,code,kbd,samp,tt,pre *,code *)';

  function cssForPick(c, p) {
    const sel = pickSelector(p);
    // A heading level beats Headlines; text picked on the page beats both.
    const BOOST = p.level ? ':not(#__ts_a)' : BOOST2;
    const scope = (p.level && p.level[0] === 'b') ? `:is(${sel})` : `:is(:is(${sel}), :is(${sel}) *)`;
    const decl = [];
    if (c.name) decl.push(`font-family:"${c.name}",${p.stack || c.generic || 'sans-serif'} !important`);
    if (c.lineHeight) decl.push(`line-height:${c.lineHeight} !important`);
    if (c.tracking) decl.push(`letter-spacing:${round(c.tracking / 100)}em !important`);
    let css = decl.length ? `${scope}${NOT_CODE}${BOOST}{${decl.join(';')}}` : '';
    // Bold words inside the text (b, strong) stay bold: they become "bolder" than the new weight.
    if (c.weight) css += `\n${scope}${NOT_CODE}:not(b,strong)${BOOST}{font-weight:${c.weight} !important}`;
    if (c.scale && Math.abs(c.scale - 1) > 0.001) {
      for (const fs of p.sizes || [])
        css += `\n${scope}[data-ts-fs="${fs}"]${BOOST}{font-size:${round(fs * c.scale)}px !important}`;
    }
    return css;
  }

  // Entire site: every headline and body element. Its specificity (0,1,0) sits below the
  // Headlines/Body rules and selections, so those still win where they set the same property.
  function cssForSite(c) {
    const sel = '[data-ts-role="head"],[data-ts-role="body"]';
    const decl = [];
    if (c.name) decl.push(`font-family:"${c.name}",${originalStack.body || c.generic || 'sans-serif'} !important`);
    if (c.lineHeight) decl.push(`line-height:${c.lineHeight} !important`);
    if (c.tracking) decl.push(`letter-spacing:${round(c.tracking / 100)}em !important`);
    let css = decl.length ? `:is(${sel}){${decl.join(';')}}` : '';
    if (c.weight) css += `\n:is(${sel}):not(b,strong){font-weight:${c.weight} !important}`;
    return css;
  }

  function cssFor(role) {
    const c = configs[role];
    if (!c) return '';
    if (role === 'site') return cssForSite(c);
    if (picks[role]) return cssForPick(c, picks[role]);
    const sel = `[data-ts-role="${role}"]`;
    const other = role === 'head' ? 'body' : 'head';
    // Skip containers that hold the other kind of text, so body settings don't
    // leak into headlines through inheritance (and vice versa).
    const base = `${sel}${sel}${sel}:not(:has([data-ts-role="${other}"]))`;
    const decl = [];
    if (c.name) decl.push(`font-family:"${c.name}",${originalStack[role] || c.generic || 'sans-serif'} !important`);
    if (c.lineHeight) decl.push(`line-height:${c.lineHeight} !important`);
    if (c.tracking) decl.push(`letter-spacing:${round(c.tracking / 100)}em !important`);
    let css = decl.length ? `${base}{${decl.join(';')}}` : '';
    if (c.weight) css += `\n${base}:not(b,strong){font-weight:${c.weight} !important}`;
    if (c.scale && Math.abs(c.scale - 1) > 0.001) {
      for (const fs of sizes[role])
        css += `\n${base}[data-ts-fs="${fs}"]{font-size:${round(fs * c.scale)}px !important}`;
    }
    return css;
  }

  function rebuild() {
    ensureSheet();
    const css = ['site', ...ROLES, ...Object.keys(picks)].map(cssFor).filter(Boolean).join('\n');
    if (sheet) {
      sheet.replaceSync(css);
      if (!document.adoptedStyleSheets.includes(sheet))
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    } else {
      styleEl.textContent = css;
      if (!styleEl.isConnected) (document.head || document.documentElement).appendChild(styleEl);
    }
  }

  // Measure original styles with our overrides switched off, so new content isn't
  // measured at an already-scaled size.
  function withOverridesOff(fn) {
    const target = sheet || (styleEl && styleEl.sheet);
    const active = target && Object.keys(configs).length;
    if (active) target.disabled = true;
    try { fn(); } finally { if (active) target.disabled = false; }
  }

  const primaryOf = (stack) => (stack.split(',')[0] || '').trim().replace(/^['"]|['"]$/g, '');

  function variantOf(cs) {
    let w = parseInt(cs.fontWeight, 10) || 400;
    w = Math.min(900, Math.max(100, Math.round(w / 100) * 100));
    return w + (cs.fontStyle === 'normal' ? '' : 'i');
  }

  function roleOf(el, cs) {
    if (el.closest(CODE)) return 'code';
    if (el.closest(HEADING)) return 'head';
    if (parseFloat(cs.fontSize) >= headMin) return 'head';
    return 'body';
  }

  let dirty = false, newSizes = false;

  // Text kept for screen readers only (clipped to 1px, "sr-only" / "visually-hidden"): not shown, so
  // it doesn't count as page text, get outlined, or get picked.
  function clippedAway(el, cs) {
    for (let e = el, i = 0; e && i < 3; e = e.parentElement, i++) {
      const s = i === 0 && cs ? cs : getComputedStyle(e);
      if (s.clip && s.clip !== 'auto' && s.position === 'absolute') return true;
      if (/inset\(\s*(50%|[0-9.]+% [0-9.]+% 9\d)/.test(s.clipPath)) return true;
      if (s.overflow === 'hidden' && (parseFloat(s.width) <= 2 || parseFloat(s.height) <= 2)) return true;
    }
    return false;
  }

  function tag(el) {
    if (el.nodeType !== 1 || SKIP.has(el.tagName) || el.hasAttribute('data-ts-role')) return;
    const cs = getComputedStyle(el);
    const role = roleOf(el, cs);
    el.setAttribute('data-ts-role', role);
    const s = stats[role];
    if (!s) return;

    const fs = round(parseFloat(cs.fontSize) || 16);
    el.setAttribute('data-ts-fs', fs);
    if (!sizes[role].has(fs)) { sizes[role].add(fs); newSizes = true; }

    let n = 0, sample = '';
    for (const c of el.childNodes) {
      if (c.nodeType !== 3) continue;
      const t = c.nodeValue.replace(/\s+/g, ' ').trim();
      if (!t) continue;
      n += t.length;
      if (sample.length < 80) sample += (sample ? ' ' : '') + t;
    }
    if (!n || cs.display === 'none' || cs.visibility === 'hidden' || clippedAway(el, cs)) return;
    // A text block: its own text is a real part of what it holds (not a nav or page wrapper with
    // a stray word). Body styles apply to these, so they don't leak into whole containers.
    if (role === 'body' && el !== document.body &&
        n >= 0.3 * ((el.textContent || '').replace(/\s+/g, ' ').trim().length || 1)) el.setAttribute('data-ts-txt', '');
    s.chars += n;
    const t = el.tagName.toLowerCase();
    s.tags[t] = (s.tags[t] || 0) + n;
    const v = variantOf(cs);
    s.variants[v] = (s.variants[v] || 0) + n;
    s.sizes[fs] = (s.sizes[fs] || 0) + n;
    const lh = cs.lineHeight === 'normal' ? 1.2 : (parseFloat(cs.lineHeight) / fs || 1.2);
    s.lead += Math.min(3, lh) * n;
    s.stacks[cs.fontFamily] = (s.stacks[cs.fontFamily] || 0) + n;
    if (s.sample.length < 60) s.sample = (s.sample ? s.sample + ' ' : '') + sample.slice(0, 80);
    dirty = true;
  }

  function tagTree(root) {
    if (!root || root.nodeType !== 1) return;
    tag(root);
    for (const el of root.querySelectorAll('*')) tag(el);
  }

  const topKey = (o) => Object.entries(o).sort((a, b) => b[1] - a[1]).map(e => e[0])[0] || '';

  // The text styles the page uses: heading levels (h1…h6) and, when body text comes in more than
  // one size, each body size. Each has a key ("h2", "b16"), a name, a count and its size.
  const directTextOf = (el) => [...el.childNodes].some(n => n.nodeType === 3 && n.nodeValue.trim());
  const levelSelector = (key) => key[0] === 'h' ? key : `[data-ts-role="body"][data-ts-txt][data-ts-fs="${key.slice(1)}"]`;
  function textLevels() {
    const out = [];
    for (let i = 1; i <= 6; i++) {
      const els = [...document.querySelectorAll('h' + i)].filter(e => e.textContent.trim() && !e.closest('[data-ts-role="ui"]'));
      if (!els.length) continue;
      const counts = {};
      for (const e of els.slice(0, 60)) {
        const fs = e.getAttribute('data-ts-fs') || round(parseFloat(getComputedStyle(e).fontSize));
        counts[fs] = (counts[fs] || 0) + 1;
      }
      out.push({ key: 'h' + i, role: 'head', name: 'Heading ' + i, count: els.length, size: parseFloat(topKey(counts)) || 0 });
    }
    // Body sizes that carry a real share of the text (not one stray label).
    const bs = stats.body.sizes, total = Object.values(bs).reduce((a, b) => a + b, 0);
    const sizes = Object.entries(bs).filter(([, n]) => n >= Math.max(30, total * 0.015))
      .map(([fs]) => parseFloat(fs)).sort((a, b) => b - a).slice(0, 6);
    if (sizes.length > 1) {
      // Named by size, the way type scales usually are (so a long footer doesn't become "Body").
      const nameOf = (fs) => fs >= 24 ? 'Display' : fs >= 19 ? 'Lead' : fs >= 17 ? 'Large'
        : fs >= 15 ? 'Body' : fs >= 13 ? 'Small' : fs >= 11 ? 'Caption' : 'Fine Print';
      const names = {};
      for (const fs of sizes) names[fs] = nameOf(fs);
      for (const fs of sizes) {
        const count = [...document.querySelectorAll(levelSelector('b' + fs))].filter(directTextOf).length;
        if (count) out.push({ key: 'b' + fs, role: 'body', name: names[fs] || 'Body', count, size: fs });
      }
    }
    return out;
  }

  // How the site sets its fonts, so export can speak its language: Tailwind (and which version),
  // Next.js and next/font, the CSS variables that hold the head/body fonts, an existing Google
  // Fonts link, and hosted site builders. Reads computed styles only, so it works with
  // cross-origin stylesheets too.
  function detectStack() {
    const out = {};
    try {
      const vars = {};
      for (const el of [document.documentElement, document.body]) {
        if (!el) continue;
        const cs = getComputedStyle(el);
        for (let i = 0; i < cs.length; i++) {
          const p = cs[i];
          if (p.startsWith('--') && !(p in vars)) vars[p] = cs.getPropertyValue(p).trim();
        }
      }
      const norm = (s) => (s || '').replace(/["']/g, '').replace(/\s*,\s*/g, ',').trim().toLowerCase();
      const varFor = (stack) => {
        const n = norm(stack);
        if (!n) return null;
        const hits = Object.keys(vars).filter(k => !k.startsWith('--tw-') && norm(vars[k]) === n);
        // Prefer a name that says "font", then the shortest.
        hits.sort((a, b) => (/font/.test(b) - /font/.test(a)) || a.length - b.length);
        return hits[0] || null;
      };
      out.headVar = varFor(originalStack.head);
      out.bodyVar = varFor(originalStack.body);
      const names = Object.keys(vars);
      let tw = names.some(k => k.startsWith('--tw-'));
      if (!tw) {
        // Responsive prefixes (md:flex) are a strong Tailwind tell even when no --tw- vars are set.
        let n = 0;
        for (const el of document.querySelectorAll('[class]')) {
          const c = typeof el.className === 'string' ? el.className : '';
          if (/(^|\s)(sm|md|lg|xl):[a-z-]+/.test(c) && ++n >= 5) break;
        }
        tw = n >= 5;
      }
      out.tailwind = tw ? (('--default-font-family' in vars || '--spacing' in vars) ? 4 : 3) : 0;
      out.next = !!(window.__NEXT_DATA__ || document.querySelector('script[src*="/_next/"], link[href*="/_next/"]'));
      // next/font: hashed family names ("__Inter_d65c78") or "… Fallback" metric fallbacks, its
      // className/variable classes, or fonts preloaded from /_next/…/media/.
      const stacks = (originalStack.body || '') + ',' + (originalStack.head || '');
      out.nextFont = out.next && (/(^|,)\s*["']?__[A-Za-z]/.test(stacks) || / Fallback["']?\s*(,|$)/.test(stacks)
        || !!document.querySelector('[class*="_className"], [class*="__variable"], link[as="font"][href*="/_next/"]'));
      out.googleLink = !!document.querySelector('link[href*="fonts.googleapis.com/css"]');
      const gen = (document.querySelector('meta[name="generator"]')?.content || '').toLowerCase();
      out.platform = document.documentElement.hasAttribute('data-wf-site') || gen.includes('webflow') ? 'Webflow'
        : window.Static?.SQUARESPACE_CONTEXT || gen.includes('squarespace') ? 'Squarespace'
        : gen.includes('wix') ? 'Wix'
        : gen.includes('framer') || document.querySelector('[data-framer-name]') ? 'Framer'
        : window.Shopify ? 'Shopify'
        : gen.includes('wordpress') ? 'WordPress'
        : gen.includes('ghost') ? 'Ghost'
        : null;
    } catch (e) {}
    return out;
  }

  function post() {
    const out = ROLES.map(r => {
      const s = stats[r];
      if (topKey(s.stacks)) originalStack[r] = topKey(s.stacks);
      const stack = originalStack[r] || '';
      return {
        role: r, stack, primary: primaryOf(stack), chars: s.chars, tags: s.tags,
        variants: Object.keys(s.variants), sample: s.sample,
        size: parseFloat(topKey(s.sizes)) || (r === 'head' ? 32 : 16),
        sizes: Object.keys(s.sizes).map(Number).sort((a, b) => b - a),
        leading: s.chars ? round(s.lead / s.chars) : 1.2
      };
    });
    try { window.webkit.messageHandlers.cambiar.postMessage({ type: 'roles', roles: out, levels: textLevels(), stack: detectStack() }); } catch (e) {}
  }

  let postTimer = null;
  function schedulePost() {
    if (postTimer) return;
    postTimer = setTimeout(() => { postTimer = null; if (dirty) { dirty = false; post(); } }, 250);
  }

  function rescan() {
    withOverridesOff(() => {
      for (const el of document.querySelectorAll('[data-ts-role]:not([data-ts-role="ui"])')) {
        el.removeAttribute('data-ts-role');
        el.removeAttribute('data-ts-fs');
        el.removeAttribute('data-ts-txt');
      }
      resetStats();
      measureBase();
      tagTree(document.body || document.documentElement);
    });
    if (newSizes) { newSizes = false; rebuild(); }
    dirty = true;
    schedulePost();
  }

  const pending = new Set();
  let tagTimer = null;
  const mo = new MutationObserver(muts => {
    for (const m of muts) for (const n of m.addedNodes) if (n.nodeType === 1) pending.add(n);
    if (tagTimer) return;
    tagTimer = setTimeout(() => {
      tagTimer = null;
      withOverridesOff(() => { for (const n of pending) if (n.isConnected) tagTree(n); });
      pending.clear();
      if (newSizes || (sheet && Object.keys(configs).length && !document.adoptedStyleSheets.includes(sheet))) {
        newSizes = false;
        rebuild();
      }
      schedulePost();
    }, 150);
  });

  function toBytes(b64) {
    const bin = atob(b64);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out.buffer;
  }

  // Compare mode: clicking a pane selects it, and panes scroll together.
  let comparing = false, applyingScroll = false, scrollQueued = false;
  const post2 = (msg) => { try { window.webkit.messageHandlers.cambiar.postMessage(msg); } catch (e) {} };
  // Always reported (the app ignores it outside compare mode): the compare flag can't reach a page
  // until this script has run, and a click before then should still select the pane.
  window.addEventListener('pointerdown', () => post2({ type: 'focus' }), true);
  window.addEventListener('scroll', () => {
    if (!comparing || applyingScroll || scrollQueued) return;
    scrollQueued = true;
    requestAnimationFrame(() => {
      scrollQueued = false;
      const max = document.documentElement.scrollHeight - window.innerHeight;
      post2({ type: 'scroll', ratio: max > 0 ? window.scrollY / max : 0 });
    });
  }, { passive: true });

  // A new layout width (device mode, window resize) can switch breakpoints and font sizes.
  let lastWidth = window.innerWidth, resizeTimer = null;
  window.addEventListener('resize', () => {
    if (window.innerWidth === lastWidth) return;
    lastWidth = window.innerWidth;
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(rescan, 300);
  });

  // Select tool -----------------------------------------------------------------------------
  let picking = false, hoverBox = null, hoverLabel = null, hoverEl = null;

  function describe(el) {
    let s = el.tagName.toLowerCase();
    const cls = [...el.classList]
      .filter(c => /^(-?[a-zA-Z_]|--)[\w-]*$/.test(c) && !/\d{3,}/.test(c) && c.length < 40)
      .slice(0, 2);
    return s + cls.map(c => '.' + CSS.escape(c)).join('');
  }

  // The element a click means: the nearest element with its own text, inside headline/body text.
  function textTarget(node) {
    let el = node && (node.nodeType === 1 ? node : node.parentElement);
    if (!el || el.closest('[data-ts-role="ui"]') || el.closest(CODE)) return null;
    for (let e = el, i = 0; e && i < 4; e = e.parentElement, i++) {
      if (directTextOf(e) && /^(head|body)$/.test(e.getAttribute('data-ts-role') || '')) return e;
    }
    return /^(head|body)$/.test(el.getAttribute('data-ts-role') || '') ? el : null;
  }

  function ensureHoverBox() {
    if (hoverBox) return;
    hoverBox = document.createElement('div');
    hoverLabel = document.createElement('div');
    for (const n of [hoverBox, hoverLabel]) n.setAttribute('data-ts-role', 'ui');
    Object.assign(hoverBox.style, {
      position: 'fixed', pointerEvents: 'none', zIndex: '2147483647', display: 'none',
      border: '2px solid #0a84ff', borderRadius: '5px', background: 'rgba(10,132,255,0.08)', boxSizing: 'border-box',
      opacity: '0', transform: 'scale(0.98)',
      // Glide between elements instead of jumping.
      transition: 'left .14s cubic-bezier(.2,.8,.2,1), top .14s cubic-bezier(.2,.8,.2,1), ' +
        'width .14s cubic-bezier(.2,.8,.2,1), height .14s cubic-bezier(.2,.8,.2,1), ' +
        'opacity .12s ease-out, transform .16s cubic-bezier(.2,.8,.2,1)'
    });
    Object.assign(hoverLabel.style, {
      position: 'absolute', left: '-2px', bottom: '100%', marginBottom: '4px', whiteSpace: 'nowrap',
      font: '600 11px/1.4 -apple-system, system-ui, sans-serif', color: '#fff', background: '#0a84ff',
      padding: '2px 6px', borderRadius: '4px', letterSpacing: '0'
    });
    hoverBox.appendChild(hoverLabel);
    document.documentElement.appendChild(hoverBox);
  }

  function showHover(el) {
    const wasShown = !!hoverEl;
    hoverEl = el;
    if (!el) {
      if (hoverBox) { hoverBox.style.opacity = '0'; hoverBox.style.transform = 'scale(0.98)'; }
      return;
    }
    ensureHoverBox();
    const r = el.getBoundingClientRect();
    // Appearing from nothing: place it without gliding, then fade in.
    if (!wasShown) hoverBox.style.transitionProperty = 'opacity, transform';
    Object.assign(hoverBox.style, {
      display: 'block', left: (r.left - 3) + 'px', top: (r.top - 3) + 'px',
      width: (r.width + 6) + 'px', height: (r.height + 6) + 'px'
    });
    if (!wasShown) {
      void hoverBox.offsetWidth;
      hoverBox.style.transitionProperty = '';
    }
    hoverBox.style.opacity = '1';
    hoverBox.style.transform = 'scale(1)';
    hoverLabel.textContent = describe(el) + ' · ' + round(parseFloat(getComputedStyle(el).fontSize)) + 'px';
    hoverLabel.style.top = r.top < 24 ? '100%' : '';
    hoverLabel.style.bottom = r.top < 24 ? '' : '100%';
  }

  // The text under the pointer, not just the element: hovering a container's padding or the gap
  // between blocks selects nothing, and text selects the element that holds it.
  const overText = (node, x, y) => {
    const r = document.createRange();
    r.selectNodeContents(node);
    return [...r.getClientRects()].some(q => x >= q.left - 2 && x <= q.right + 2 && y >= q.top - 2 && y <= q.bottom + 2);
  };

  // Text elements on the page, for finding text under overlays. Refreshed as the page changes.
  let textEls = null, textElsAt = 0;
  function textElements() {
    if (!textEls || performance.now() - textElsAt > 1500) {
      textEls = [...document.querySelectorAll('[data-ts-role="head"],[data-ts-role="body"]')].filter(directTextOf);
      textElsAt = performance.now();
    }
    return textEls;
  }

  // Text drawn under the pointer but covered by something that takes the clicks (a link over a whole
  // tile, or text set to ignore the mouse): the hit-testing APIs never reach it, so look by position.
  function textUnderOverlay(x, y) {
    let best = null, bestArea = Infinity;
    for (const el of textElements()) {
      const b = el.getBoundingClientRect();
      if (x < b.left - 2 || x > b.right + 2 || y < b.top - 2 || y > b.bottom + 2) continue;
      if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      for (const n of el.childNodes) {
        if (n.nodeType !== 3 || !n.nodeValue.trim() || !overText(n, x, y)) continue;
        const area = b.width * b.height;
        if (area < bestArea) { best = n; bestArea = area; }   // the innermost text wins
        break;
      }
    }
    return best;
  }

  function textTargetAt(x, y) {
    const range = document.caretRangeFromPoint ? document.caretRangeFromPoint(x, y) : null;
    let node = range && range.startContainer;
    // Is the pointer really over this text (caretRangeFromPoint snaps to the nearest text)?
    if (!node || node.nodeType !== 3 || !node.nodeValue.trim() || !overText(node, x, y)) node = textUnderOverlay(x, y);
    if (!node) return null;
    let el = node.parentElement;
    if (!el || el.closest('[data-ts-role="ui"]') || el.closest(CODE) || clippedAway(el)) return null;
    // Climb out of inline wrappers that hold nothing else (a <span> alone inside a link).
    for (let i = 0; i < 3; i++) {
      const parent = el.parentElement;
      if (!parent || parent === document.body) break;
      const cs = getComputedStyle(el);
      if (!cs.display.startsWith('inline') || normText(parent) !== normText(el)) break;
      el = parent;
    }
    return textTarget(el) || null;
  }
  const targetFor = (e) => textTargetAt(e.clientX, e.clientY);
  // At most once a frame: looking under overlays reads many positions.
  let moveFrame = 0, lastMove = null;
  const onPickMove = (e) => {
    lastMove = e;
    if (moveFrame) return;
    moveFrame = requestAnimationFrame(() => {
      moveFrame = 0;
      const t = targetFor(lastMove);
      if (t !== hoverEl) showHover(t);
    });
  };
  const swallow = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };
  function onPickClick(e) {
    swallow(e);
    const t = targetFor(e) || (e.isTrusted ? null : textTarget(e.target));
    if (t) {
      if (hoverBox) {
        hoverBox.animate([{ background: 'rgba(10,132,255,0.28)' }, { background: 'rgba(10,132,255,0.08)' }],
                         { duration: 260, easing: 'ease-out' });
      }
      pick(t);
    }
  }
  const onPickKey = (e) => { if (e.key === 'Escape') { swallow(e); post2({ type: 'pickCancel' }); } };

  function setPicking(on) {
    on = !!on;
    if (on === picking) return true;
    picking = on;
    const m = on ? 'addEventListener' : 'removeEventListener';
    window[m]('mousemove', onPickMove, true);
    window[m]('click', onPickClick, true);
    for (const t of ['mousedown', 'mouseup', 'dblclick', 'auxclick']) window[m](t, swallow, true);
    window[m]('keydown', onPickKey, true);
    document.documentElement.style.cursor = on ? 'crosshair' : '';
    if (!on) showHover(null);
    return true;
  }

  function refreshPick(p) {
    let matches;
    try { matches = [...document.querySelectorAll(pickSelector(p))]; } catch (e) { matches = [p.el]; }
    p.sizes = new Set();
    for (const m of matches.slice(0, 400)) {
      for (const e of [m, ...m.querySelectorAll('[data-ts-fs]')].slice(0, 100)) {
        const fs = e.getAttribute('data-ts-fs');
        if (fs) p.sizes.add(Number(fs));
      }
    }
    let similarCount = 1;
    try { similarCount = document.querySelectorAll(p.similar).length; } catch (e) {}
    // A body size counts the elements that hold its text, as the sidebar's list does.
    const count = !p.level ? matches.length
      : p.level[0] === 'b' ? matches.filter(directTextOf).length
      : matches.filter(e => e.textContent.trim()).length;
    return { count, similarCount, sizes: [...p.sizes].sort((a, b) => b - a) };
  }

  // Sites sometimes draw the same text twice, stacked, for a gradient or glow effect. Restyling
  // one copy alone knocks it out of line with the other, so find copies with the same text that
  // sit on top of it.
  const normText = (e) => (e.textContent || '').replace(/\s+/g, ' ').trim();
  function layeredCopies(el) {
    const text = normText(el);
    if (!text) return [];
    const r = el.getBoundingClientRect();
    if (r.width * r.height < 1) return [];
    const seen = new Set([el]);
    const candidates = [
      ...document.querySelectorAll(el.tagName.toLowerCase()),
      ...document.querySelectorAll('[data-ts-role="head"],[data-ts-role="body"]')
    ].slice(0, 6000);
    const out = [];
    for (const c of candidates) {
      if (seen.has(c)) continue;
      seen.add(c);
      if (c.contains(el) || el.contains(c) || c.closest('[data-ts-role="ui"]')) continue;
      const q = c.getBoundingClientRect();
      const w = Math.min(r.right, q.right) - Math.max(r.left, q.left);
      const h = Math.min(r.bottom, q.bottom) - Math.max(r.top, q.top);
      if (w <= 0 || h <= 0) continue;
      if (w * h < 0.5 * Math.min(r.width * r.height, q.width * q.height)) continue;
      if (normText(c) !== text) continue;
      // Keep the outermost matching copy (skip one nested inside a copy we already have).
      if (out.some(o => o.contains(c))) continue;
      for (let i = out.length - 1; i >= 0; i--) if (c.contains(out[i])) out.splice(i, 1);
      out.push(c);
      if (out.length >= 4) break;
    }
    return out;
  }

  function pickLevel(key, name) {
    const id = 'pick' + key;
    const sel = levelSelector(key);
    const all = [...document.querySelectorAll(sel)];
    const el = all.find(e => directTextOf(e) && e.getBoundingClientRect().height > 0) || all.find(e => e.textContent.trim());
    if (!el) return false;
    if (!picks[id]) picks[id] = { id, el, similar: sel, scope: 'all', layered: 0, level: key, levelName: name };
    picks[id].el = el;
    postPick(id, el);
    return true;
  }

  function pick(el) {
    let id = el.getAttribute('data-ts-pick');
    if (!id || !picks[id]) {
      id = 'pick' + (++pickCount);
      el.setAttribute('data-ts-pick', id);
      const copies = layeredCopies(el);
      for (const c of copies) c.setAttribute('data-ts-pick', id);
      picks[id] = { id, el, similar: describe(el), scope: 'one', layered: copies.length };
    }
    postPick(id, el);
  }

  function postPick(id, el) {
    const p = picks[id];
    let info = {};
    withOverridesOff(() => {
      const cs = getComputedStyle(el);
      const fs = round(parseFloat(cs.fontSize) || 16);
      const lh = cs.lineHeight === 'normal' ? 1.2 : (parseFloat(cs.lineHeight) / fs || 1.2);
      const variants = new Set([variantOf(cs)]);
      for (const d of [...el.querySelectorAll('*')].slice(0, 50)) variants.add(variantOf(getComputedStyle(d)));
      p.stack = cs.fontFamily;
      info = { size: fs, leading: round(Math.min(3, lh)), variants: [...variants], stack: cs.fontFamily };
    });
    const r = refreshPick(p);
    const text = (el.textContent || '').replace(/\s+/g, ' ').trim();
    post2({ type: 'picked', pick: {
      id, label: p.similar, sample: text.slice(0, 80), chars: text.length, stack: info.stack,
      primary: primaryOf(info.stack), size: info.size, leading: info.leading, variants: info.variants,
      sizes: r.sizes, count: r.count, similarCount: r.similarCount, scopeAll: p.scope === 'all',
      tag: el.tagName.toLowerCase(), layered: p.layered || 0, text: text.slice(0, 2000),
      level: p.level || null, levelName: p.levelName || null
    } });
  }

  // Briefly outline everything a selection changes, so it's clear what "This Text" or "All" covers.
  function flashPick(id) {
    const p = picks[id];
    if (!p) return 0;
    let matches;
    try { matches = [...document.querySelectorAll(pickSelector(p))]; } catch (e) { matches = [p.el]; }
    matches = matches.filter(m => !m.closest('[data-ts-role="ui"]'));
    // Body sizes match wrappers too; outline only the elements that hold the text.
    if (p.level && p.level[0] === 'b') matches = matches.filter(directTextOf);
    // Outline the outermost match only (not a link and the span inside it too).
    const set = new Set(matches);
    matches = matches.filter(m => { for (let a = m.parentElement; a; a = a.parentElement) if (set.has(a)) return false; return true; });

    // Hidden menus, faded-out slides and text clipped away don't get a box.
    const shown = (m) => {
      if (m.checkVisibility && !m.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
      if (clippedAway(m)) return false;
      return true;
    };
    // The text's own extent, not the full width of its block.
    const textRect = (m) => {
      const range = document.createRange();
      range.selectNodeContents(m);
      const r = range.getBoundingClientRect();
      return (r.width >= 1 && r.height >= 1) ? r : m.getBoundingClientRect();
    };
    // Something else drawn on top (clipped carousel slides, covered menus).
    const onTop = (m, r) => {
      const x = Math.min(Math.max(r.left + r.width / 2, 0), innerWidth - 1);
      const y = Math.min(Math.max(r.top + r.height / 2, 0), innerHeight - 1);
      if (r.top + r.height / 2 < 0 || r.top + r.height / 2 > innerHeight) return true;   // off screen: can't tell
      const hit = document.elementFromPoint(x, y);
      return !hit || m.contains(hit) || hit.contains(m) || set.has(hit) || !!hit.closest('[data-ts-pick="' + id + '"]');
    };

    const boxes = [];
    for (const m of matches) {
      if (!shown(m)) continue;
      const r = textRect(m);
      if (r.width < 2 || r.height < 2) continue;
      if (r.bottom < -200 || r.top > window.innerHeight + 200) continue;
      if (!onTop(m, r)) continue;
      // A layered copy covers the same spot as the original: outline each spot once.
      if (boxes.some(b => Math.abs(b.left - r.left) < 4 && Math.abs(b.top - r.top) < 4)) continue;
      boxes.push(r);
      if (boxes.length >= 60) break;
    }
    for (const r of boxes) {
      const d = document.createElement('div');
      d.setAttribute('data-ts-role', 'ui');
      Object.assign(d.style, {
        position: 'fixed', pointerEvents: 'none', zIndex: '2147483646', boxSizing: 'border-box',
        left: (r.left - 3) + 'px', top: (r.top - 3) + 'px', width: (r.width + 6) + 'px', height: (r.height + 6) + 'px',
        border: '2px solid #0a84ff', borderRadius: '5px', background: 'rgba(10,132,255,0.10)'
      });
      document.documentElement.appendChild(d);
      const a = d.animate([
        { opacity: 0, transform: 'scale(0.97)' },
        { opacity: 1, transform: 'scale(1)', offset: 0.15 },
        { opacity: 1, offset: 0.7 },
        { opacity: 0 }
      ], { duration: 1400, easing: 'ease-out' });
      a.onfinish = () => d.remove();
    }
    return matches.length;
  }

  // Editing a picked element: its text, or hiding it. Each change
  // remembers the original so Restore can put it back. Applies to the clicked element and its
  // layered copies, not to "all like it".
  const pickEls = (id) => [...document.querySelectorAll(`[data-ts-pick="${id}"]`)];
  function saveHome(p) {
    if (p.home) return;
    p.home = pickEls(p.id).map(el => ({ el, html: el.innerHTML,
                                       display: el.style.getPropertyValue('display'),
                                       prio: el.style.getPropertyPriority('display') }));
  }
  function setPickText(id, text) {
    const p = picks[id];
    if (!p) return false;
    saveHome(p);
    for (const h of p.home) {
      h.el.innerHTML = h.html;
      if (text == null) continue;
      // One run of text: change just that, keeping its wrapping elements and styles.
      const w = document.createTreeWalker(h.el, NodeFilter.SHOW_TEXT,
        { acceptNode: n => n.nodeValue.trim() ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT });
      const nodes = [];
      while (w.nextNode() && nodes.length < 2) nodes.push(w.currentNode);
      if (nodes.length === 1) {
        const v = nodes[0].nodeValue;
        nodes[0].nodeValue = v.match(/^\s*/)[0] + text + v.match(/\s*$/)[0];
      } else {
        h.el.textContent = text;
      }
    }
    return true;
  }
  function setPickHidden(id, hidden) {
    const p = picks[id];
    if (!p) return false;
    saveHome(p);
    for (const h of p.home) {
      if (hidden) h.el.style.setProperty('display', 'none', 'important');
      else if (h.display) h.el.style.setProperty('display', h.display, h.prio);
      else h.el.style.removeProperty('display');
    }
    return true;
  }
  function restorePick(id) {
    const p = picks[id];
    if (!p || !p.home) return true;
    setPickHidden(id, false);
    setPickText(id, null);
    return true;
  }

  // Scroll the first thing a selection changes into view (if it isn't already), then outline it all.
  function revealPick(id) {
    const p = picks[id];
    if (!p) return false;
    let matches;
    try { matches = [...document.querySelectorAll(pickSelector(p))]; } catch (e) { matches = [p.el]; }
    const target = [p.el, ...matches].find(m => m && m.isConnected && m.getBoundingClientRect().height > 0);
    if (!target) return flashPick(id);
    const r = target.getBoundingClientRect();
    const inView = r.top >= 60 && r.bottom <= window.innerHeight - 40;
    if (inView) return flashPick(id);
    target.scrollIntoView({ behavior: 'smooth', block: 'center' });
    // Outline once the scroll settles.
    let last = -1, still = 0;
    const tick = () => {
      if (Math.abs(scrollY - last) < 1) still++; else still = 0;
      last = scrollY;
      if (still >= 3) flashPick(id); else requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    return true;
  }

  window.__ts = {
    rescan,
    revealPick,
    // What the select tool would pick at a point (for checking it).
    hitTest(x, y) { const t = textTargetAt(x, y); return t ? describe(t) + ' “' + normText(t).slice(0, 40) + '”' : null; },
    setPickText,
    pickLevel,
    setPickHidden,
    restorePick,
    setPicking,
    flashPick,
    setPickScope(id, all) {
      const p = picks[id];
      if (!p) return null;
      p.scope = all ? 'all' : 'one';
      const r = refreshPick(p);
      rebuild();
      return r;
    },
    removePick(id) {
      const p = picks[id];
      if (!p) return false;
      restorePick(id);
      for (const e of document.querySelectorAll(`[data-ts-pick="${id}"]`)) e.removeAttribute('data-ts-pick');
      delete picks[id];
      delete configs[id];
      rebuild();
      return true;
    },
    setCompare(on) { comparing = !!on; return true; },
    scrollToRatio(r) {
      applyingScroll = true;
      const max = document.documentElement.scrollHeight - window.innerHeight;
      window.scrollTo({ top: Math.max(0, r * max), behavior: 'instant' });
      setTimeout(() => { applyingScroll = false; }, 80);
      return true;
    },
    // cfg: { name, generic, scale, lineHeight, tracking } or null to restore the original.
    configure(role, cfg) {
      if (role !== 'site' && !ROLES.includes(role) && !picks[role]) return false;
      if (cfg) configs[role] = cfg; else delete configs[role];
      rebuild();
      return true;
    },
    clearAll() {
      for (const id of Object.keys(picks)) restorePick(id);
      for (const r of Object.keys(configs)) delete configs[r];
      rebuild();
      return true;
    },
    async addFaces(name, faces) {
      const loads = [];
      for (const f of faces) {
        const desc = { weight: String(f.weight), style: f.style };
        if (f.range) desc.unicodeRange = f.range;
        const face = new FontFace(name, toBytes(f.data), desc);
        document.fonts.add(face);
        loads.push(face.loaded.catch(() => null));
      }
      await Promise.all(loads);
      return true;
    }
  };

  measureBase();
  tagTree(document.body || document.documentElement);
  dirty = true;
  schedulePost();
  mo.observe(document.documentElement, { childList: true, subtree: true });
  // Late-loading stylesheets can change sizes and fonts: rescan once everything has loaded.
  if (document.readyState === 'complete') setTimeout(rescan, 300);
  else window.addEventListener('load', () => setTimeout(rescan, 300));
})();
