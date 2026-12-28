'use strict';
const byId = id => { return document.getElementById(id) };
const field = byId('field');
const station = byId('station');
let dialog = byId('confirmation');
const invoke = window.__TAURI__.core.invoke;
let session, promptId, sequence = 0n, composing = false, pending = Promise.resolve();
const counters = [0n, 0n, 0n];
const layoutKinds = new Set(['Layout', 'Replace', 'Unmounted']);
const narrow = matchMedia('(max-width:709px)');
let scheduled = false;
const editorKinds = new Set(['Edit', 'StationEdit', 'StationStep', 'StationConfirm', 'CheckName', 'CompleteName']);
let waiting, handshakeTimer, stopped = false;
let latestEdit = 0, inFlight = false;
const oversized = new Set();
const encoder = new TextEncoder();
let stableData, groupSnapshot;
let commands = byId('commands');
let commandOrigin;
const launcher = byId('launcher');
let detail = byId('record-info');
let detailHint;

/** <summary>先撤銷視窗及尺寸監聽再離開原生對話框，避免跨頁延長舊節點壽命。</summary> */
function closeDetail() {
  detailHint?.dispose();
  detailHint = null;
  detail.close();
}

/** <summary>只在列表列上接管導覽，編輯欄內保留全選和輸入法預編輯。</summary> */
function rowControl(item,label) {
  const row = document.createElement('div');
  row.className = item.label.includes('\n') ? 'record-entry tile' : 'record-entry';
  const button = document.createElement('button');
  button.id = 'row-' + item.row;
  button.textContent = '明細';
  button.setAttribute('aria-label','查閱 PK-' + item.row + ' 明細');
  button.setAttribute('aria-haspopup','dialog');
  const operate = operation => {
    if (!row.isConnected || detail.open || dialog.open || commands.open) { return; }
    dispatch({kind:'Row',key:item.row,stamp:item.choice.stamp,operation});
  };
  button.onclick = () => { operate({op:'Open'}); };
  row.onkeydown = e => {
    if (composing || e.isComposing || e.altKey) { return; }
    const extend = e.shiftKey;
    const keys = {ArrowDown:{op:'Down',extend},ArrowUp:{op:'Up',extend},Enter:{op:'Open'},
      ' ':{op:'Toggle',extend},Escape:{op:'Reset'}};
    const command = e.metaKey || e.ctrlKey;
    const op = command ? (e.key.toLowerCase() === 'a' && !extend && {op:'All'}) :
      (Object.hasOwn(keys,e.key) && keys[e.key]);
    if (!op) { return; }
    e.preventDefault();
    if (!e.repeat || (!extend && ['Up','Down'].includes(op.op))) { operate(op); }
  };
  row.append(label,button);
  return row;
}

/** <summary>每次開啟掛載獨立節點。寫入需在使用者手勢內啟動，晚到的完成回覆不能覆蓋下一筆。</summary> */
function showDetail(data) {
  if (detail.open && detail.dataset.stamp === data.stamp) {
    detail.querySelector('output').textContent = data.feedback;
    byId('copy-code').textContent = data.copy;
    detailHint.refresh();
    if (data.failed) { byId('info-code').select(); }
    return;
  }
  if (detail.open) { closeDetail(); }
  const node = detail.cloneNode(true);
  detail.replaceWith(node);
  detail = node;
  node.dataset.stamp = data.stamp;
  byId('info-title').textContent = data.title;
  node.querySelector('output').textContent = '';
  node.querySelector('dl').replaceChildren();
  for (const [key,value] of data.fields) {
    const name = document.createElement('dt');
    name.textContent = key;
    const field = document.createElement('dd');
    if (key === '編號') {
      const code = document.createElement('input');
      code.setAttribute('aria-label','印件編號');
      code.id = 'info-code';
      code.value = value;
      code.readOnly = true;
      field.append(code);
    } else { field.textContent = value; }
    node.querySelector('dl').append(name,field);
  }
  const live = () => { return node === detail && node.open && node.isConnected && session &&
    stableData.record?.stamp === data.stamp; };
  const act = operation => {
    if (live()) { dispatch({kind:'Row',key:data.id,stamp:data.stamp,operation}); }
  };
  byId('info-close').onclick = () => { act({op:'Close'}); };
  const cancel = () => {
    if (live() && !detailHint.dismiss()) { act({op:'Close'}); }
  };
  node.oncancel = e => { e.preventDefault(); cancel(); };
  node.onkeydown = e => {
    if ((e.repeat || e.isComposing) && ['Enter',' ','Escape'].includes(e.key)) { e.preventDefault(); }
    if (e.key === 'Escape' && !e.repeat && !e.isComposing) { e.preventDefault(); cancel(); }
  };
  const copy = byId('copy-code');
  copy.textContent = data.copy;
  // 等待寫入時保留鍵盤焦點，使用忙碌旗標拒絕重入，避免停用按鈕使焦點跳回頁面。
  copy.removeAttribute('aria-busy');
  copy.onclick = async () => {
    if (!live() || inFlight || copy.hasAttribute('aria-busy')) { return; }
    copy.setAttribute('aria-busy','true');
    let ok = false;
    try {
      if (session.testOutput) { ok = data.code === 'PK-2414'; }
      else { await navigator.clipboard.writeText(data.code); ok = true; }
    } catch { ok = false; }
    if (!live()) { return; }
    copy.removeAttribute('aria-busy');
    act({op:'Copy',ok});
  };
  node.showModal();
  byId('info-close').focus();
  detailHint = attachTooltip(node,copy,byId('copy-hint'),data.hint,work => {
    // 與編輯和明細命令共用順序。舊節點的量測不准拿新頁的權杖發送。
    const run = pending.then(() => {
      if (!live()) { return; }
      return work(step => {
        if (!live()) { return null; }
        return send({kind:'Hint',key:data.id,stamp:data.stamp,step});
      });
    });
    pending = run.catch(failed);
    return pending;
  });
}

document.addEventListener('keydown',e => {
  if (!session || !stableData || composing || e.isComposing || e.altKey || e.shiftKey ||
      detail.open || commands.open || dialog.open || oversized.size || e.defaultPrevented) { return; }
  if (e.ctrlKey || e.metaKey) {
    if (stableData.station !== null && e.key.toLowerCase() === 's') {
      e.preventDefault();
      if (!e.repeat) { byId('action-41')?.click(); }
    }
    return;
  }
  if (stableData.station !== null) { return; }
  if (e.key === '/' && !e.target.closest('input,textarea,[contenteditable]')) {
    e.preventDefault();
    field.focus();
    field.select();
  } else if (e.key === 'Escape' && e.target === field && field.value) {
    e.preventDefault();
    field.value = '';
    publishEdit(field,'Edit');
  }
});

/** <summary>以頁面事件檢查方向鍵、跳過取消列、清除錨點、冪等全選、舊節點、複製回覆和復焦。</summary> */
async function checkDetails(press) {
  const key = async (k,options={}) => {
    document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:k,bubbles:true,cancelable:true,...options}));
    await pending;
  };
  byId('row-2415').focus();
  await key('ArrowDown',{shiftKey:true});
  if (document.activeElement !== byId('row-2414')) { throw Error('detail-down'); }
  await key(' ');
  if (byId('action-53').indeterminate) { throw Error('detail-disabled'); }
  await key('Enter');
  if (!detail.open || document.activeElement !== byId('info-close') || byId('info-code').value !== 'PK-2414' ||
      !detail.textContent.includes('無法匯出')) { throw Error('detail-open'); }
  const old = detail;
  const copy = byId('copy-code'), hint = byId('copy-hint');
  const enter = (el,kind,other) => {
    el.dispatchEvent(new PointerEvent(kind,{relatedTarget:other,pointerType:'mouse'}));
  };
  enter(copy,'pointerenter',null);
  enter(copy,'pointerleave',hint);
  enter(hint,'pointerenter',copy);
  if (hint.hidden || document.activeElement !== byId('info-close')) { throw Error('hint-hover'); }
  enter(hint,'pointerleave',null);
  if (!hint.hidden) { throw Error('hint-leave'); }
  copy.focus();
  await detailHint.ready();
  if (!detailHint.receipt()) { throw Error('hint-initial-measure'); }
  const panel = hint.getBoundingClientRect(), anchor = copy.getBoundingClientRect();
  if (hint.hidden || hint.dataset.layout !== 'floating' || panel.width <= 0 || panel.height <= 0 ||
      panel.left < 0 || panel.right > innerWidth || panel.top < 0 || panel.bottom > innerHeight ||
      (panel.left < anchor.right && panel.right > anchor.left && panel.top < anchor.bottom && panel.bottom > anchor.top) ||
      hint.getAttribute('role') !== 'tooltip' || copy.getAttribute('aria-describedby') !== hint.id ||
      hint.textContent !== '只複製編號，可貼回搜尋欄。' || hint.tabIndex >= 0) { throw Error('hint-layout'); }
  // 用真實對話框約束可用寬度，檢查完整換行與恢復，不依賴變更系統視窗大小。
  detail.style.width = '168px';
  detailHint.refresh();
  if (hint.hidden || hint.dataset.layout !== 'inline' || detailHint.dismiss() ||
      hint.getBoundingClientRect().height <= panel.height) { throw Error('hint-inline'); }
  detail.style.removeProperty('width');
  detailHint.refresh();
  if (hint.hidden || hint.dataset.layout !== 'floating') { throw Error('hint-reflow'); }
  await detailHint.ready();
  if (!detailHint.receipt()) { throw Error('hint-reflow-measure'); }
  const prior = sequence;
  detailHint.refresh();
  await detailHint.ready();
  if (!detailHint.receipt() || sequence !== prior) { throw Error('hint-same-measure'); }
  await key('Escape',{isComposing:true});
  await key('Escape',{repeat:true});
  if (hint.hidden) { throw Error('hint-input'); }
  await key('Escape');
  await key('Escape',{repeat:true});
  detailHint.refresh();
  if (!hint.hidden || !detail.open || document.activeElement !== copy || sequence !== prior) {
    throw Error('hint-escape');
  }
  byId('info-close').focus();
  copy.focus();
  if (hint.hidden) { throw Error('hint-reset'); }
  // 量測寬高不變，僅移動實際顯示區。舊票不得通過，再次進入才可恢復。
  hint.style.transform = 'translateX(3px)';
  await detailHint.ready();
  if (detailHint.receipt() || hint.dataset.layout !== 'inline' || detailHint.dismiss()) { throw Error('hint-displaced'); }
  hint.style.removeProperty('transform');
  byId('info-close').focus();
  copy.focus();
  await detailHint.ready();
  const ticket = detailHint.receipt();
  if (!ticket) { throw Error('hint-fresh-measure'); }
  detail.dispatchEvent(new Event('cancel',{cancelable:true}));
  if (!hint.hidden || !detail.open || document.activeElement !== copy) { throw Error('hint-cancel'); }
  await send({kind:'Row',key:2414,stamp:detail.dataset.stamp,operation:{op:'HintObserved',ticket}});
  copy.click();
  await pending;
  if (!hint.hidden || document.activeElement !== copy || old.querySelector('output').textContent !== '已複製編號') { throw Error('detail-copy'); }
  await key('Escape');
  if (detail.open || document.activeElement !== byId('row-2414')) { throw Error('detail-close'); }
  byId('row-2418').click();
  await pending;
  const before = sequence;
  enter(copy,'pointerenter',null);
  old.dispatchEvent(new Event('cancel',{cancelable:true}));
  if (!hint.hidden || !byId('copy-hint').hidden || copy.hasAttribute('aria-describedby')) { throw Error('hint-old'); }
  old.querySelector('#copy-code').click();
  old.querySelector('#info-close').click();
  await pending;
  if (before !== sequence || byId('info-code').value !== 'PK-2418' || !detail.open) { throw Error('detail-old'); }
  byId('info-close').click();
  await pending;
  await key(' ');
  await key('ArrowDown',{shiftKey:true});
  if (!byId('action-3417').checked || !byId('action-3418').checked) { throw Error('detail-range'); }
  await key('Escape');
  await key('a',{ctrlKey:true});
  await key('a',{metaKey:true});
  if (!byId('action-53').checked) { throw Error('detail-all'); }
  await press(56);
}


/** <summary>按鈕與快捷鍵只在背景可操作時啟動，保存原掛載識別供返回時查找。</summary> */
function openCommands() {
  if (!session || composing || inFlight || oversized.size || commands.open || dialog.open || detail.open) { return; }
  commandOrigin = document.activeElement.id || 'field';
  dispatch({kind:'QuickOpen'});
}
launcher.onclick = openCommands;
document.addEventListener('keydown', e => {
  if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    if (!e.repeat && !e.isComposing) { openCommands(); }
  }
});

/** <summary>每次開啟建立新的對話框。連續輸入依序借用前一個回覆，舊按鈕的版次保持不變。</summary> */
function mountCommands() {
  const node = commands.cloneNode(true);
  commands.replaceWith(node);
  commands = node;
  const input = node.querySelector('input');
  input.value = '';
  let ime = false, invalid = false, edits = 0, committing = false;
  const operate = (operation, exact) => {
    if (node !== commands || !node.open || !session || committing || ime ||
        (invalid && operation.op !== 'Cancel')) { return; }
    const commit = ['Pick','Confirm','Cancel','Root','Back'].includes(operation.op);
    const edit = operation.op === 'Edit' ? ++edits : edits;
    if (commit) { committing = true; input.readOnly = true; }
    pending = pending.then(async () => {
      if (!session || node !== commands || !node.open || !stableData.commands) { return; }
      const stamp = stableData.commands.stamp;
      if (exact && stamp !== exact) { return; }
      const data = await send({kind:'Quick',stamp,operation});
      if (node !== commands || !node.open) { return; }
      if (data.commands) {
        stableData = data;
        if (edit === edits && !ime && !invalid) { node.project(data.commands); }
      } else {
        await render(data, latestEdit);
      }
    }).catch(failed).finally(() => {
      if (commit) { committing = false; input.readOnly = false; }
    });
  };
  const publish = () => {
    if (ime) { return; }
    invalid = encoder.encode(input.value).length > 4096 || /[\u0000-\u001f\u007f-\u009f\u2028\u2029]/.test(input.value);
    input.setAttribute('aria-invalid',String(invalid));
    if (invalid) {
      node.querySelector('output').textContent = '搜尋限單行，請縮短至 4096 位元組以內。';
      node.querySelector('#results').replaceChildren();
      input.removeAttribute('aria-activedescendant');
      return;
    }
    operate({op:'Edit',value:input.value});
  };
  input.addEventListener('compositionstart', () => { ime = true; });
  input.addEventListener('compositionend', () => { ime = false; publish(); });
  input.oninput = e => { if (!e.isComposing) { publish(); } };
  node.oncancel = e => { e.preventDefault(); if (!ime) { operate({op:'Cancel'}); } };
  node.onkeydown = e => {
    if (ime || e.isComposing) { return; }
    if (e.key === 'Escape') { e.preventDefault(); if (!e.repeat) { operate({op:'Cancel'}); } return; }
    if (e.target !== input) { return; }
    const keys = {ArrowDown:'Next',ArrowUp:'Previous',PageDown:'PageNext',PageUp:'PagePrevious',Enter:'Confirm'};
    if (!input.value) { Object.assign(keys,{Backspace:'Back',Home:'Home',End:'End'}); }
    if (!Object.hasOwn(keys,e.key)) { return; }
    e.preventDefault();
    if (e.repeat && ['Enter','Backspace'].includes(e.key)) { return; }
    operate({op:keys[e.key]});
  };
  byId('command-close').onclick = () => { operate({op:'Cancel'}); };
  node.project = p => {
    if (input.value !== p.query) { input.value = p.query; }
    const path = node.querySelector('nav');
    path.replaceChildren();
    if (p.path.length > 1) {
      const home = document.createElement('button');
      home.textContent = p.path[0];
      home.onclick = () => { operate({op:'Root'},p.stamp); };
      path.append(home, document.createTextNode(' › ' + p.path[1]));
    }
    node.querySelector('output').textContent = p.status;
    input.removeAttribute('aria-activedescendant');
    const entries = p.items.map(item => {
      const b = document.createElement('button');
      b.id = 'command-' + item.key;
      b.tabIndex = -1;
      b.disabled = item.disabled;
      b.setAttribute('role','option');
      b.setAttribute('aria-selected',String(item.active));
      if (item.active) { input.setAttribute('aria-activedescendant',b.id); }
      const detail = document.createElement('small');
      detail.textContent = item.category ? '›' : item.group;
      b.append(document.createTextNode(item.label),detail);
      b.onclick = () => {
        if (b.isConnected && !b.disabled) { operate({op:'Pick',key:item.key},p.stamp); }
      };
      return b;
    });
    byId('results').replaceChildren(...entries);
    byId('previous').disabled = !p.previous;
    byId('next').disabled = !p.next;
    byId('previous').onclick = () => { operate({op:'PagePrevious'},p.stamp); };
    byId('next').onclick = () => { operate({op:'PageNext'},p.stamp); };
    input.focus({preventScroll:true});
    byId('results').querySelector('[aria-selected="true"]')?.scrollIntoView({block:'nearest'});
  };
  node.showModal();
}

/** <summary>舊清單已拆除時依掛載識別重新定位。下一步有業務提問就讓它接管焦點。</summary> */
function closeCommands(prompt) {
  commands.close();
  if (!prompt) {
    const target = byId(commandOrigin);
    if (target && !target.disabled && !target.closest('[hidden],[inert]')) { target.focus(); }
    else { field.focus(); }
  }
  commandOrigin = null;
}

/** <summary>以頁面按鍵、連續輸入和實體按鈕檢查舊節點、組字、路徑與焦點。</summary> */
async function checkCommands(settings) {
  field.focus();
  const key = async (target,key,options = {}) => {
    target.dispatchEvent(new KeyboardEvent('keydown',{bubbles:true,cancelable:true,key,...options}));
    await pending;
  };
  await key(field,'k',{ctrlKey:true});
  const old = commands;
  if (!old.open || document.activeElement !== old.querySelector('input')) { throw Error('command-open'); }
  await key(old.querySelector('input'),'Escape');
  if (old.open || document.activeElement !== field) { throw Error('command-focus'); }
  launcher.click();
  await pending;
  const input = commands.querySelector('input');
  if (old === commands || !commands.open || launcher.querySelectorAll('kbd').length !== 2) { throw Error('command-reopen'); }
  const before = sequence;
  old.querySelector('#command-close').click();
  input.dispatchEvent(new Event('compositionstart'));
  await key(input,'Enter');
  if (sequence !== before) { throw Error('command-old'); }
  input.dispatchEvent(new Event('compositionend'));
  await pending;
  const row = byId(settings ? 'command-10003' : 'command-10006');
  row.click();
  await pending;
  if (row.isConnected || !commands.querySelector('nav button')) { throw Error('command-group'); }
  await key(input,'ArrowDown');
  input.value = '沒有此命令';
  input.dispatchEvent(new Event('input'));
  await pending;
  if (byId('results').childElementCount) { throw Error('command-empty'); }
  commands.querySelector('nav button').click();
  await pending;
  if (input.value || commands.querySelector('nav button')) { throw Error('command-root'); }
  for (const char of (settings ? '紫韻' : '卡片')) {
    input.value += char;
    input.dispatchEvent(new Event('input'));
  }
  await pending;
  if (input.getAttribute('aria-activedescendant') !== (settings ? 'command-23' : 'command-71')) { throw Error('command-active'); }
  const baseline = stableData.publication;
  await key(input,'Enter');
  if (commands.open || document.activeElement !== field ||
      (settings ? baseline === stableData.publication : !byId('action-71').checked)) { throw Error('command-effect'); }
}



/** <summary>橋接最多接受 4096 位元組。超額時保留原生編輯器全文，阻止儲存或選站。</summary> */
function protectEditors() {
  const blocked = oversized.size > 0;
  for (const id of ['groups', 'settings-actions', 'station-options', 'geometry']) {
    const region = byId(id);
    if (region) { region.inert = blocked; }
  }
  byId('page-size').inert = blocked;
  for (const input of [field, station]) {
    input.setAttribute('aria-invalid', String(oversized.has(input) || (input === field && stableData.error)));
  }
  byId('status').textContent = blocked
    ? '已保留全文。請縮短至 4096 位元組以內，或在超長欄位按 Esc 還原。'
    : stableData.notice;
}

/** <summary>只將容量內的文字送入命令序列。省略超額輸入不會造成命令序號缺口。</summary> */
function publishEdit(input, kind) {
  if (!session || composing || dialog.open) { return; }
  if (input.value.length > 4096 || encoder.encode(input.value).length > 4096) {
    oversized.add(input);
    protectEditors();
    return;
  }
  oversized.delete(input);
  protectEditors();
  dispatch({kind, value:input.value});
}

/** <summary>固定命令通道依序執行，舊頁與重複訊息由 Rust 檢查。</summary> */
function send(command) {
  if (stopped || !session) { return Promise.reject(Error('closed')); }
  sequence++;
  // 安裝回覆以凍結的原序列尋址，不消耗任一業務序號。
  const slot = layoutKinds.has(command.kind) ? 2 : editorKinds.has(command.kind) ? 0 : 1;
  const serial = command.kind === 'Applied' ? command.ticket.serial : String(++counters[slot]);
  return invoke('send', { envelope: { page: session.page, token: session.token, sequence: serial, command } });
}

/** <summary>單頁只等一份回覆。查詢只重讀同一節點，使用原票取回結果，不重送業務命令。</summary> */
function confirmInstallation(ticket, measure, probe) {
  return new Promise((resolve, reject) => {
    if (waiting || stopped) { reject(Error('overlap')); return; }
    const current = {page:session.page, request:ticket.request, queried:false};
    waiting = current;
    // Rust 已穩定而最後一份回覆遺失時，主機已取消計時。此時也只讀一次同序結果。
    const lostReply = setTimeout(() => { if (!probe || probe === 'lost') { query(); } }, 2500);
    const limit = setTimeout(() => { finish(reject, Error('no-reply')); }, 5000);
    /** <summary>先釋放等待再交付。遲到回覆不能覆蓋新掛載。</summary> */
    function finish(deliver, value) {
      if (waiting !== current) { return; }
      clearTimeout(lostReply);
      clearTimeout(limit);
      waiting = null;
      deliver(value);
    }
    /** <summary>驗證通過後才回報，途中節點已更換則拒絕本輪。</summary> */
    function report() {
      try {
        measure();
        const discard = probe === 'lost' && !current.queried;
        send({kind:'Applied', ticket}).then(
          value => { if (!discard) { finish(resolve, value); } }, error => { finish(reject, error); });
      } catch (error) { finish(reject, error); }
    }
    /** <summary>僅隔離測試可故意略過第一次確認或保持沉默。</summary> */
    function query() {
      if (waiting !== current || current.queried) { return; }
      current.queried = true;
      if (probe !== 'silent') { report(); }
    }
    current.query = query;
    current.cancel = () => { finish(reject, Error('expired')); };
    if (!probe || probe === 'lost') { report(); }
  });
}

/** <summary>通知必須同時符合當前頁和原始請求。逾時後只允許重新載入。</summary> */
function observeInstallation(message) {
  if (stopped || message.page !== session?.page) { return; }
  if (message.expired) {
    const probe = session.probe && waiting?.queried;
    failed();
    if (probe && field.disabled && station.disabled && launcher.disabled && !waiting &&
        !byId('page-size').childElementCount && document.activeElement === byId('reload')) {
      byId('reload').click();
    }
  } else if (message.request === stableData?.tickets?.[0]?.request &&
             waiting?.page === message.page && waiting.request === message.request) {
    waiting.query();
  }
}

/** <summary>握手回覆逾時即結束頁面。晚到的資料無法重新啟用控制項。</summary> */
async function handshake() {
  const observe = new window.__TAURI__.core.Channel();
  observe.onmessage = observeInstallation;
  try {
    return await Promise.race([
      invoke('begin', {observe, challenge:Array.from(crypto.getRandomValues(new Uint8Array(32))), version:1}),
      new Promise((_, reject) => { handshakeTimer = setTimeout(() => { reject(Error('handshake')); }, 5000); })
    ]);
  } finally { clearTimeout(handshakeTimer); }
}

/** <summary>數字框和兩個按鈕各自綁定目前版次，卸下後的事件不得再進入命令序列。</summary> */
function renderPageSize(spec) {
  const block = byId('page-size');
  const restore = block.contains(document.activeElement);
  const input = document.createElement('input');
  input.id = 'page-value';
  input.type = 'number';
  for (const key of ['min', 'max', 'step', 'value']) { input[key] = String(spec[key]); }
  input.disabled = spec.disabled;
  const label = document.createElement('label');
  label.htmlFor = input.id;
  label.textContent = spec.label;

  /** <summary>畫面值等候正式回覆才前進。無效草稿和相同值只還原原本的數字。</summary> */
  function attempt(next) {
    input.value = String(spec.value);
    if (!input.isConnected || input.disabled || !Number.isSafeInteger(next) ||
        next < spec.min || next > spec.max || next === spec.value || (next - spec.min) % spec.step) { return; }
    dispatch({kind:'PageSize', stamp:spec.stamp, value:next});
  }

  /** <summary>端點不循環。原生按鈕可用鍵盤或指標啟動，重新繪製後回到數字欄。</summary> */
  function button(forward) {
    const item = document.createElement('button');
    item.id = forward ? 'page-more' : 'page-less';
    item.type = 'button';
    item.textContent = forward ? '＋' : '−';
    item.setAttribute('aria-label', (forward ? '增加' : '減少') + spec.label);
    item.disabled = spec.disabled || spec.value === (forward ? spec.max : spec.min);
    item.onclick = () => {
      if (!item.isConnected || item.disabled) { return; }
      input.focus({preventScroll:true});
      attempt(spec.value + (forward ? spec.step : -spec.step));
    };
    return item;
  }
  input.onchange = () => { attempt(input.valueAsNumber); };
  input.onkeydown = event => {
    if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) { return; }
    const values = new Map([['ArrowUp',spec.value + spec.step],['ArrowDown',spec.value - spec.step],
                            ['Home',spec.min],['End',spec.max],['Enter',input.valueAsNumber],['Escape',spec.value]]);
    if (!values.has(event.key)) { return; }
    event.preventDefault();
    event.stopPropagation();
    attempt(values.get(event.key));
  };
  block.replaceChildren(label, button(false), input, button(true));
  if (restore && !input.disabled) { input.focus({preventScroll:true}); }
}

/** <summary>核對網頁原生按鈕、鍵盤、焦點和失效節點，也比對四列的實際順序。</summary> */
async function checkPageSize() {
  const obsolete = byId('page-more');
  if (byId('page-value').valueAsNumber !== 3) { throw Error('page-size-initial'); }
  obsolete.click();
  await pending;
  const editor = byId('page-value');
  const ids = Array.from(document.querySelectorAll('tbody input'), input => { return input.id.slice(7); });
  if (editor.valueAsNumber !== 4 || document.activeElement !== editor ||
      ids.join() !== '3405,3408,3412,3414') { throw Error('page-size-increase'); }
  const before = sequence;
  obsolete.click();
  editor.value = '7';
  editor.dispatchEvent(new Event('change'));
  await pending;
  if (before !== sequence || editor.valueAsNumber !== 4) { throw Error('page-size-stale'); }
  editor.dispatchEvent(new KeyboardEvent('keydown', {key:'ArrowDown', bubbles:true, cancelable:true}));
  await pending;
  if (byId('page-value').valueAsNumber !== 3 || document.activeElement !== byId('page-value')) {
    throw Error('page-size-decrease');
  }
}

/** <summary>原生進度條只表示本頁比例，總數和頁外筆數用文字獨立呈現。</summary> */
function renderSummary(summary) {
  const block = byId('summary');
  block.hidden = !summary;
  if (!summary) { return; }
  renderPageSize(summary.stepper);
  const badge = byId('count');
  badge.textContent = summary.badge;
  badge.style.backgroundColor = summary.background;
  badge.style.color = summary.foreground;
  byId('page-count').textContent = summary.page;
  const bar = block.querySelector('progress');
  bar.hidden = !summary.progress;
  if (summary.progress) {
    bar.setAttribute('aria-label', summary.progress.label);
    bar.value = summary.progress.value;
    bar.style.accentColor = summary.progress.color;
  }
  const empty = byId('no-data');
  empty.hidden = !summary.empty;
  if (summary.empty) {
    empty.querySelector('h2').textContent = summary.empty.title;
    empty.querySelector('span').textContent = summary.empty.description;
  }
}

/** <summary>表頭、表列與一般操作共用穩定識別和回傳檢查。所有資料均視為純文字。</summary> */
function createControl(item) {
  if (item.choice) {
    const spec = item.choice;
    const label = document.createElement('label');
    label.className = item.chip ? 'choice chip' : 'choice';
    if (item.key >= 1000 && !item.label.includes('\n')) { label.classList.add('record'); }
    const input = document.createElement('input');
    input.id = 'action-' + item.key;
    input.type = spec.kind === 'radio' ? 'radio' : 'checkbox';
    if (spec.kind === 'switch') { input.setAttribute('role', 'switch'); }
    if (spec.group) { input.name = 'group-' + spec.group; }
    input.disabled = !item.enabled;
    input.checked = spec.checked;
    input.indeterminate = spec.mixed;
    input.onclick = e => {
      // 原生預設先切換勾選狀態，交付前恢復本輪正式值。讀回新版後才真正切換。
      e.preventDefault();
      if (inFlight || composing || oversized.size || !input.isConnected || (spec.kind === 'radio' && spec.checked)) {
        return;
      }
      if (dialog.open) { return; }
      dispatch({kind:'Choose', key:item.key, shift:e.shiftKey, desired:input.checked, stamp:spec.stamp});
    };
    label.append(input, document.createTextNode(spec.label));
    return item.row ? rowControl(item,label) : label;
  }
  const button = document.createElement('button');
  button.id = 'action-' + item.key;
  button.disabled = !item.enabled;
  button.textContent = item.label;
  if (item.tag) {
    button.classList.add('tag');
    button.setAttribute('aria-label', '移除篩選 ' + item.tag);
  }
  if (item.primary) { button.classList.add('primary'); }
  if (typeof item.selected === 'boolean') { button.setAttribute('aria-pressed', String(item.selected)); }
  if (item.swatch && /^#[0-9a-f]{6}$/.test(item.swatch)) {
    button.style.setProperty('--swatch', item.swatch);
    button.classList.add('swatch');
  }
  if (item.key >= 1000 && !item.label.includes('\n')) { button.classList.add('record'); }
  button.onclick = e => {
    if (inFlight || composing || !button.isConnected) { return; }
    if (dialog.open) { return; }
    dispatch({ kind:'Press', key:item.key, shift:e.shiftKey, stamp:item.pressStamp });
  };
  return button;
}

/** <summary>可捲動的語義表格。首要排序欄宣告方向，次要排序欄用標題文字標示優先序。</summary> */
function createTable(group) {
  const viewport = document.createElement('div');
  viewport.className = 'table-viewport';
  const table = document.createElement('table');
  table.setAttribute('aria-label', group.title);
  const heading = table.createTHead().insertRow();
  for (const item of group.items.slice(0, group.headers)) {
    const th = document.createElement('th');
    th.scope = 'col';
    if (item.sort) { th.setAttribute('aria-sort', item.sort); }
    th.append(createControl(item));
    heading.append(th);
  }
  const body = table.createTBody();
  for (const item of group.items.slice(group.headers)) {
    const row = body.insertRow();
    const th = document.createElement('th');
    th.scope = 'row';
    th.append(createControl(item));
    row.append(th);
    for (const cell of item.cells) { row.insertCell().textContent = cell; }
  }
  viewport.append(table);
  return viewport;
}

/** <summary>收合面板保留移除入口和條件外的匯出提醒，展開後顯示有效統計。</summary> */
function renderFilters(section, group) {
  const {expanded, cards, warning} = group.details;
  const [header, ...items] = group.items;
  const toggle = createControl(header);
  toggle.setAttribute('aria-expanded', String(expanded));
  toggle.setAttribute('aria-controls', 'filter-panel');
  const panel = document.createElement('div');
  panel.id = 'filter-panel';
  panel.hidden = !expanded;
  const metrics = document.createElement('dl');
  for (const item of cards) {
    const card = document.createElement('div');
    card.style.backgroundColor = item.background;
    card.style.color = item.foreground;
    for (const [type, value] of [['dt',item.label],['dd',item.value],['dd',item.trend]]) {
      const text = document.createElement(type);
      text.textContent = value;
      card.append(text);
    }
    metrics.append(card);
  }
  panel.append(metrics);
  section.append(toggle,panel);
  for (const item of items) {
    const container = item.chip ? panel : section;
    container.append(createControl(item));
  }
  if (warning) {
    const alert = document.createElement('aside');
    alert.id = 'scope-warning';
    alert.setAttribute('role','status');
    alert.style.backgroundColor = warning.background;
    alert.style.color = warning.foreground;
    const title = document.createElement('strong');
    title.textContent = warning.title;
    alert.append(title,document.createTextNode(warning.body));
    section.append(alert);
  }
}

/** <summary>每次開啟使用獨立的事件目標。同一輪樣式回覆不能重設使用者的選擇。</summary> */
function showPrompt(prompt) {
  const id = prompt.id;
  if (dialog.open && promptId === id) { return; }
  const node = dialog.cloneNode(true);
  node.removeAttribute('open');
  if (dialog.open) { dialog.close(); }
  dialog.replaceWith(node);
  dialog = node;
  promptId = id;
  byId('prompt').textContent = prompt.title;
  byId('prompt-body').textContent = prompt.message;
  byId('confirm').textContent = prompt.accept;
  const reply = accept => {
    if (node !== dialog || !node.isConnected || !node.open || id !== stableData?.prompt?.id) { return; }
    dispatch({kind:'Reply', id, accept});
  };
  byId('confirm').onclick = () => { reply(true); };
  byId('cancel').onclick = () => { reply(false); };
  node.oncancel = e => {
    e.preventDefault();
    if (!e.isComposing) { reply(false); }
  };
  node.onkeydown = e => {
    if ((e.isComposing || e.repeat) && ['Enter',' ','Escape'].includes(e.key)) { e.preventDefault(); }
  };
  node.showModal();
  byId('cancel').focus();
}

/** <summary>同一提問結束後才交接，原觸發按鈕停用或移除時改回主欄位。</summary> */
function finishPrompt(handoff) {
  const owned = dialog.contains(document.activeElement) || document.activeElement === dialog;
  const id = promptId;
  promptId = null;
  dialog.close();
  if (!owned || handoff?.id !== id) { return; }
  const target = byId('action-' + handoff.key);
  if (target?.isConnected && !target.disabled && !target.closest('[inert],[hidden]')) {
    target.focus();
  } else if (!field.disabled) {
    field.focus();
  }
}

/** <summary>只替換控制項，保留兩個編輯器的游標、組字和已安裝的事件。</summary> */
function renderSettings(page) {
  const title = name => {
    const heading = document.createElement('h2');
    heading.textContent = name;
    return heading;
  };
  const section = (group, kind) => {
    const node = document.createElement('section');
    node.className = kind;
    const header = document.createElement('header');
    header.append(title(group.title));
    const tiles = document.createElement('div');
    tiles.className = 'tiles';
    for (const item of group.items) {
      const control = createControl(item);
      if (item.choice?.kind === 'switch') {
        header.append(control);
      } else {
        tiles.append(control);
      }
    }
    node.append(header, tiles);
    return node;
  };
  const segments = group => {
    const row = document.createElement('div');
    row.setAttribute('role', 'radiogroup');
    row.setAttribute('aria-label', group.title);
    row.className = 'segments';
    row.append(title(group.title), ...group.items.map(createControl));
    return row;
  };
  document.querySelector('main').classList.add('settings');
  byId('sync').textContent = page.actions.title;
  byId('settings-actions').replaceChildren(...page.actions.items.map(createControl));
  byId('workspace-title').hidden = false;
  byId('workspace-title').textContent = page.workspace;
  document.querySelector('label[for=station]').textContent = page.search;
  station.placeholder = page.hint;
  byId('station-options').replaceChildren(title(page.stations.title), ...page.stations.items.map(createControl));
  byId('geometry').hidden = false;
  byId('geometry').replaceChildren(title(page.geometry), segments(page.radius), segments(page.spacing));
  const materials = section(page.materials, 'materials');
  const preview = document.createElement('div');
  preview.className = 'preview';
  preview.textContent = '預覽　' + page.preview;
  materials.append(preview);
  byId('groups').replaceChildren(section(page.brands, 'brands'), materials);
}

/** <summary>僅響應跨欄數的最後一次變化。模態與組字期間保留原節點，由下一次穩定投影再檢查。</summary> */
function scheduleLayout() {
  if (scheduled || stopped || !session || !stableData || stableData.needsAck ||
      stableData.compact === narrow.matches || composing || oversized.size ||
      commands.open || dialog.open || detail.open) { return; }
  scheduled = true;
  pending = pending.then(async () => {
    if (stopped || stableData.needsAck || stableData.compact === narrow.matches ||
        composing || oversized.size || commands.open || dialog.open || detail.open) { return; }
    const edit = latestEdit;
    const next = await layoutRequest({kind:'Layout', mount:stableData.pane});
    await render(next, edit);
  }).catch(failed).finally(() => {
    scheduled = false;
    scheduleLayout();
  });
}

/** <summary>拆除或保留許可遺失時不可再拆一次。由原生端的安裝期限與本頁等待共同收尾。</summary> */
async function layoutRequest(command) {
  let timer;
  try {
    return await Promise.race([send(command), new Promise((_, reject) => {
      timer = setTimeout(() => { reject(Error('layout-timeout')); }, 5000);
    })]);
  } finally { clearTimeout(timer); }
}

/** <summary>隔離劇本等候原生改變視窗尺寸。未發生實際斷點切換就不通過。</summary> */
async function waitForNarrowWindow() {
  if (narrow.matches) { return; }
  await new Promise((resolve, reject) => {
    /** <summary>只在媒體條件確實轉入窄窗時完成，並撤回逾時計時。</summary> */
    const resize = () => {
      if (narrow.matches) {
        clearTimeout(limit);
        narrow.removeEventListener('change', resize);
        resolve();
      }
    };
    const limit = setTimeout(() => {
      narrow.removeEventListener('change', resize);
      reject(Error('resize'));
    }, 1500);
    narrow.addEventListener('change', resize);
  });
}

/** <summary>單欄移至編輯與摘要之後，寬窗放回內容欄。舊節點離開文件後才交回原票。</summary> */
async function replacePane(data, edit, compact) {
  const ticket = data.tickets[1];
  const old = byId('groups');
  const permit = await layoutRequest({kind:'Replace', ticket, compact});
  if (stopped || !old.isConnected || old !== byId('groups') || permit.request !== ticket.request ||
      permit.stable !== false || BigInt(permit.successor) !== BigInt(data.pane) + 1n) { throw Error('permit'); }
  if (session.probeLayout) { byId('action-10').focus({preventScroll:true}); }
  const focused = document.activeElement;
  const focusId = focused.id;
  const scroll = old.querySelector('.table-viewport')?.scrollLeft ?? 0;
  const input = field.value;
  // 第一輪的開關仍反映正式狀態，安裝完成後才換成新模式。其他勾選應保持原樣。
  /** <summary>收集本輪不應被換色改變的選項，按文件順序核對。</summary> */
  const selection = node => {
    return Array.from(node.querySelectorAll('input:checked:not(#action-10)'), item => { return item.id; });
  };
  const checked = session.probeLayout ? selection(old) : null;
  // 跨程序回覆到達前留住原高度，避免捲動容器短暫縮小而把使用者送回頂端。
  const space = document.createElement('div');
  space.id = 'layout-space';
  space.style.height = old.getBoundingClientRect().height + 'px';
  space.setAttribute('aria-hidden', 'true');
  old.replaceWith(space);
  if (old.isConnected || byId('groups')) { throw Error('detach'); }
  const result = await layoutRequest({kind:'Unmounted', ticket, successor:permit.successor});
  const next = result.data;
  if (stopped || !result.released || result.stable !== false || !next.needsAck ||
      next.compact !== compact || next.pane !== permit.successor || next.publication !== data.publication ||
      next.environment !== data.environment || next.tickets[1].request === ticket.request ||
      next.tickets[1].targets === ticket.targets || next.tickets[1].manifest !== ticket.manifest ||
      !next.tickets[1].baseline) { throw Error('replacement'); }
  if (session.probeLayout) {
    // 在同一個實際視窗中重送剛剛撤銷的舊票，不能替新區塊表決。
    let refused = false;
    try { await send({kind:'Applied', ticket}); }
    catch (error) { refused = String(error) === 'bridge.mount'; }
    if (!refused) { throw Error('stale-pane'); }
  }
  space.remove();
  const pane = document.createElement('div');
  pane.id = 'groups';
  document.querySelector(compact ? 'main' : '.content').append(pane);
  groupSnapshot = undefined;
  await render(next, edit, () => {
    const viewport = pane.querySelector('.table-viewport');
    if (viewport) { viewport.scrollLeft = scroll; }
    if (focusId && document.activeElement === document.body) {
      byId(focusId)?.focus({preventScroll:true});
    }
    if (session.probeLayout) {
      if (old.isConnected || !pane.isConnected || compact !== narrow.matches ||
          !focusId || document.activeElement !== byId(focusId) || input !== field.value ||
          byId('action-10').checked !== next.dark ||
          (next.station !== null ? field.value !== '重排保留草稿' :
            !byId('action-3412')?.checked || !byId('action-72')?.checked ||
            pane.querySelector('th[aria-sort]')?.getAttribute('aria-sort') !== 'ascending') ||
          JSON.stringify(checked) !== JSON.stringify(selection(pane))) { throw Error('layout-state'); }
    }
  });
}

/** <summary>只更新固定屬性和值，應用內容一律當作文字。</summary> */
async function render(data, edit, replacing) {
  if (stopped) { return; }
  stableData = data;
  const root = document.documentElement;
  const names = ['paper', 'surface', 'ink', 'muted', 'edge', 'accent', 'on-accent'];
  for (const [i, name] of names.entries()) {
    if (!/^#[0-9a-f]{6}$/.test(data.colors[i])) { throw Error('color'); }
    root.style.setProperty('--' + name, data.colors[i]);
  }
  root.style.setProperty('--radius', Number(data.radius) + 'px');
  root.style.setProperty('--pad', Number(data.pad) + 'px');
  root.style.setProperty('--border-width', Number(data.borderWidth) + 'px');
  byId('station-area').hidden = data.station === null;
  station.disabled = data.station === null;
  if (data.station !== null && !oversized.has(station) && !composing && edit === latestEdit && station.value !== data.station) {
    station.value = data.station;
  }
  document.querySelector('h1').textContent = data.title;
  document.querySelector('label[for=field]').textContent = data.label;
  if (!oversized.has(field) && !composing && edit === latestEdit && field.value !== data.value) { field.value = data.value; }
  field.disabled = false;
  renderSummary(data.summary);
  protectEditors();
  const prior = document.activeElement.id;
  const priorFilter = document.activeElement.matches('.tag,#action-128');
  // 失焦驗證可能在按下與放開之間交付。清單不變時保留原控制項與其指標捕捉。
  const nextGroups = JSON.stringify(data.groups);
  if (nextGroups !== groupSnapshot) {
    if (data.station !== null) {
      renderSettings(data.groups);
    } else {
      const priorScroll = document.querySelector('.table-viewport')?.scrollLeft ?? 0;
      const sections = data.groups.map(group => {
        const section = document.createElement('section');
        if (group.items[0]?.choice?.kind === 'radio') {
          section.setAttribute('role', 'radiogroup');
          section.setAttribute('aria-label', group.title);
        }
        const title = document.createElement('h2');
        title.textContent = group.title;
        section.append(title);
        if (group.details) {
          renderFilters(section,group);
        } else if (group.headers) {
          section.append(createTable(group));
        } else {
          if (group.segmented) { section.classList.add('segments'); }
          for (const item of group.items) { section.append(createControl(item)); }
        }
        return section;
      });
      byId('groups').replaceChildren(...sections);
      const viewport = document.querySelector('.table-viewport');
      if (viewport) { viewport.scrollLeft = priorScroll; }
    }
    groupSnapshot = nextGroups;
  }
  launcher.disabled = false;
  if (!launcher.querySelector('kbd')) {
    for (const key of data.shortcut) {
      const cap = document.createElement('kbd');
      cap.textContent = key;
      launcher.querySelector('span').append(cap);
    }
  }
  if (data.record) { showDetail(data.record); return; }
  if (detail.open) { closeDetail(); }
  if (data.rowFocus) { byId('row-' + data.rowFocus)?.focus(); return; }
  if (data.commands) {
    if (!commands.open) { mountCommands(); }
    commands.project(data.commands);
    return;
  }
  if (commands.open) { closeCommands(data.prompt); }
  if (data.prompt) {
    showPrompt(data.prompt);
  } else if (dialog.open) {
    finishPrompt(data.handoff);
  } else if (data.error && !oversized.size && !composing && edit === latestEdit) { field.focus(); }
  else if (prior === 'action-58' && !byId(prior)) { field.focus(); }
  else if (priorFilter && !byId(prior)) { byId('action-120')?.focus(); }
  else if (prior.startsWith('action-')) { byId(prior)?.focus(); }
  if (data.needsAck) {
    if (replacing) { replacing(); }
    // 鎖定或遮蔽桌面可暫停動畫回呼。隔離測試直接要求網頁引擎計算兩個掛載的版面，
    // 下面仍逐項比對實際樣式，缺少掛載或樣式不符時絕不回覆成功。
    if (session.smoke && session.testOutput) {
      for (const id of ['editor', 'groups']) {
        const box = byId(id).getBoundingClientRect();
        if (box.width <= 0 || box.height <= 0) { throw Error('layout'); }
      }
    } else {
      await new Promise(resolve => { requestAnimationFrame(resolve); });
    }
    if (stopped) { return; }
    if (getComputedStyle(root).getPropertyValue('--accent').trim() !== data.colors[5]) { throw Error('theme'); }
    // 編輯器及操作區都讀取實際套用的變數。前一區確認不可解除後一區的等待。
    for (const [i, id] of ['editor', 'groups'].entries()) {
      const node = byId(id);
      const ticket = data.tickets[i];
      /** <summary>每次讀取時核對原節點、實際版面和所有凍結值。</summary> */
      function measure() {
        if (!node?.isConnected || byId(id) !== node || ticket.mount !== (i === 0 ? '1' : data.pane) ||
            stableData !== data || stopped) { throw Error('mount'); }
        const box = node.getBoundingClientRect();
        if (box.width <= 0 || box.height <= 0) { throw Error('layout'); }
        const style = getComputedStyle(node);
        for (const [j, name] of names.entries()) {
          if (style.getPropertyValue('--' + name).trim() !== data.colors[j]) { throw Error('color'); }
        }
        for (const [name, value] of [['radius', data.radius], ['pad', data.pad], ['border-width', data.borderWidth]]) {
          if (style.getPropertyValue('--' + name).trim() !== value + 'px') { throw Error('dimensions'); }
        }
      }
      const probe = session.probe && i === 1 &&
        (ticket.baseline ? (session.resumed ? 'lost' : 'delay') : !session.resumed && data.dark && 'silent');
      if (probe) { measure(); }
      const result = await confirmInstallation(ticket, measure, probe);
      if (result.stable !== (i === 1)) { throw Error('quorum'); }
      if (i === 0 && session.smoke && !session.probe && !session.resumed && data.dark && !ticket.baseline) {
        // 中途真實重載。新頁只重試切換外觀，不再執行保存和匯出。
        location.reload();
        return;
      }
      if (i === 0 && !replacing) {
        if (session.probeLayout && session.resumed && data.dark && data.pane === '2') {
          await waitForNarrowWindow();
        }
        if (narrow.matches !== data.compact) {
          await replacePane(data, edit, narrow.matches);
          return;
        }
      }
      if (result.stable) {
        if (result.data.needsAck || result.data.publication !== data.publication ||
            result.data.environment !== data.environment) { throw Error('revision'); }
        await render(result.data, edit);
      }
    }
  }
  scheduleLayout();
}

/** <summary>失敗時停止本頁交付，避免自動重送寫檔動作。</summary> */
function failed() {
  if (stopped) { return; }
  stopped = true;
  waiting?.cancel();
  session = null;
  stableData = null;
  launcher.disabled = true;
  if (detail.open) { closeDetail(); }
  if (commands.open) { commands.close(); }
  field.disabled = true;
  station.disabled = true;
  oversized.clear();
  byId('summary').hidden = true;
  byId('layout-space')?.remove();
  byId('geometry').hidden = true;
  byId('sync').textContent = '同步中斷';
  for (const id of ['groups', 'settings-actions', 'station-options', 'geometry', 'page-size']) {
    byId(id)?.replaceChildren();
  }
  if (dialog.open) { dialog.close(); }
  const reload = document.createElement('button');
  reload.type = 'button';
  reload.id = 'reload';
  reload.className = 'primary';
  reload.textContent = '重新載入';
  reload.onclick = () => { location.reload(); };
  byId('status').replaceChildren('頁面未完成同步，已暫停操作。', reload);
  reload.focus();
}

/** <summary>合成期間保留原生編輯器，只有正式確認才送出草稿。</summary> */
function dispatch(command) {
  if (!session || composing || commands.open || (detail.open && command.kind !== 'Row') || (dialog.open && command.kind !== 'Reply')) { return; }
  const action = command.kind === 'PageSize' || command.kind === 'Row' || command.kind === 'QuickOpen' || command.kind === 'Press' || command.kind === 'Choose' || command.kind === 'Reply';
  // 確認與按鈕在回覆前只接受一次。文字編輯仍可依序排隊。
  if (action && (inFlight || oversized.size)) { return; }
  if (action) { inFlight = true; }
  if (command.kind === 'Edit' || command.kind === 'StationEdit') { latestEdit++; }
  const edit = latestEdit;
  pending = pending.then(async () => {
    if (!session) { return; }
    if (command.kind === 'CheckName') {
      const {request} = await send(command);
      if (request) { await render(await send({kind:'CompleteName', request}), edit); }
      return;
    }
    await render(await send(command), edit);
  }).catch(failed).finally(() => { if (action) { inFlight = false; } });
}
for (const [input, kind] of [[field, 'Edit'], [station, 'StationEdit']]) {
  input.addEventListener('compositionstart', () => { composing = true; });
  input.addEventListener('compositionend', () => { composing = false; publishEdit(input, kind); });
  input.addEventListener('keydown', e => {
    if (!oversized.has(input) || composing || e.isComposing || e.key !== 'Escape') { return; }
    e.preventDefault();
    e.stopImmediatePropagation();
    oversized.delete(input);
    input.value = input === field ? stableData.value : stableData.station;
    protectEditors();
  });
  input.oninput = e => { if (!e.isComposing) { publishEdit(input, kind); } };
}
// 失焦檢查與按鈕動作使用相同序列，必須先完成驗證才會儲存。
field.onchange = () => {
  if (stableData?.station !== null && !oversized.size) { dispatch({kind:'CheckName'}); }
};
station.onkeydown = e => {
  if (composing || e.isComposing || oversized.size || !station.value || inFlight) { return; }
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    dispatch({kind:'StationStep', forward:e.key === 'ArrowDown'});
  } else if (e.key === 'Enter') {
    dispatch({kind:'StationConfirm'});
  } else if (e.key === 'Escape') {
    station.value = '';
    dispatch({kind:'StationEdit', value:''});
  } else { return; }
  e.preventDefault();
};
/** <summary>測試在真實網頁重開之後觸發已移除的節點和已排隊的回呼，不得消耗序號或改動焦點。</summary> */
async function checkOldPrompt(old) {
  const before = sequence;
  const current = dialog;
  old.querySelector('#confirm').click();
  old.querySelector('#confirm').onclick();
  old.dispatchEvent(new Event('cancel', {cancelable:true}));
  await pending;
  if (old.isConnected || sequence !== before || !current.open || current !== dialog ||
      document.activeElement !== byId('cancel')) { throw Error('old-dialog'); }
}
window.addEventListener('pagehide', () => {
  narrow.removeEventListener('change', scheduleLayout);
  stopped = true;
  clearTimeout(handshakeTimer);
  waiting?.cancel();
  session = null;
}, {once:true});
narrow.addEventListener('change', scheduleLayout);
pending = handshake()
  .then(async initial => {
    if (stopped) { return; }
    session = initial;
    await render(initial.data, 0);
    if (session.smoke) {
      // 初次同步已完成，後續模擬點擊走與使用者相同的事件序列。
      pending = Promise.resolve();
      if (byId('action-10').getAttribute('role') !== 'switch' || byId('action-10').checked) { throw Error('switch'); }
      if (session.resumed) {
        if (initial.data.station !== null) {
          const {request} = await send({kind:'CheckName'});
          if (!request || !session.staleCheck || request === session.staleCheck) { throw Error('validation'); }
          let rejected = false;
          try {
            await send({kind:'CompleteName', request:session.staleCheck});
          } catch (error) {
            rejected = String(error) === 'bridge.validation';
          }
          if (!rejected) { throw Error('stale'); }
          await render(await send({kind:'CompleteName', request}), 0);
          if (session.probeLayout) {
            field.value = '重排保留草稿';
            field.dispatchEvent(new Event('input'));
            await pending;
            if (stableData.value !== field.value) { throw Error('layout-edit'); }
          }
        }
        byId('action-10').click();
        return;
      }
      if (initial.data.station !== null) {
        // 在真實網頁引擎核對新版分區、選項數量、固定操作與預覽內容。
        if (document.querySelectorAll('.brands .swatch').length !== 18 ||
            document.querySelectorAll('.materials button').length !== 12 ||
            document.querySelectorAll('#geometry [role=radiogroup]').length !== 2 ||
            ['.brands', '.materials', '#station-options'].some(zone =>
              document.querySelectorAll(zone + ' button[aria-pressed=true]').length !== 1) ||
            !byId('settings-actions').contains(byId('action-41')) ||
            !byId('editor').contains(byId('action-108')) ||
            !document.querySelector('.preview').textContent.includes(initial.data.groups.preview)) {
          throw Error('settings-layout');
        }
        const sections = ['groups', 'settings-actions', 'station-options', 'geometry'].map(byId);
        const prePaste = sequence;
        const paste = '海'.repeat(1366);
        field.value = paste;
        field.dispatchEvent(new Event('input'));
        if (!sections.every(node => node.inert) || field.value !== paste || sequence !== prePaste) { throw Error('oversize'); }
        field.dispatchEvent(new KeyboardEvent('keydown', {key:'Escape'}));
        if (field.value !== initial.data.value || sections.some(node => node.inert)) { throw Error('recovery'); }
        await render(await send({kind:'Edit', value:'海'.repeat(86)}), 0);
        if (field.value.length !== 86 || !byId('action-41').disabled) { throw Error('capacity'); }
        await render(await send({kind:'Edit', value:initial.data.value}), 0);
        await render(await send({kind:'StationEdit', value:'北站'}), 0);
        if (!byId('action-104').disabled || !byId('action-41').disabled) { throw Error('station'); }
        for (let i = 0; i < 2; ++i) {
          await render(await send({kind:'StationStep', forward:true}), 0);
        }
        const selected = await send({kind:'StationConfirm'});
        await render(selected, 0);
        if (selected.stationId !== 8 || station.value || byId('action-41').disabled) { throw Error('station'); }
      }
      if (session.testOutput) {
        const press = async key => {
          const control = byId('action-' + key);
          if (!control || control.disabled) { throw Error('disabled'); }
          control.click();
          await pending;
          if (!session) { throw Error('delivery'); }
        };
        if (initial.data.station !== null) {
          await checkCommands(true);
          await press(60);
          await press(63);
          if (!byId('action-60').checked || !byId('action-63').checked ||
              byId('action-61').checked || byId('action-64').checked) { throw Error('radio'); }
          await press(41);
          if (!byId('action-41').disabled) { throw Error('save'); }
          const saved = field.value;
          field.value = '保留這份草稿';
          field.dispatchEvent(new Event('input'));
          await pending;
          await press(40);
          const first = dialog;
          if (!first.open || document.activeElement !== byId('cancel')) { throw Error('initial-focus'); }
          first.dispatchEvent(new Event('cancel',{cancelable:true}));
          await pending;
          if (first.open || field.value !== '保留這份草稿' || document.activeElement !== byId('action-40')) {
            throw Error('cancel-focus');
          }
          await press(40);
          await checkOldPrompt(first);
          byId('confirm').click();
          await pending;
          if (dialog.open || field.value !== saved || document.activeElement !== field || !byId('action-40').disabled) {
            throw Error('discard-focus');
          }
        } else {
          await checkDetails(press);
          if (!byId('action-3414').disabled || byId('action-53').checked) { throw Error('disabled'); }
          await press(3418);
          if (!byId('action-53').indeterminate) { throw Error('mixed'); }
          await press(53);
          if (!byId('action-53').checked || byId('action-53').indeterminate) { throw Error('all'); }
          const bar = document.querySelector('#summary progress');
          if (bar.hidden || bar.value !== 100 || byId('count').textContent !== '可匯出 5 筆') { throw Error('summary'); }
          field.value = '沒有這筆印件';
          field.dispatchEvent(new Event('input'));
          await pending;
          if (!bar.hidden || byId('no-data').hidden || !byId('page-count').textContent.includes('頁外 5 筆')) { throw Error('empty'); }
          await press(58);
          if (field.value || bar.hidden || bar.value !== 100 || !byId('no-data').hidden || !byId('action-53').checked) { throw Error('reset'); }
          for (const key of [55,3412,57]) { await press(key); }
          if (!dialog.open || !dialog.querySelector('p').textContent.includes('頁外 5 筆')) { throw Error('export'); }
          const first = dialog;
          if (document.activeElement !== byId('cancel')) { throw Error('export-initial'); }
          byId('confirm').click();
          byId('confirm').click();
          await pending;
          if (dialog.open || document.activeElement !== byId('action-57')) { throw Error('export-focus'); }
          await checkCommands(false);
          if (!byId('action-71').checked || document.querySelector('table')) { throw Error('cards'); }
          for (const key of [72,104,81,101]) { await press(key); }
          const ids = Array.from(document.querySelectorAll('tbody input'), input => { return input.id.slice(7); });
          if (ids.join() !== '3405,3408,3412,3414,3417,3407' || !byId('action-3414').disabled) { throw Error('order'); }
          for (const key of [93,82,59]) { await press(key); }
          await checkPageSize();
          const grid = document.querySelector('table');
          if (!byId('action-72').checked || !grid || grid.getBoundingClientRect().width <= 0 ||
              grid.tHead.rows[0].cells.length !== 3 || grid.tBodies[0].rows.length !== 3 ||
              grid.tHead.rows[0].cells[1].getAttribute('aria-sort') !== 'ascending' ||
              grid.tBodies[0].rows[0].cells[1].textContent !== '南區' ||
              grid.tBodies[0].rows[0].cells[2].textContent !== '南境旅行手冊' ||
              !byId('action-3412').checked) { throw Error('table'); }
          await press(120);
          if (byId('action-120').getAttribute('aria-expanded') !== 'true' || byId('filter-panel').hidden ||
              document.querySelectorAll('.chip').length !== 5) { throw Error('panel'); }
          for (const key of [121,123]) { await press(key); }
          const stats = Array.from(document.querySelectorAll('#filter-panel dd:first-of-type'), n => { return n.textContent; });
          if (stats.join() !== '10 筆,9 筆,4 筆' || !byId('action-121').checked || !byId('action-123').checked) { throw Error('stats'); }
          await press(125);
          if (!byId('action-3414').disabled || document.querySelectorAll('tbody tr').length !== 1) { throw Error('intersection'); }
          await press(120);
          if (!byId('filter-panel').hidden || byId('action-121') || document.querySelectorAll('.tag').length !== 3) { throw Error('collapse'); }
          byId('action-131').focus();
          await press(131);
          if (byId('no-data').hidden || !byId('scope-warning').textContent.includes('6 筆') ||
              document.activeElement !== byId('action-120')) { throw Error('remove'); }
          await press(57);
          const message = dialog.querySelector('p').textContent;
          if (!dialog.open || !message.includes('隱藏 6 筆') ||
              ![2418,2417,2416,2415,2413,2412].every(id => { return message.includes('#' + id); })) { throw Error('hidden'); }
          await checkOldPrompt(first);
          byId('cancel').click();
          await pending;
          if (dialog.open || document.activeElement !== byId('action-57')) { throw Error('hidden-focus'); }
          await press(128);
          if (dialog.open || byId('scope-warning') || !byId('action-3412').checked || byId('action-128')) { throw Error('restore'); }
        }
      }
      if (initial.data.station !== null) {
        const {request} = await send({kind:'CheckName'});
        if (!request) { throw Error('validation'); }
      }
      byId('action-10').click();
      byId('action-10').click();
    }
  }).catch(failed);
