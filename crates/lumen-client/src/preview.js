// The Preview pane's script (docs/PREVIEW.md, "The page's script"), added by the forwarder to each HTML page it serves.
// It runs only inside the pane's frame and takes orders only from the pane's own window (the frame's parent):
// - tells the pane where the page is (its path and title) as it moves, and does back, forward and reload;
// - tells it what the page logs (console, errors, failed loads), at most 200 lines a batch, each line at most 2,000;
// - tells it whether the page has a WebSocket of its own open (a dev server's live reload);
// - the element picker: a highlight follows the pointer, a click or a tap picks, Esc stops;
// - a picture of the page, or of a part, drawn from the page itself: this page's own origin's files only.
// Nothing runs while nothing happens: no timer but one that sends a batch of logs once, 100 ms after the first.
(function () {
  if (window.parent === window || window.__lumenPreview) return;
  window.__lumenPreview = 1;
  var P = window.parent;
  var O = '*';
  var heard = false;
  function post(m) {
    try {
      P.postMessage({ lumenPreview: m }, O);
    } catch (e) {
      try {
        P.postMessage({ lumenPreview: m }, '*');
      } catch (_) {}
    }
  }

  // ---------- where the page is ----------
  function say() {
    post({ href: location.pathname + location.search + location.hash, title: document.title });
  }
  ['pushState', 'replaceState'].forEach(function (k) {
    var o = history[k];
    history[k] = function () {
      var r = o.apply(this, arguments);
      say();
      return r;
    };
  });
  addEventListener('popstate', say);
  addEventListener('hashchange', say);
  addEventListener('load', say);
  say();

  // ---------- the console ----------
  var lines = [];
  var timer = 0;
  function text(a) {
    try {
      if (a instanceof Error) return a.stack || String(a);
      if (a !== null && typeof a === 'object') return JSON.stringify(a);
      return String(a);
    } catch (e) {
      return String(a);
    }
  }
  function flush() {
    timer = 0;
    if (!lines.length || !heard) return;
    post({ console: lines });
    lines = [];
  }
  function log(level, t) {
    if (lines.length >= 200) lines.shift();
    lines.push({ level: level, text: String(t).slice(0, 2000) });
    if (heard && !timer) timer = setTimeout(flush, 100);
  }
  ['log', 'info', 'debug', 'warn', 'error'].forEach(function (k) {
    var o = console[k];
    if (typeof o !== 'function') return;
    console[k] = function () {
      try {
        log(k === 'warn' || k === 'error' ? k : 'log', Array.prototype.map.call(arguments, text).join(' '));
      } catch (e) {}
      return o.apply(this, arguments);
    };
  });
  addEventListener(
    'error',
    function (e) {
      var t = e.target;
      if (t && t !== window && t.tagName) {
        log('error', 'Could not load ' + String(t.currentSrc || t.src || t.href || t.tagName.toLowerCase()).replace(location.origin, ''));
        return;
      }
      log('error', (e.message || 'Error') + (e.filename ? ' at ' + e.filename.replace(location.origin, '') + ':' + e.lineno : ''));
    },
    true,
  );
  addEventListener('unhandledrejection', function (e) {
    log('error', 'Unhandled rejection: ' + text(e.reason));
  });

  // ---------- the page's own WebSockets ----------
  var open = 0;
  var WS = window.WebSocket;
  function sockets(d) {
    var was = open > 0;
    open = Math.max(0, open + d);
    if (was !== open > 0) post({ live: open > 0 });
  }
  if (WS) {
    var W = function (u, p) {
      var s = p === undefined ? new WS(u) : new WS(u, p);
      var counted = false;
      s.addEventListener('open', function () {
        counted = true;
        sockets(1);
      });
      s.addEventListener('close', function () {
        if (counted) sockets(-1);
        counted = false;
      });
      return s;
    };
    W.prototype = WS.prototype;
    ['CONNECTING', 'OPEN', 'CLOSING', 'CLOSED'].forEach(function (k) {
      W[k] = WS[k];
    });
    window.WebSocket = W;
  }

  // ---------- the element picker ----------
  var pk = null;
  function selectorOf(el) {
    var parts = [];
    for (var n = el, i = 0; n && n.nodeType === 1 && i < 5; n = n.parentElement, i++) {
      if (n.id && /^[A-Za-z][\w-]*$/.test(n.id)) {
        parts.unshift('#' + n.id);
        break;
      }
      var s = n.tagName.toLowerCase();
      var cls = Array.prototype.filter
        .call(n.classList, function (c) {
          return /^[A-Za-z_][\w-]*$/.test(c) && c.length < 32;
        })
        .slice(0, 2);
      if (cls.length) s += '.' + cls.join('.');
      var p = n.parentElement;
      if (p) {
        var same = Array.prototype.filter.call(p.children, function (c) {
          return c.tagName === n.tagName;
        });
        if (same.length > 1) s += ':nth-of-type(' + (same.indexOf(n) + 1) + ')';
      }
      parts.unshift(s);
      if (n === document.body) break;
    }
    return parts.join(' > ');
  }
  var STYLES = ['display', 'position', 'width', 'height', 'margin', 'padding', 'color', 'background-color', 'font-family', 'font-size', 'font-weight', 'line-height', 'border', 'border-radius', 'gap'];
  function pickedOf(el) {
    var r = el.getBoundingClientRect();
    var cs = getComputedStyle(el);
    var st = STYLES.map(function (k) {
      return k + ': ' + cs.getPropertyValue(k);
    }).join('; ');
    var html = el.outerHTML;
    if (html.length > 1500) html = html.slice(0, 1500) + '…';
    var t = (el.innerText || el.textContent || '').replace(/\s+/g, ' ').trim();
    return {
      selector: selectorOf(el),
      text: t.slice(0, 160),
      size: Math.round(r.width) + ' × ' + Math.round(r.height),
      html: html,
      styles: st,
      rect: [r.left, r.top, r.width, r.height],
      view: [innerWidth, innerHeight],
    };
  }
  function at(x, y) {
    var el = document.elementFromPoint(x, y);
    return el && el !== pk.box && el !== pk.tag ? el : null;
  }
  function show(el) {
    pk.el = el;
    if (!el) {
      pk.box.style.display = pk.tag.style.display = 'none';
      return;
    }
    var r = el.getBoundingClientRect();
    var b = pk.box.style;
    b.display = 'block';
    b.left = r.left + 'px';
    b.top = r.top + 'px';
    b.width = r.width + 'px';
    b.height = r.height + 'px';
    var t = pk.tag;
    t.textContent = selectorOf(el).split(' > ').pop().replace(/:nth-of-type\(\d+\)$/, '') + '  ' + Math.round(r.width) + ' × ' + Math.round(r.height);
    t.style.display = 'block';
    t.style.left = Math.max(4, Math.min(r.left, innerWidth - 220)) + 'px';
    t.style.top = (r.top > 26 ? r.top - 24 : Math.min(innerHeight - 24, r.bottom + 4)) + 'px';
  }
  function swallow(e) {
    e.preventDefault();
    e.stopPropagation();
    e.stopImmediatePropagation();
  }
  function move(e) {
    var el = at(e.clientX, e.clientY);
    if (el !== pk.el) show(el);
  }
  function down(e) {
    swallow(e);
    show(at(e.clientX, e.clientY));
  }
  function click(e) {
    swallow(e);
    var el = at(e.clientX, e.clientY) || pk.el;
    stopPick();
    if (el) post({ picked: pickedOf(el) });
  }
  function key(e) {
    if (e.key === 'Escape') {
      swallow(e);
      stopPick();
    }
  }
  var EVS = [['pointermove', move], ['pointerdown', down], ['mousedown', swallow], ['mouseup', swallow], ['pointerup', swallow], ['click', click], ['keydown', key]];
  function startPick() {
    if (pk) return;
    var box = document.createElement('div');
    box.style.cssText = 'position:fixed;z-index:2147483647;pointer-events:none;display:none;box-sizing:border-box;border:2px solid #2c67d1;background:rgba(44,103,209,.10);border-radius:3px';
    var tag = document.createElement('div');
    tag.style.cssText = 'position:fixed;z-index:2147483647;pointer-events:none;display:none;font:600 11px/20px ui-monospace,Menlo,monospace;background:#1d1d1c;color:#fff;padding:0 7px;border-radius:5px;white-space:nowrap;max-width:216px;overflow:hidden;text-overflow:ellipsis';
    (document.body || document.documentElement).append(box, tag);
    pk = { box: box, tag: tag, el: null, cursor: document.documentElement.style.cursor };
    document.documentElement.style.cursor = 'crosshair';
    EVS.forEach(function (x) {
      addEventListener(x[0], x[1], { capture: true, passive: false });
    });
    post({ picking: true });
  }
  function stopPick() {
    if (!pk) return;
    EVS.forEach(function (x) {
      removeEventListener(x[0], x[1], { capture: true });
    });
    pk.box.remove();
    pk.tag.remove();
    document.documentElement.style.cursor = pk.cursor;
    pk = null;
    post({ picking: false });
  }

  // ---------- a picture of the page ----------
  // The page is copied with each element's computed styles written on it (only those that differ from the tag's
  // own default or from its parent's), drawn as an SVG <foreignObject>, and the SVG drawn on a canvas. Pictures,
  // backgrounds and fonts come along as data only when they are this page's own origin's.
  var SKIP = /^(transition|animation|will-change|cursor|pointer-events|caret|-webkit-tap|user-select|-webkit-user)/;
  function shoot(id, rect) {
    var done = function (blob, why) {
      post({ shot: { id: id, blob: blob || null, why: why || '' } });
    };
    try {
      shootNow(rect).then(
        function (b) {
          done(b);
        },
        function (e) {
          done(null, String((e && e.message) || e));
        },
      );
    } catch (e) {
      done(null, String((e && e.message) || e));
    }
  }
  function own(u) {
    try {
      return new URL(u, location.href).origin === location.origin;
    } catch (e) {
      return false;
    }
  }
  function dataOf(u, cache, budget) {
    if (!own(u)) return Promise.resolve(null);
    var abs = new URL(u, location.href).href;
    if (cache[abs]) return cache[abs];
    return (cache[abs] = fetch(abs, { credentials: 'same-origin' })
      .then(function (r) {
        return r.ok ? r.blob() : null;
      })
      .then(function (b) {
        if (!b || b.size > 4 * 1024 * 1024 || budget.left < b.size) return null;
        budget.left -= b.size;
        return new Promise(function (ok) {
          var fr = new FileReader();
          fr.onload = function () {
            ok(fr.result);
          };
          fr.onerror = function () {
            ok(null);
          };
          fr.readAsDataURL(b);
        });
      })
      .catch(function () {
        return null;
      }));
  }
  function urlsIn(v) {
    var out = [];
    v.replace(/url\(\s*(['"]?)([^'")]+)\1\s*\)/g, function (_, q, u) {
      out.push(u);
      return _;
    });
    return out;
  }
  function shootNow(rect) {
    var W = innerWidth,
      H = innerHeight;
    var x = rect ? Math.max(0, rect[0]) : 0,
      y = rect ? Math.max(0, rect[1]) : 0;
    var w = rect ? Math.min(W - x, rect[2]) : W,
      h = rect ? Math.min(H - y, rect[3]) : H;
    if (w < 2 || h < 2) return Promise.reject(new Error('There is nothing there to take a picture of.'));
    var all = document.body ? document.body.getElementsByTagName('*') : [];
    if (all.length > 12000) return Promise.reject(new Error('This page has too many parts to take a picture of.'));
    var ref = document.createElement('iframe');
    ref.style.cssText = 'position:fixed;left:-10px;top:-10px;width:1px;height:1px;border:0;visibility:hidden';
    document.documentElement.appendChild(ref);
    var rd = ref.contentDocument;
    var defs = {};
    function def(tag) {
      if (defs[tag]) return defs[tag];
      var e = rd.createElement(tag);
      rd.body.appendChild(e);
      var cs = rd.defaultView.getComputedStyle(e);
      var o = {};
      for (var i = 0; i < cs.length; i++) o[cs[i]] = cs.getPropertyValue(cs[i]);
      rd.body.removeChild(e);
      return (defs[tag] = o);
    }
    var cache = {},
      budget = { left: 24 * 1024 * 1024 },
      waits = [],
      pseudo = [],
      n = 0;
    function styleOf(cs, d, parent, fixed) {
      var s = '';
      for (var i = 0; i < cs.length; i++) {
        var k = cs[i];
        if (k.charCodeAt(0) === 45 && k.charCodeAt(1) === 45) continue;
        if (SKIP.test(k)) continue;
        var v = cs.getPropertyValue(k);
        if (v === d[k] && (!parent || v === parent.getPropertyValue(k))) continue;
        s += k + ':' + v + ';';
      }
      return s;
    }
    function copy(src, dst, parentCs) {
      var cs = getComputedStyle(src);
      var tag = src.tagName.toLowerCase();
      var s = styleOf(cs, def(tag), parentCs);
      if (cs.position === 'fixed') {
        var r = src.getBoundingClientRect();
        s += 'position:absolute;left:' + (r.left + scrollX) + 'px;top:' + (r.top + scrollY) + 'px;right:auto;bottom:auto;width:' + r.width + 'px;height:' + r.height + 'px;';
      }
      if (cs.backgroundImage && cs.backgroundImage !== 'none') {
        urlsIn(cs.backgroundImage).forEach(function (u) {
          waits.push(
            dataOf(u, cache, budget).then(function (d) {
              dst.style.backgroundImage = d ? cs.backgroundImage.split(u).join(d) : 'none';
            }),
          );
        });
      }
      dst.setAttribute('style', s);
      ['::before', '::after'].forEach(function (pp) {
        var ps = getComputedStyle(src, pp);
        var c = ps.getPropertyValue('content');
        if (!c || c === 'none' || c === 'normal') return;
        var cls = '__lp' + n++;
        dst.classList.add(cls);
        pseudo.push('.' + cls + pp + '{' + styleOf(ps, def('span'), cs) + 'content:' + c + ';}');
      });
      if (tag === 'img') {
        var u = src.currentSrc || src.src;
        dst.removeAttribute('srcset');
        dst.removeAttribute('loading');
        waits.push(
          dataOf(u, cache, budget).then(function (d) {
            if (d) dst.setAttribute('src', d);
            else dst.removeAttribute('src');
          }),
        );
      } else if (tag === 'canvas') {
        try {
          var im = document.createElement('img');
          im.setAttribute('src', src.toDataURL());
          im.setAttribute('style', s);
          dst.replaceWith(im);
          return;
        } catch (e) {}
      } else if (tag === 'input') {
        dst.setAttribute('value', src.value);
        if (src.checked) dst.setAttribute('checked', '');
      } else if (tag === 'textarea') {
        dst.textContent = src.value;
      } else if (tag === 'iframe' || tag === 'video' || tag === 'object' || tag === 'embed') {
        var box = document.createElement('div');
        box.setAttribute('style', s + 'background:#ececea;');
        dst.replaceWith(box);
        return;
      }
      var sk = src.children,
        dk = dst.children;
      for (var i = 0, j = 0; i < sk.length; i++, j++) {
        var c = sk[i];
        var tn = c.tagName.toLowerCase();
        if (tn === 'script' || tn === 'noscript' || tn === 'template' || (pk && (c === pk.box || c === pk.tag))) {
          dk[j].remove();
          j--;
          continue;
        }
        copy(c, dk[j], cs);
      }
    }
    var fonts = [];
    try {
      Array.prototype.forEach.call(document.styleSheets, function (sh) {
        var rules;
        try {
          rules = sh.cssRules;
        } catch (e) {
          return;
        }
        Array.prototype.forEach.call(rules || [], function (r) {
          if (r.type !== 5 || fonts.length >= 40) return;
          var t = r.cssText;
          var base = sh.href || location.href;
          var us = urlsIn(t);
          fonts.push(
            Promise.all(
              us.map(function (u) {
                return dataOf(new URL(u, base).href, cache, budget);
              }),
            ).then(function (ds) {
              us.forEach(function (u, i) {
                t = t.split(u).join(ds[i] || 'about:blank');
              });
              return t;
            }),
          );
        });
      });
    } catch (e) {}
    var root = document.documentElement;
    var body = document.body;
    var rootCs = getComputedStyle(root);
    var outer = document.createElement('div');
    var bodyCopy = body.cloneNode(true);
    var holder = document.createElement('div');
    holder.setAttribute('style', styleOf(rootCs, def('div'), null) + 'position:relative;margin:0;width:' + Math.max(root.scrollWidth, W) + 'px;height:' + Math.max(root.scrollHeight, H) + 'px;');
    copy(body, bodyCopy, rootCs);
    var b2 = document.createElement('div');
    b2.setAttribute('style', bodyCopy.getAttribute('style') || '');
    if (bodyCopy.className) b2.className = bodyCopy.className;
    while (bodyCopy.firstChild) b2.appendChild(bodyCopy.firstChild);
    holder.appendChild(b2);
    outer.appendChild(holder);
    ref.remove();
    var bg = rootCs.backgroundColor;
    if (!bg || bg === 'rgba(0, 0, 0, 0)' || bg === 'transparent') bg = getComputedStyle(body).backgroundColor;
    if (!bg || bg === 'rgba(0, 0, 0, 0)' || bg === 'transparent') bg = '#ffffff';
    return Promise.all(waits)
      .then(function () {
        return Promise.all(fonts);
      })
      .then(function (faces) {
        var st = document.createElement('style');
        st.textContent = faces.join('\n') + '\n' + pseudo.join('\n');
        outer.insertBefore(st, outer.firstChild);
        var xml = new XMLSerializer().serializeToString(outer);
        var svg =
          '<svg xmlns="http://www.w3.org/2000/svg" width="' + w + '" height="' + h + '" viewBox="' + (x + scrollX) + ' ' + (y + scrollY) + ' ' + w + ' ' + h + '">' +
          '<foreignObject x="0" y="0" width="' + Math.max(root.scrollWidth, W) + '" height="' + Math.max(root.scrollHeight, H) + '">' + xml + '</foreignObject></svg>';
        return new Promise(function (ok, no) {
          var img = new Image();
          img.onload = function () {
            var k = Math.min(2, window.devicePixelRatio || 1, 4096 / Math.max(w, h));
            var cv = document.createElement('canvas');
            cv.width = Math.round(w * k);
            cv.height = Math.round(h * k);
            var g = cv.getContext('2d');
            g.fillStyle = bg;
            g.fillRect(0, 0, cv.width, cv.height);
            g.scale(k, k);
            g.drawImage(img, 0, 0, w, h);
            try {
              cv.toBlob(function (b) {
                b ? ok(b) : no(new Error('The picture could not be made.'));
              }, 'image/png');
            } catch (e) {
              no(new Error('This window cannot make a picture of the page.'));
            }
          };
          img.onerror = function () {
            no(new Error('The picture could not be drawn.'));
          };
          img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
        });
      });
  }

  // ---------- what the pane asks ----------
  addEventListener('message', function (e) {
    if (e.source !== P) return;
    var d = e.data && e.data.lumenPreview;
    if (d === 'hello') {
      if (e.origin && e.origin !== 'null') O = e.origin;
      heard = true;
      say();
      post({ live: open > 0 });
      if (lines.length && !timer) timer = setTimeout(flush, 0);
    } else if (d === 'back') history.back();
    else if (d === 'forward') history.forward();
    else if (d === 'reload') location.reload();
    else if (d === 'pick') startPick();
    else if (d === 'unpick') stopPick();
    else if (d && typeof d === 'object' && d.shoot) {
      var r = d.shoot.rect;
      shoot(String(d.shoot.id).slice(0, 40), Array.isArray(r) && r.length === 4 ? r.map(Number) : null);
    }
  });
})();
