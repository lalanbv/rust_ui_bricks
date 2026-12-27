"use strict";
const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d", {willReadFrequently:true});
const invoke = window.__TAURI__.core.invoke;
let reply = null;
canvas.onpointermove = e => { reply = {kind:"Move", x:e.clientX, y:e.clientY}; };
canvas.onpointerdown = canvas.onpointerup = e => {
    reply = {kind:"Button", x:e.clientX, y:e.clientY, down:e.type==="pointerdown"};
};
canvas.onwheel = e => { reply = {kind:"Wheel", delta:-e.deltaY}; };
canvas.oninput = e => { reply = {kind:"Text", value:e.data}; };

/// <summary>經過實際畫布的事件處理函式，不直接回傳預期動作。</summary>
function deliver(e) {
    reply = null;
    if (e.kind==="Wheel") {
        canvas.dispatchEvent(new WheelEvent("wheel", {deltaY:-e.delta}));
    } else if (e.kind==="Text") {
        canvas.dispatchEvent(new InputEvent("input", {data:e.value}));
    } else {
        const type = e.kind==="Move" ? "pointermove" : (e.down ? "pointerdown" : "pointerup");
        canvas.dispatchEvent(new PointerEvent(type, {clientX:e.x, clientY:e.y, pointerType:"mouse"}));
    }
    if (!reply) { throw new Error("遺失畫布事件"); }
    return reply;
}

/// <summary>繪製並逐點讀回 Rust 畫布，每次確認後才經由本機命令請求下一幀。</summary>
async function run() {
    await invoke("begin");
    let event = null;
    for (;;) {
        const bytes = await invoke("send", {event, failure:null});
        if (!bytes.byteLength) { return; }
        if (bytes.byteLength===canvas.width*canvas.height*4) {
            const data = new Uint8ClampedArray(bytes);
            context.putImageData(new ImageData(data,canvas.width,canvas.height),0,0);
            // 視窗被遮擋時 WebKit 可暫停刷新。同步讀回已完成的繪製，無須等候螢幕合成。
            const pixels = context.getImageData(0,0,canvas.width,canvas.height).data;
            for (let i=0; i<data.length; i++) {
                if (pixels[i]!==data[i]) { throw new Error("畫布讀回不符 "+i); }
            }
            event = null;
        } else {
            event = deliver(JSON.parse(new TextDecoder().decode(bytes)));
        }
    }
}
run().catch(e => invoke("send", {event:null, failure:String(e)}));
