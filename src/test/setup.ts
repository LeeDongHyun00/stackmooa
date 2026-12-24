import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach } from "vitest";
import { fillDom } from "./dom.ts";
import { setMedia } from "./media.ts";

fillDom();

beforeEach(() => {
  setMedia({ dark: false, still: true });
  localStorage.clear();
});

afterEach(async () => {
  cleanup();
  // 듣기를 그만두는 일은 한 박자 뒤에 끝난다. 그 전에 가짜 Rust를 치우면 부를 곳이 없다.
  await new Promise((done) => { setTimeout(done); });
  clearMocks();
});
