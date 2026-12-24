import { afterEach, expect, test } from "vitest";
import { hideWebMenu } from "./web-menu.ts";

afterEach(() => { document.body.replaceChildren(); });

test.each([
  ["<p>글</p>", true], ["<button>버튼</button>", true], ['<input type="checkbox">', true],
  ['<input type="password">', false], ["<input>", false], ["<textarea></textarea>", false],
])("웹 페이지의 메뉴는 막고, 붙여 넣는 칸의 메뉴는 둔다: %s", (html, isHidden) => {
  document.body.innerHTML = html;
  const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
  document.body.addEventListener("contextmenu", hideWebMenu, { once: true });
  document.body.firstElementChild?.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(isHidden);
});
