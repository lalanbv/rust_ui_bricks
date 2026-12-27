'use strict';

/** <summary>把純文字綁到同一個對話框中的按鈕。定位和指標命中都採用視口座標，不把每次移動送往原生程序。</summary> */
function attachTooltip(root, button, label, text, enqueue) {
  const lifetime = new AbortController();
  const options = {signal:lifetime.signal};
  const coarse = matchMedia('(hover: none) and (pointer: coarse)');
  let dismissed = false, overButton = false, overText = false;
  let current = null, settled = Promise.resolve();
  label.textContent = text;
  label.hidden = true;
  label.dataset.layout = 'floating';
  label.setAttribute('role','tooltip');
  const prior = button.getAttribute('aria-describedby') || '';
  if (text.trim()) { button.setAttribute('aria-describedby', (prior + ' ' + label.id).trim()); }

  /** <summary>讀取瀏覽器排版後的外框。保留完整文字所需寬高，起點依視口邏輯像素就近取整。</summary> */
  function observed() {
    const b = label.getBoundingClientRect();
    return [Math.round(b.left),Math.round(b.top),Math.ceil(b.width),Math.ceil(b.height)];
  }

  /** <summary>同一幾何只送一次。量測與回讀分兩次處理，每次非同步回覆均核對目前節點和量測代次。</summary> */
  function project(anchor, viewport, size) {
    const key = JSON.stringify([anchor,viewport,size]);
    if (current?.key === key) {
      if (current.inline) { label.dataset.layout = 'inline'; }
      else if (current.panel) {
        label.style.left = current.panel[0] + 'px';
        label.style.top = current.panel[1] + 'px';
        // 純樣式位移不會改變來源尺寸。重讀時若外框已偏移，撤銷原確認，保留可見說明。
        if (current.ticket && observed().some((n,i) => { return n !== current.panel[i]; })) {
          current.ticket = null;
          current.inline = true;
          label.dataset.layout = 'inline';
        }
      }
      return;
    }
    const opening = !current || current.opening;
    const round = {key,opening,ticket:null};
    current = round;
    const valid = () => { return current === round && !label.hidden && root.open &&
      root.isConnected && label.isConnected && !lifetime.signal.aborted; };
    const fallback = () => {
      round.inline = true;
      round.ticket = null;
      label.dataset.layout = 'inline';
    };
    settled = enqueue(async send => {
      if (!valid()) { return; }
      round.opening = false;
      const plan = await send({op:'Measure',anchor,viewport,size,opening});
      if (!valid()) { return; }
      if (!plan) { fallback(); return; }
      round.panel = plan.panel;
      label.style.left = plan.panel[0] + 'px';
      label.style.top = plan.panel[1] + 'px';
      const actual = observed();
      const accepted = await send({op:'Observe',ticket:plan.ticket,actual});
      if (!valid()) { return; }
      if (!accepted || observed().some((n,i) => { return n !== actual[i]; })) {
        fallback();
        return;
      }
      round.ticket = plan.ticket;
    });
  }

  /** <summary>嘗試上、下、右、左，靠近邊界時只平移橫軸。測量不完整或空間不足就交給行內換行。即時位置僅供等待原生投影期間使用。</summary> */
  function place() {
    // 先清除上一輪行內文字對高度的影響，避免視口接近臨界值時兩種版面交替。
    label.dataset.layout = 'floating';
    const a = button.getBoundingClientRect();
    const box = root.getBoundingClientRect();
    const left = Math.ceil(Math.max(0, box.left + root.clientLeft));
    const top = Math.ceil(Math.max(0, box.top + root.clientTop));
    const right = Math.floor(Math.min(innerWidth, box.left + root.clientLeft + root.clientWidth));
    const bottom = Math.floor(Math.min(innerHeight, box.top + root.clientTop + root.clientHeight));
    if (a.width <= 0 || a.height <= 0 || a.bottom <= top || a.top >= bottom ||
        a.right <= left || a.left >= right) {
      current = null;
      label.hidden = true;
      return;
    }
    label.hidden = false;
    const b = label.getBoundingClientRect();
    const x = Math.min(right - b.width, Math.max(left, (a.left + a.right - b.width) / 2));
    const y = Math.min(bottom - b.height, Math.max(top, (a.top + a.bottom - b.height) / 2));
    const choices = [[x, a.top - b.height], [x, a.bottom], [a.right, y], [a.left - b.width, y]];
    for (const [u,v] of choices) {
      if (b.width > 0 && b.height > 0 && u >= left && v >= top &&
          u + b.width <= right && v + b.height <= bottom) {
        label.style.left = u + 'px';
        label.style.top = v + 'px';
        const ax = Math.floor(a.left), ay = Math.floor(a.top);
        project([ax,ay,Math.ceil(a.right)-ax,Math.ceil(a.bottom)-ay],
          [left,top,right-left,bottom-top],[Math.ceil(b.width),Math.ceil(b.height)]);
        return;
      }
    }
    current = null;
    label.dataset.layout = 'inline';
  }

  /** <summary>焦點和指標都離開後才重啟。滑進浮層只能延續已經開啟的提示。</summary> */
  function refresh() {
    if (lifetime.signal.aborted || !root.open || !root.isConnected || !text.trim()) {
      current = null;
      label.hidden = true;
      return;
    }
    if (coarse.matches) {
      current = null;
      label.dataset.layout = 'inline';
      label.hidden = false;
      return;
    }
    if (document.activeElement !== button && !overButton && !overText) {
      dismissed = false;
      current = null;
      label.hidden = true;
    } else if (dismissed) {
      current = null;
      label.hidden = true;
    } else {
      place();
    }
  }
  button.addEventListener('focus',refresh,options);
  button.addEventListener('blur',refresh,options);
  button.addEventListener('pointerenter',() => { overButton = true; refresh(); },options);
  button.addEventListener('pointerleave',e => {
    overButton = false;
    overText = !label.hidden && e.relatedTarget === label;
    refresh();
  },options);
  label.addEventListener('pointerenter',() => {
    if (!label.hidden) { overText = true; }
  },options);
  label.addEventListener('pointerleave',e => {
    overText = false;
    overButton = e.relatedTarget === button;
    refresh();
  },options);
  root.addEventListener('scroll',refresh,options);
  window.addEventListener('resize',refresh,options);
  coarse.addEventListener('change',refresh,options);
  const observer = new ResizeObserver(refresh);
  observer.observe(root);
  observer.observe(button);
  document.fonts.ready.then(refresh);
  refresh();
  return {
    refresh,
    /** <summary>等待最近一次定位命令，重排發生時繼續等有效的那一輪。</summary> */
    async ready() {
      let round;
      do {
        round = settled;
        await round;
      } while (round !== settled);
    },
    /** <summary>只有目前仍可讀取且位置未再變動的浮層才有確認序號。</summary> */
    receipt() {
      if (label.hidden || !current?.ticket || observed().some((n,i) => { return n !== current.panel[i]; })) { return null; }
      return current.ticket;
    },
    /** <summary>只有可見浮層會消費退出鍵。行內文字留給捲動區。</summary> */
    dismiss() {
      if (label.hidden || label.dataset.layout !== 'floating' || lifetime.signal.aborted) { return false; }
      dismissed = true;
      overText = false;
      current = null;
      label.hidden = true;
      return true;
    },
    /** <summary>同步撤銷舊頁的監聽器，晚到的字形和觀察回呼只接觸舊節點。</summary> */
    dispose() {
      lifetime.abort();
      observer.disconnect();
      current = null;
      label.hidden = true;
      if (prior) { button.setAttribute('aria-describedby',prior); }
      else { button.removeAttribute('aria-describedby'); }
    }
  };
}
