// Runs inside every article frame. Talks to the app with postMessage only.
(() => {
  const post = (m) => parent.postMessage(m, '*');
  const root = document.documentElement;
  /** Classes of characters came with WebView 64. */
  const known = (pattern, flags, instead) => { try { return new RegExp(pattern, flags); } catch (e) { return instead; } };

  // The app may have made this frame before it had an article, and sends the rest of the page then.
  // Only the start of it is there until that, so nothing could have changed these.
  const { write, close } = Document.prototype;
  const rest = (html) => { write.call(document, html); close.call(document); };

  // The policy of the page does not cover calls between browsers, which reach the network too.
  for (const name of ['RTCPeerConnection', 'webkitRTCPeerConnection']) if (name in window) {
    Object.defineProperty(window, name, { value: undefined, writable: false, configurable: false });
  }
  // A frame inside this one would have them anew, so there are none: each is taken away before
  // the browser gets to loading it. Scripts of dictionaries may have changed everything they can
  // reach by then, so nothing here is looked up later: only what was taken at the start is used.
  (() => {
    const apply = Reflect.apply;
    const Observer = window.MutationObserver;
    const observe = Observer.prototype.observe;
    const remove = Element.prototype.remove;
    const everything = Object.freeze(Object.assign(Object.create(null), { childList: true, subtree: true }));
    const guard = (root, search) => {
      const sweep = () => {
        for (let f; (f = apply(search, root, ['iframe,frame,object,embed,portal,fencedframe'])[0]);) apply(remove, f, []);
      };
      apply(observe, new Observer(sweep), [root, everything]);
    };
    guard(document, Document.prototype.querySelectorAll);

    // What is inside a shadow is not seen from outside.
    const fix = (where, name, value) => Object.defineProperty(where, name, { value, writable: false, configurable: false });
    const attach = Element.prototype.attachShadow;
    const inside = window.ShadowRoot && (ShadowRoot.prototype.querySelectorAll || DocumentFragment.prototype.querySelectorAll);
    if (attach) fix(Element.prototype, 'attachShadow', function (how) {
      const own = Object.create(null);
      own.mode = how.mode;
      own.delegatesFocus = !!how.delegatesFocus;
      if (how.slotAssignment) own.slotAssignment = how.slotAssignment;
      const root = apply(attach, this, [own]);
      guard(root, inside);
      return root;
    });
    // Other ways to make one: of old browsers, and from text in new ones.
    if (Element.prototype.createShadowRoot) fix(Element.prototype, 'createShadowRoot', undefined);
    for (const where of [Element.prototype, window.ShadowRoot && ShadowRoot.prototype, Document, Document.prototype]) {
      if (where) for (const name of Object.getOwnPropertyNames(where)) if (/html.*unsafe/i.test(name)) fix(where, name, undefined);
    }
    const lower = String.prototype.toLowerCase, find = String.prototype.indexOf, cut = String.prototype.slice;
    let end = '';
    for (const name of ['write', 'writeln']) {
      const write = Document.prototype[name];
      fix(Document.prototype, name, function () {
        let text = '';
        for (let i = 0; i < arguments.length; i++) text += `${arguments[i]}`;
        const all = apply(lower, end + text, []);
        if (apply(find, all, ['<template']) >= 0) return;
        // The word may come in pieces, the last one from the page itself.
        for (let n = 1; n < 9; n++) if (apply(cut, all, [-n]) === apply(cut, '<template', [0, n])) return;
        end = apply(cut, all, [-9]);
        apply(write, this, [text]);
      });
    }
  })();

  // An article has no origin of its own, so the browser refuses it `localStorage` and cookies with
  // an exception, and a script that remembers its settings there stops before it has set up its
  // buttons. It gets a store in memory, which lasts as long as the article is open.
  (() => {
    const store = () => {
      const kept = new Map();
      const own = Object.assign(Object.create(null), {
        getItem: (k) => (kept.has(`${k}`) ? kept.get(`${k}`) : null),
        setItem: (k, v) => { kept.set(`${k}`, `${v}`); },
        removeItem: (k) => { kept.delete(`${k}`); },
        clear: () => kept.clear(),
        key: (n) => { const k = [...kept.keys()][n]; return k === undefined ? null : k; },
      });
      // Scripts also write `localStorage.name = value`.
      return new Proxy({}, {
        get: (_, k) => (k === 'length' ? kept.size : k in own ? own[k] : typeof k === 'string' ? kept.get(k) : undefined),
        set: (_, k, v) => { own.setItem(String(k), v); return true; },
        has: (_, k) => k === 'length' || k in own || kept.has(k),
        deleteProperty: (_, k) => { kept.delete(k); return true; },
        ownKeys: () => [...kept.keys()],
        getOwnPropertyDescriptor: (_, k) => (kept.has(k) ? { value: kept.get(k), writable: true, enumerable: true, configurable: true } : undefined),
      });
    };
    for (const name of ['localStorage', 'sessionStorage']) {
      try { if (window[name]) continue; } catch (e) { /* refused */ }
      Object.defineProperty(window, name, { value: store(), configurable: true });
    }
    try { void document.cookie; } catch (e) {
      const jar = new Map();
      Object.defineProperty(document, 'cookie', {
        configurable: true,
        get: () => [...jar].map(([k, v]) => `${k}=${v}`).join('; '),
        set: (text) => {
          const [, k, v] = /^\s*([^=;]*?)\s*=\s*([^;]*)/.exec(`${text}`) || [];
          if (k) jar.set(k, v.trim());
        },
      });
    }
  })();

  // A phone has no console to look for mistakes in one's own script.
  addEventListener('error', (e) => {
    const own = /user-(\d+)\.js$/.exec(e.filename || '');
    if (!own) return;
    // Lines are counted from the start of the page before a script runs, and from its own start after that.
    const above = e.error instanceof SyntaxError && e.lineno > own[1] ? own[1] : 1;
    post({ type: 'mistake', text: `${e.message} (${e.lineno - above}:${e.colno})` });
  });

  // ---- Links
  const text = (s) => { try { return decodeURIComponent(s); } catch (e) { return s; } };
  /** The word and the place on its page that a link leads to; null for other links. */
  function target(href) {
    if (/^(?!entry:|bword:|d:)[a-z][a-z0-9+]*:/i.test(href)) return null;
    const m = /^(?:(?:entry|bword|d):(?:\/\/)?)?([^#]*)(?:#(.*))?$/i.exec(href);
    return { word: text(m[1]).replace(/\/$/, ''), place: text(m[2] || '') };
  }
  const named = (name) => document.getElementById(name) || document.getElementsByName(name)[0];
  /** The part of the article with this name, or with its end: links may add words in front. */
  function partOf(name) {
    if (!/-.*\d/.test(name)) return null;
    for (let rest = name; rest.includes('-'); rest = rest.slice(rest.indexOf('-') + 1)) {
      const el = named(rest);
      if (el && !(el.tagName === 'A' && el.getAttribute('href'))) return el;
    }
    return null;
  }
  function show(el) {
    for (let up = el; up; up = up.parentElement) if (up.tagName === 'DETAILS') up.open = true;
    // What is hidden has no place of its own.
    while (el && !el.getClientRects().length) el = el.parentElement;
    if (el) post({ type: 'scroll', y: el.getBoundingClientRect().top });
    return !!el;
  }
  /** Where the app asked to go. An article may be ready before it has a size. */
  let going = null;
  function arrive() {
    if (!going || !(last > 0)) return;
    const mark = document.querySelector('[data-notadict-place]');
    const place = going.place || (mark && mark.getAttribute('data-notadict-place'));
    show((place && named(place)) || partOf(going.word));
    going = null;
  }
  function follow(e) {
    // The place of a picture that was not loaded yet, often inside a link to its page.
    if (e.target.matches && e.target.matches('img[data-notadict-far]')) {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (e.type === 'click' && !held) post({ type: 'pictures' });
      return;
    }
    // A recording on a site.
    const far = e.target.closest && e.target.closest('[data-notadict-sound]');
    if (far) {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (e.type === 'click' && !held) post({ type: 'sound', url: far.getAttribute('data-notadict-sound') });
      return;
    }
    const a = e.target.closest && e.target.closest('a[href], area[href]');
    if (!a || (e.type === 'auxclick' && e.button !== 1)) return;
    const href = a.getAttribute('href').trim();
    if (/^javascript:/i.test(href)) return;
    e.preventDefault();
    go(href, e.ctrlKey || e.metaKey || e.button === 1);
  }
  let went = '', when = 0;
  function go(href, apart) {
    // A script of the dictionary may follow the same tap once more.
    if (held || (href === went && Date.now() - when < 700)) return;
    [went, when] = [href, Date.now()];
    const to = target(href);
    if (to && to.word) post({ type: 'lookup', word: to.word, place: to.place, apart });
    else if (to) show(to.place && named(to.place));
    else if (/^sound:/i.test(href)) post({ type: 'sound', name: href });
    else if (/^(https?|mailto):/i.test(href)) post({ type: 'open', url: href });
  }
  // Capture phase, so that dictionary scripts cannot swallow them.
  addEventListener('click', follow, true);
  addEventListener('auxclick', follow, true);

  // Scripts follow links too: `location.href = 'entry://word'`. The browser knows no such
  // addresses and would put an error in place of the article. `location` cannot be replaced,
  // so the core writes this name into scripts instead of it, see script.rs.
  const ours = (url) => /^(entry|bword|d|sound|https?|mailto):/i.test(url);
  const leave = (how) => (to) => {
    const url = String(to).trim();
    if (ours(url)) go(url); else location[how](to);
  };
  window.notadictPlace = {
    get href() { return location.href; },
    set href(to) { leave('assign')(to); },
    assign: leave('assign'),
    replace: leave('replace'),
  };
  const open = window.open;
  window.open = function (to) {
    const url = String(to === undefined ? '' : to).trim();
    if (!ours(url)) return open.apply(window, arguments);
    go(url);
    return null;
  };
  // A link that is not on the page: its clicks are not seen above.
  const click = HTMLElement.prototype.click;
  HTMLElement.prototype.click = function () {
    const url = !document.contains(this) && this.tagName === 'A' && (this.getAttribute('href') || '').trim();
    if (url && ours(url)) go(url); else click.call(this);
  };

  document.addEventListener('selectionchange', () => {
    if (!(brief && brief.still())) post({ type: 'select', text: String(getSelection()).trim().slice(0, 200) });
  });

  // ---- Text as the reader sees it: text nodes with null wherever a line ends.
  const inline = (el) => getComputedStyle(el).display.startsWith('inline');
  function texts(top) {
    const out = [];
    const walk = (el) => {
      for (const n of el.childNodes) {
        if (n.nodeType === 3) out.push(n);
        else if (n.nodeType !== 1 || /^(SCRIPT|STYLE|SVG)$/i.test(n.tagName)) continue;
        else if (n.tagName === 'BR') out.push(null);
        else if (getComputedStyle(n).display !== 'none') {
          const line = !inline(n);
          if (line) out.push(null);
          walk(n);
          if (line) out.push(null);
        }
      }
    };
    walk(top);
    return out;
  }

  // ---- A tap on a word looks it up.
  const letter = known("[\\p{L}\\p{M}\\p{N}'’-]", 'u', /[^\s\u0000-\u0026\u0028-\u002c\u002e\u002f\u003a-\u0040\u005b-\u0060\u007b-\u00bf\u2000-\u2018\u201a-\u206f\u3000-\u3003]/);
  /** `found` gets the range where the word is. */
  function wordAt(x, y, found) {
    const r = document.caretRangeFromPoint && document.caretRangeFromPoint(x, y);
    const p = !r && document.caretPositionFromPoint && document.caretPositionFromPoint(x, y);
    const node = r ? r.startContainer : p && p.offsetNode;
    const at = r ? r.startOffset : p && p.offset;
    if (!node || node.nodeType !== 3) return '';
    let block = node.parentElement;
    while (inline(block) && block.parentElement) block = block.parentElement;
    // The word may be split between elements: a stressed vowel has its own.
    const list = texts(block);
    const me = list.indexOf(node);
    if (me < 0) return '';
    const range = document.createRange();
    const edge = (step) => {
      let i = me, o = at;
      for (;;) {
        const s = list[i].data;
        const next = step < 0 ? o - 1 : o;
        if (next >= 0 && next < s.length) {
          // Halves of a surrogate pair count as letters.
          if (!letter.test(s[next]) && !/[\ud800-\udfff]/.test(s[next])) return [list[i], o];
          o += step;
        } else if (list[i + step]) {
          i += step;
          o = step < 0 ? list[i].length : 0;
        } else return [list[i], o];
      }
    };
    range.setStart(...edge(-1));
    range.setEnd(...edge(1));
    // With another text size older browsers tell where the word is in other units than the finger.
    const k = unit();
    if (![].some.call(range.getClientRects(), (b) => x >= b.left * k - 3 && x <= b.right * k + 3 && y >= b.top * k - 3 && y <= b.bottom * k + 3)) return '';
    let word = String(range);
    // Languages without spaces need a dictionary of the browser to find words.
    if (window.Intl && Intl.Segmenter && /[\u0e00-\u0eff\u3040-\u30ff\u3400-\u9fff]/.test(word)) {
      const before = document.createRange();
      before.setStart(range.startContainer, range.startOffset);
      before.setEnd(node, at);
      const n = Math.min(String(before).length, word.length - 1);
      const part = new Intl.Segmenter(undefined, { granularity: 'word' }).segment(word).containing(n);
      if (part) {
        word = part.segment;
        if (range.startContainer === range.endContainer) {
          const from = range.startOffset + part.index;
          range.setStart(range.startContainer, from);
          range.setEnd(range.startContainer, from + word.length);
        }
      }
    }
    if (found) found.range = range;
    return word.replace(/\u0301/g, '').replace(/^[-'’]+|[-'’]+$/g, '');
  }
  /** Positions inside a zoomed body are in its own units: what those on the screen are divided by, and where the body is. */
  function inBody() {
    const k = (parseFloat(document.body.style.zoom) || 100) / 100;
    const page = document.body.getBoundingClientRect();
    const real = page.width / (document.body.offsetWidth || 1);
    return { k, page, scale: Math.abs(real - k) < 0.02 ? k : 1 };
  }
  /** Lays a mark over each of these places. */
  function mark(rects) {
    const { page, scale } = inBody();
    return rects.map((r) => {
      const b = document.createElement('div');
      b.className = 'notadict-word';
      b.style.left = `${(r.left - page.left) / scale - 3}px`;
      b.style.top = `${(r.top - page.top) / scale - 1}px`;
      b.style.width = `${r.width / scale + 6}px`;
      b.style.height = `${r.height / scale + 2}px`;
      return document.body.appendChild(b);
    });
  }
  // What an abbreviation means. There is no mouse to hover with on a phone.
  function tip(el) {
    const b = document.createElement('div');
    b.className = 'notadict-tip';
    b.textContent = el.title;
    document.body.appendChild(b);
    const { k, page, scale } = inBody();
    const r = el.getBoundingClientRect();
    const left = Math.max(8, Math.min(r.left / scale, root.clientWidth / k - b.offsetWidth - 8));
    b.style.left = `${left - page.left / scale}px`;
    const below = r.bottom / scale + 6;
    const fits = below + b.offsetHeight < root.getBoundingClientRect().height / scale;
    b.style.top = `${(fits ? below : r.top / scale - b.offsetHeight - 6) - page.top / scale}px`;
  }
  let selecting = false;
  /** The finger has opened a tab already; lifting it means nothing more. */
  let held = false;
  /** Two taps on an empty place mean something to the app. */
  let twice = false;
  /** The last tap on an empty place. */
  let tapped = null;
  /** The word whose short translation the app shows, see below. */
  let brief = null;
  // The tap that puts the translation away means nothing else.
  addEventListener('pointerdown', () => (selecting = !!brief || !getSelection().isCollapsed), true);
  addEventListener('click', (e) => {
    const before = tapped;
    tapped = null;
    if (held) return;
    const el = e.target;
    if (el.tagName === 'IMG' && !el.closest('a')) return el.classList.toggle('full-size');
    const old = document.querySelector('.notadict-tip');
    if (old) old.remove();
    const second = before && e.timeStamp - before.at < 400 && Math.hypot(e.screenX - before.x, e.screenY - before.y) < 40;
    // A mouse selects the nearest word with its second click, even far from it.
    if (e.defaultPrevented || selecting || !(second || getSelection().isCollapsed)) return;
    // Buttons and folding sections of the dictionary keep their own meaning.
    if (el.closest('a,button,input,select,textarea,label,summary,svg,audio,video,[onclick]') || getComputedStyle(el).cursor === 'pointer') return;
    const hint = el.closest('.p[title],abbr[title],span[title],i[title]');
    if (hint && hint.title) return tip(hint);
    const tap = 'tap' in root.dataset;
    const word = (tap || twice) && wordAt(e.clientX, e.clientY);
    if (word) {
      if (tap && getSelection().isCollapsed) post({ type: 'lookup', word, apart: e.ctrlKey || e.metaKey });
    } else if (twice && !second) tapped = { at: e.timeStamp, x: e.screenX, y: e.screenY };
    else if (twice) {
      getSelection().removeAllRanges();
      post({ type: 'twice' });
    }
  });

  /** The word under a finger, or the one that a link there leads to, as the app is told about it. */
  function apart(el, x, y, found) {
    const a = el.closest && el.closest('a[href]');
    const to = a && target(a.getAttribute('href').trim());
    const word = a ? to && to.word : wordAt(x, y, found);
    if (a && found) found.range = a;
    return word ? { type: 'lookup', word, place: a ? to.place : undefined, apart: true } : null;
  }

  // ---- Holding a word opens it in a new tab, a moment before the system would select it.
  {
    let wait, from, act, since;
    // The article may come later than this script, and only then it is known.
    const holds = () => 'hold' in root.dataset;
    const cancel = () => { clearTimeout(wait); act = null; };
    const select = (how) => (root.style.webkitUserSelect = root.style.userSelect = how);
    addEventListener('touchstart', (e) => {
      cancel();
      if (e.touches.length > 1 || !holds()) return;
      from = e.touches[0];
      since = e.timeStamp;
      const el = e.target;
      act = () => {
        cancel();
        const found = apart(el, from.clientX, from.clientY);
        if (!found) return;
        select('none');
        held = true;
        post(found);
      };
      wait = setTimeout(act, 400);
    }, { passive: true });
    // On a busy phone the system is first, with the word selected already.
    addEventListener('contextmenu', (e) => {
      act && act();
      if (!held) return;
      e.preventDefault();
      getSelection().removeAllRanges();
    });
    addEventListener('touchmove', (e) => {
      const t = e.touches[0];
      if (from && Math.hypot(t.clientX - from.clientX, t.clientY - from.clientY) > 10) cancel();
    }, { passive: true });
    for (const end of ['touchend', 'touchcancel']) {
      addEventListener(end, (e) => {
        if (!holds()) return;
        // The finger was there long enough, but the page had no time to notice.
        if (end === 'touchend' && e.timeStamp - since > 450) act && act();
        cancel();
        setTimeout(() => { select(''); held = false; }, 300);
      });
    }
  }

  // ---- Holding a word shows what it means in short. The system selects the word under the finger as always, so
  // that a finger that goes on from there selects text with its handles and its menu. One that is lifted in
  // place leaves the translation and nothing selected.
  {
    let on = false, from = null, turn = 0;
    const shut = () => {
      if (brief) for (const b of brief.shown) b.remove();
      brief = null;
    };
    addEventListener('message', (e) => {
      if (e.source !== parent) return;
      if (e.data.type === 'brief') on = e.data.on;
      else if (!brief || brief.turn !== e.data.turn) return;
      else if (e.data.type === 'briefly') {
        // The page scrolls under the finger: nothing stays selected without a menu.
        if (from) getSelection().removeAllRanges();
        shut();
      }
      else if (e.data.type === 'lifted') lift(e.data.far);
    });
    addEventListener('touchstart', (e) => {
      // The app puts its part away by itself, see 'touch'.
      shut();
      const t = e.touches[0];
      from = on && e.touches.length === 1 && getSelection().isCollapsed ? { since: Date.now(), x: t.screenX, y: t.screenY, at: [e.target, t.clientX, t.clientY] } : null;
    }, { passive: true });
    addEventListener('contextmenu', (e) => {
      const el = e.target;
      // A second one comes when the finger has gone on and is lifted: that is the menu of the selected text.
      if (brief) brief.menu = true;
      if (!from || held || brief || (el.closest && el.closest('input,select,textarea,audio,video'))) return;
      const found = {}, say = apart(...from.at, found);
      if (!say) return;
      // The menu comes later, when text is selected indeed.
      e.preventDefault();
      const rects = [...found.range.getClientRects()].filter((r) => r.width > 0);
      if (!rects.length) return;
      const k = unit(), y = from.at[2];
      // A word in two lines: the piece under the finger.
      const r = rects.find((b) => y >= b.top * k - 3 && y <= b.bottom * k + 3) || rects[0];
      // Filled in late on a busy phone.
      let word = String(getSelection());
      brief = {
        rects, shown: [], turn: ++turn,
        still() {
          const now = String(getSelection());
          word = word || now;
          return now === word || !now;
        },
      };
      post({ type: 'brief', turn, since: from.since, word: say.word, place: say.place, left: r.left * k, right: r.right * k, top: r.top * k, bottom: r.bottom * k });
    });
    /** The finger went on: it selects. */
    const select = () => {
      shut();
      from = null;
      post({ type: 'brief' });
      post({ type: 'select', text: String(getSelection()).trim().slice(0, 200) });
    };
    /** `far`: it has gone so far from where it came down. */
    const lift = (far, waited) => {
      if (from && brief) {
        const { menu, turn } = brief, text = String(getSelection());
        // The menu may come a little after the finger is gone.
        if (far > 12 && text && !menu && !waited) return void setTimeout(() => brief && brief.turn === turn && lift(far, true), 150);
        // A finger that moves just when the long press comes drags no selection, and no menu follows: then the
        // translation stays, not a selected word that cannot be copied.
        if (far > 12 && (menu || !text)) return select();
        getSelection().removeAllRanges();
        brief.shown = mark(brief.rects);
      }
      from = null;
    };
    // While the system selects, it keeps the finger to itself: a touchcancel comes at once, though the finger is
    // still there, and nothing after it. That it is lifted the app is told by Android then, see `lifted`.
    document.addEventListener('selectionchange', () => { if (from && brief && !brief.still()) select(); });
    addEventListener('touchend', (e) => {
      const t = e.changedTouches[0];
      if (from) lift(Math.hypot(t.screenX - from.x, t.screenY - from.y));
    });
    addEventListener('touchcancel', () => { if (!brief) from = null; });
  }

  // ---- Find on page. The app drives it, since a page is made of many frames.
  let marks = [];
  const signs = known('\\p{M}', 'gu', /[\u0300-\u036f\u0483-\u0489\u0591-\u05c7\u064b-\u065f]/g);
  // Soft hyphens, joiners, and the dots between syllables: "be·fin·den".
  const unseen = /[\u00ad\u00b7\u200b-\u200d\u2027\u2060]/;
  // Signs that make another letter: "schön" is not "schon", but "за́мок" is "замок" and "ёж" is "еж".
  // From \u0900 on they are the vowels of Indian and other scripts.
  const another = (sign, base) => (sign === '\u0306' ? /и/i.test(base) : /[\u0303\u0308\u030a\u030c\u0327\u0328]/.test(sign) ? !/е/i.test(base) : /[\u0900-\u1aaf\u3099\u309a]/.test(sign));
  /** What a character is compared by. `before` ends with the letter that a sign belongs to. */
  function plain(c, before, exact, cased) {
    if (c < '\u0080') return cased ? c : c.toLowerCase();
    if (unseen.test(c)) return '';
    let out = '';
    for (const x of c.normalize('NFD')) {
      if (!x.replace(signs, '') && !(exact && another(x, (before + out).slice(-1)))) continue;
      out += cased ? x : x.toLowerCase();
    }
    return out;
  }
  const inWord = known('[\\p{L}\\p{M}]', 'u', /[^\u0000-\u0040\u005b-\u0060\u007b-\u00a9\u00ab-\u00b4\u00b6-\u00b9\u00bb-\u00bf\u2000-\u2bff\u3000-\u3003]/);
  // Thai, Lao, Burmese, Khmer, Japanese and Chinese have no spaces that would tell where a word ends.
  const unspaced = /[\u0e00-\u0eff\u1000-\u109f\u1780-\u17ff\u3040-\u30ff\u3400-\u9fff\uf900-\ufaff]/;
  const kind = (c) => (!c || unspaced.test(c) ? 0 : /\d/.test(c) ? 2 : inWord.test(c) ? 1 : 0);
  /** One word goes on from `a` to `b`. The number of a homonym, "Bank1", is not a part of it. */
  const joined = (a, b) => kind(a) > 0 && kind(a) === kind(b);
  /** As in the other searches, quotes stand for the exact words, and a star for any beginning or end of a word. */
  function find(query, exact, cased) {
    for (const m of [].concat(...marks)) {
      const parent = m.parentNode;
      while (m.firstChild) m.parentNode.insertBefore(m.firstChild, m);
      m.remove();
      parent.normalize();
    }
    marks = [];
    const quoted = /^["“”„«](.+)["“”»]$/.exec(query);
    if (quoted) [exact, query] = [true, quoted[1].trim()];
    let [starts, ends] = [exact, exact];
    const starred = /^(\*?)([^*]+)(\*?)$/.exec(query);
    if (starred && (starred[1] || starred[3])) [starts, query, ends] = [!starred[1], starred[2], !starred[3]];
    let want = '';
    for (const c of query) want += /\s/.test(c) ? ' ' : plain(c, want, exact, cased);
    if (!want) return;
    let hay = '';
    const from = []; // where each character of `hay` came from
    for (const node of texts(document.body)) {
      if (!node) { hay += '\n'; from.push(null); continue; }
      for (let i = 0; i < node.length; i++) {
        for (const c of /\s/.test(node.data[i]) ? ' ' : plain(node.data[i], hay.slice(-1), exact, cased)) { hay += c; from.push([node, i]); }
      }
    }
    const hits = [];
    for (let at = hay.indexOf(want), next; at >= 0 && hits.length < 2000; at = hay.indexOf(want, next)) {
      const end = at + want.length;
      const whole = !(starts && joined(hay[at - 1], want[0])) && !(ends && joined(want[want.length - 1], hay[end]));
      if (whole) hits.push(at);
      next = whole ? end : at + 1;
    }
    // From the end, so that splitting a node does not move what is before.
    for (const at of hits.reverse()) {
      const parts = new Map();
      for (const [node, i] of from.slice(at, at + want.length)) {
        const p = parts.get(node);
        if (p) p[1] = i + 1; else parts.set(node, [i, i + 1]);
      }
      marks.unshift([...parts].map(([node, [a, b]]) => {
        const piece = node.splitText(a);
        piece.splitText(b - a);
        const m = document.createElement('mark');
        piece.replaceWith(m);
        m.appendChild(piece);
        return m;
      }));
    }
  }

  addEventListener('message', (e) => {
    if (e.source !== parent) return;
    const m = e.data;
    if (m.type === 'place') {
      going = m;
      arrive();
    } else if (m.type === 'there') post({ type: 'here' });
    else if (m.type === 'rest' && document.readyState === 'loading') rest(m.html);
    else if (m.type === 'swipes') rules = m.rules;
    else if (m.type === 'hold') {
      line = lineAt(m.y);
      tell(m.turn);
    } else if (m.type === 'measure') tell(m.turn);
    else if (m.type === 'unselect') getSelection().removeAllRanges();
    else if (m.type === 'picture') {
      // On its way, not loaded, or here at last: then it has an address.
      for (const img of document.querySelectorAll('img[data-notadict-far]')) if (img.getAttribute('data-notadict-far') === m.url) {
        if (m.still) root.setAttribute('data-notadict-still', '');
        if (m.address) {
          img.removeAttribute('data-notadict-far');
          img.removeAttribute('data-notadict-state');
          img.src = m.address;
        } else if (m.state) img.setAttribute('data-notadict-state', m.state);
        else img.removeAttribute('data-notadict-state');
      }
    } else if (m.type === 'sound') {
      if (m.still) root.setAttribute('data-notadict-still', '');
      for (const el of document.querySelectorAll('[data-notadict-sound]')) if (el.getAttribute('data-notadict-sound') === m.url) {
        if (m.state) el.setAttribute('data-notadict-state', m.state); else el.removeAttribute('data-notadict-state');
      }
    } else if (m.type === 'twice') {
      twice = !!m.on;
    } else if (m.type === 'scale') {
      document.body.style.zoom = `${m.value}%`;
      pinching = m.pinch !== false;
    } else if (m.type === 'find') {
      find(m.text, m.exact, m.cased);
      post({ type: 'found', text: m.text, count: marks.length });
    } else if (m.type === 'mark') {
      document.querySelectorAll('mark.on').forEach((x) => x.classList.remove('on'));
      const hit = marks[m.index];
      if (!hit) return;
      hit.forEach((x) => x.classList.add('on'));
      post({ type: 'scroll', y: hit[0].getBoundingClientRect().top, center: true });
    }
  });

  // The app stops scrolling to where it was going.
  for (const e of ['pointerdown', 'wheel']) addEventListener(e, () => post({ type: 'touch' }), { capture: true, passive: true });

  // ---- Two fingers change the font size.
  let pinch = null, pinching = true;
  const gap = (e) => Math.hypot(e.touches[0].clientX - e.touches[1].clientX, e.touches[0].clientY - e.touches[1].clientY);
  addEventListener('touchmove', (e) => {
    if (e.touches.length !== 2 || !pinching) return;
    e.preventDefault();
    const now = gap(e);
    pinch = pinch || { gap: now, from: parseFloat(document.body.style.zoom) || 100 };
    pinch.to = Math.round(Math.min(300, Math.max(50, pinch.from * now / pinch.gap)) / 5) * 5;
    document.body.style.zoom = `${pinch.to}%`;
  }, { passive: false });
  addEventListener('touchend', () => {
    if (pinch) post({ type: 'scale', value: pinch.to });
    pinch = null;
  });

  // ---- A finger that goes sideways opens and closes the list of words. See swipe.ts, which does
  // the same for the app around the articles and explains the rules.
  let rules = null;
  let sideAt = 0;
  // Capture phase, for scrolling does not bubble.
  addEventListener('scroll', (e) => { if (e.target !== document) sideAt = Date.now(); }, true);
  /** Whether a wide table takes the finger: it can scroll that way, or has just come to its end. */
  const scrolls = (el, by) => {
    let wide = false;
    for (; el && el.nodeType === 1 && el !== document.body; el = el.parentNode) {
      const more = el.scrollWidth - el.clientWidth;
      // The whole article scrolls with its table, but text beside the table that fits has nothing to show.
      if (el.localName === 'article' && !wide) return false;
      const box = el.getBoundingClientRect(), left = box.left * unit(), right = box.right * unit();
      wide = wide || (by > 0 ? left < -1 : right > innerWidth + 1) || (el.clientWidth > 0 && more > 1);
      if (more < 2 || !/auto|scroll/.test(getComputedStyle(el).overflowX)) continue;
      const at = getComputedStyle(el).direction === 'rtl' ? el.scrollLeft + more : el.scrollLeft;
      if ((by > 0 ? at > 1 : at < more - 1) || Date.now() - sideAt < 1500) return true;
    }
    return false;
  };
  let side = null;
  const back = () => {
    if (side && side.told) post({ type: 'swipe', x: 0, speed: 0, end: true });
    side = null;
  };
  addEventListener('touchstart', (e) => {
    // A second finger means something else: the list goes back to where it was.
    back();
    const t = e.touches[0];
    const own = e.target.closest && e.target.closest('input,select,textarea,audio,video');
    if (!rules || e.touches.length > 1 || own || !getSelection().isCollapsed) return;
    if (rules.zone && (rules.dir > 0 ? t.clientX : innerWidth - t.clientX) > rules.zone) return;
    side = { x: t.screenX, y: t.screenY, from: t.clientX, held: false, told: false, on: false, trail: [] };
  }, { passive: true });
  addEventListener('touchmove', (e) => {
    if (!side) return;
    if (!rules || e.touches.length > 1) return back();
    const t = e.touches[0];
    const x = (t.screenX - side.x) * rules.dir, y = Math.abs(t.screenY - side.y);
    if (!side.held) {
      if (Math.abs(x) < 6 && y < 6) return;
      if (e.defaultPrevented || held || !getSelection().isCollapsed || x < y * 1.2 || scrolls(e.target, rules.dir)) return void (side = null);
      side.held = true;
    }
    // It turns up or down after all: from here on the page scrolls.
    if (side.on ? x < 90 && y > x : y > 8 && y * rules.lean > x) return back();
    if (e.cancelable) e.preventDefault();
    side.trail.push([e.timeStamp, x]);
    while (side.trail.length > 2 && e.timeStamp - side.trail[0][0] > 100) side.trail.shift();
    side.on = side.on || x >= rules.start;
    // Half-way there the app gets the list ready.
    if (side.on || (!side.told && x >= rules.start / 2)) post({ type: 'swipe', from: side.from, x: side.on ? (x - rules.start) * rules.dir : 0, speed: 0 });
    side.told = side.told || x >= rules.start / 2;
  }, { passive: false });
  addEventListener('touchcancel', back);
  addEventListener('touchend', (e) => {
    if (!side || !side.on) return back();
    const [from, to] = [side.trail[0], side.trail[side.trail.length - 1]];
    const speed = (to[1] - from[1]) / Math.max(1, e.timeStamp - from[0]);
    post({ type: 'swipe', x: (to[1] - rules.start) * rules.dir, speed: speed * rules.dir, end: true });
    side = null;
  });

  // ---- A finger that goes sideways from a word opens it in a new tab, and holding is free to select it.
  {
    /** Where the finger must go: 1 to the right, -1 to the left, 0 for nowhere. */
    let way = 0;
    /** Selected text goes the same way, whole. */
    let phrases = false;
    const FAR = 48;
    let off = null;
    /** Shows which word it is, darker once lifting the finger opens it. */
    let shown = [];
    /** Where the selected text is, line by line. A range would add the boxes of whole elements. */
    const chosen = () => {
      const all = getSelection().getRangeAt(0), out = [];
      const walk = document.createTreeWalker(all.commonAncestorContainer, NodeFilter.SHOW_TEXT);
      for (let n = walk.currentNode; n; n = walk.nextNode()) {
        if (n.nodeType !== 3 || !all.intersectsNode(n)) continue;
        const part = document.createRange();
        part.selectNodeContents(n);
        if (n === all.startContainer) part.setStart(n, all.startOffset);
        if (n === all.endContainer) part.setEnd(n, all.endOffset);
        for (const { left, right, top, bottom, width, height } of part.getClientRects()) {
          const last = out[out.length - 1];
          // Pieces of one line are one mark, or it would be darker where they meet.
          if (last && Math.abs(last.top - top) < 2 && Math.abs(last.bottom - bottom) < 2 && left < last.right + 2 && right > last.left - 2) {
            last.left = Math.min(last.left, left);
            last.right = Math.max(last.right, right);
            last.width = last.right - last.left;
          } else if (width > 1) out.push({ left, right, top, bottom, width, height });
        }
      }
      return out;
    };
    /** The selected text if it is under the finger. */
    const phraseAt = (x, y) => {
      const k = unit(), rects = chosen();
      if (!rects.some((r) => x >= r.left * k - 3 && x <= r.right * k + 3 && y >= r.top * k - 3 && y <= r.bottom * k + 3)) return null;
      const word = String(getSelection()).replace(/\u0301/g, '').replace(/\s+/g, ' ').trim().slice(0, 200);
      return word ? { rects, say: { type: 'lookup', word, apart: true } } : null;
    };
    addEventListener('message', (e) => { if (e.source === parent && e.data.type === 'wordSwipe') ({ way, phrases } = e.data); });
    const drop = () => {
      off = null;
      for (const b of shown) b.remove();
      shown = [];
    };
    addEventListener('touchstart', (e) => {
      drop();
      const t = e.touches[0];
      const own = e.target.closest && e.target.closest('input,select,textarea,audio,video');
      if (!way || e.touches.length > 1 || own) return;
      const phrase = getSelection().isCollapsed ? null : phrases && phraseAt(t.clientX, t.clientY);
      if (!phrase && !getSelection().isCollapsed) return;
      off = { x: t.screenX, y: t.screenY, at: [e.target, t.clientX, t.clientY], far: 0, word: null, phrase };
    }, { passive: true });
    addEventListener('touchmove', (e) => {
      if (!off) return;
      if (!way || e.touches.length > 1) return drop();
      const t = e.touches[0];
      const x = (t.screenX - off.x) * way, y = Math.abs(t.screenY - off.y);
      if (!off.word) {
        if (Math.abs(x) < 6 && y < 6) return;
        if (e.defaultPrevented || held || getSelection().isCollapsed === !!off.phrase || x < y * 1.2 || scrolls(e.target, way)) return drop();
        const found = {};
        off.word = off.phrase ? off.phrase.say : apart(...off.at, found);
        if (!off.word) return drop();
        shown = mark(off.phrase ? off.phrase.rects : [...found.range.getClientRects()]);
      }
      // It turns up or down after all: from here on the page scrolls.
      if (y > 8 && y * 2 > x) return drop();
      if (e.cancelable) e.preventDefault();
      off.far = x;
      for (const b of shown) b.classList.toggle('ready', x >= FAR);
    }, { passive: false });
    addEventListener('touchcancel', drop);
    // Not before the finger is lifted: one that has gone back by then has thought better of it.
    addEventListener('touchend', () => {
      if (off && off.word && off.far >= FAR) {
        post(off.word);
        if (off.phrase) getSelection().removeAllRanges();
      }
      drop();
    });
  }

  // ---- The line being read stays in its place while the article gets another width.
  /** Inside a zoomed body older browsers count in units of its own. */
  const unit = () => {
    const k = (parseFloat(document.body.style.zoom) || 100) / 100;
    const seen = document.body.getBoundingClientRect().width / (document.body.offsetWidth || 1);
    return Math.abs(seen - k) < 0.02 ? 1 : k;
  };
  let line = null;
  /** What is at this height; tells where it is later. */
  function lineAt(y) {
    const x = getComputedStyle(document.body).direction === 'rtl' ? innerWidth - 40 : 40;
    const r = document.caretRangeFromPoint && document.caretRangeFromPoint(x, y);
    const p = !r && document.caretPositionFromPoint && document.caretPositionFromPoint(x, y);
    const node = r ? r.startContainer : p && p.offsetNode;
    if (node && node.nodeType === 3 && node.length) {
      const range = document.createRange();
      const i = Math.min(r ? r.startOffset : p.offset, node.length - 1);
      range.setStart(node, i);
      range.setEnd(node, i + 1);
      const top = () => (range.getClientRects()[0] || range.getBoundingClientRect()).top * unit();
      // Beside a picture the nearest text may be far away.
      if (Math.abs(top() - y) < 60) return top;
    }
    const el = document.elementFromPoint(x, y);
    if (!el || el === root || el === document.body) return null;
    const box = () => { const { top, height } = el.getBoundingClientRect(); return { top: top * unit(), height: height * unit() }; };
    const { top, height } = box();
    const part = height ? (y - top) / height : 0;
    return () => box().top + part * box().height;
  }

  let last = -1;
  /** `turn` is the number of a question, which is answered in any case. */
  const tell = (turn) => {
    const h = Math.ceil(root.getBoundingClientRect().height);
    if (h !== last || turn) post({ type: 'size', height: (last = h), line: line ? line() : undefined, turn });
    arrive();
  };
  const size = () => tell();

  addEventListener('DOMContentLoaded', () => {
    for (const img of document.images) {
      const hide = () => { img.style.display = 'none'; };
      if (img.complete && !img.naturalWidth) hide(); else img.addEventListener('error', hide);
    }
    // A link to a recording has a sign of its own now, so the one the wiki puts before it goes.
    for (const link of document.querySelectorAll('a[data-notadict-sound]')) {
      for (let n = link.previousSibling; n && !n.textContent.trim(); n = n.previousSibling) {
        const img = n.nodeType === 1 && (n.tagName === 'IMG' ? n : n.querySelector('img'));
        if (!img) continue;
        if (/lautsprecher|loudspeaker/i.test(img.alt + img.src + img.getAttribute('data-notadict-far'))) img.style.display = 'none';
        break;
      }
    }
    // Classes of a dictionary with pages of its own mean something else.
    const ours = 'markup' in root.dataset;
    if (ours && 'stress' in root.dataset) for (const el of document.querySelectorAll('.acc')) {
      const last = el.lastChild;
      if (last && last.nodeType === 3) last.data = last.data.replace(/\u0301$/, '');
    }
    // Optional parts hide behind a button of their article.
    if (ours && !('extra' in root.dataset)) for (const a of document.querySelectorAll('article')) {
      if (!a.querySelector('.opt')) continue;
      const b = document.createElement('button');
      b.className = 'more';
      b.setAttribute('aria-label', '+');
      b.onclick = () => a.classList.toggle('all');
      (a.querySelector('.heads h3:last-child') || a).appendChild(b);
    }
    if (window.ResizeObserver) new ResizeObserver(size).observe(root);
    else setInterval(size, 400);
    size();
    // The first recording, so that the app can play it without a tap in here.
    const sound = document.querySelector('a[href^="sound:"]:not(.film)');
    post({ type: 'ready', sound: sound && sound.getAttribute('href') });
  });
})();
