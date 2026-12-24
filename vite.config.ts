import { readFileSync } from "node:fs";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";
import { tokenCss } from "./scripts/stage1/lib/token-css.ts";

const TOKENS = new URL("./docs/stage1/design/tokens.json", import.meta.url);
const TOKENS_ID = "virtual:tokens.css";
const DEV_PORT = 1420;

/** 디자인 토큰(tokens.json)을 CSS 변수로 바꿔 넣는다. */
function designTokens(): Plugin {
  return {
    name: "design-tokens",
    resolveId: (id) => (id === TOKENS_ID ? `\0${TOKENS_ID}` : null),
    load(id) {
      if (id !== `\0${TOKENS_ID}`) return null;
      return tokenCss(JSON.parse(readFileSync(TOKENS, "utf8")));
    },
  };
}

export default defineConfig({
  plugins: [designTokens(), react()],
  clearScreen: false,
  server: { port: DEV_PORT, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // WebView2는 Chromium이고, macOS 13의 WKWebView는 Safari 16 계열이다.
  build: { target: ["chrome120", "safari16"], assetsInlineLimit: 0 },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}", "scripts/*.test.ts"],
    setupFiles: ["src/test/setup.ts"],
    restoreMocks: true,
    coverage: {
      include: ["src/**/*.{ts,tsx}"],
      exclude: ["src/test/**", "src/main.tsx", "src/preview/main.tsx"],
      thresholds: { statements: 80, branches: 80, functions: 80, lines: 80 },
    },
  },
});
