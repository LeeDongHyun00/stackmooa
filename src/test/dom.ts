// jsdom에 없는 것만 채운다. 진짜 움직임과 초점 가두기는 실제 앱에서 본다.

export function fillDom(): void {
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function close() {
    if (!this.open) return;
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
  // 크기를 재는 화면(React Flow)이 만든다. jsdom에는 배치가 없어 잴 것이 없으므로 부르지 않는다.
  globalThis.ResizeObserver = class {
    observe() { /* 잴 것이 없다 */ }
    unobserve() { /* 잴 것이 없다 */ }
    disconnect() { /* 잴 것이 없다 */ }
  };
  // 선에 붙은 글자의 크기를 잰다.
  (SVGElement.prototype as SVGGraphicsElement).getBBox = () => new DOMRect();
  Element.prototype.animate = () => ({ finished: Promise.resolve(), cancel: () => undefined }) as unknown as Animation;
}
