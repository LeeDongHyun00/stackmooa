import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act } from "@testing-library/react";
import { vi } from "vitest";
import main from "../../src-tauri/capabilities/main.json";
import type { AppError, AppEvents, AppStart, Commands, Settings } from "../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";

type Answers = { [Name in keyof Commands]?: (args: Commands[Name]["args"]) => Commands[Name]["result"] | Promise<Commands[Name]["result"]> };
type Asked = { name: string; args: unknown };

export const SETTINGS: Settings = { locale: "ko", theme: "system", motion: "system", autostart: true, osNotifications: true, edgeWindow: true };
export const START: AppStart = { version: "0.0.1", platform: "windows", settings: SETTINGS, open: "welcome", service: null, stillOpenNotice: false };

export const refusal = (key: string, change: Partial<AppError> = {}): AppError => ({ code: "internal", message: { key }, retryable: true, reason: null, ...change });

/** 화면이 듣기 시작한 이벤트 */
let heard = new Set<string>();

function noteListeners(): void {
  heard = new Set();
  const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (name: string, args?: { event?: string }, options?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
  const { invoke } = internals;
  internals.invoke = async (name, args, options) => {
    const reply = await invoke(name, args, options);
    if (name === "plugin:event|listen" && args?.event) heard.add(args.event);
    return reply;
  };
}

/** 진짜 Rust처럼 capabilities에 적은 창 명령만 받는다. */
const isAllowed = (name: string): boolean => main.permissions.includes(`core:window:allow-${name.slice("plugin:window|".length).replaceAll("_", "-")}`);

/** Rust 대신 답한다. 부른 명령을 차례로 적어 돌려준다. */
export function answer(answers: Answers = {}, isMaximized = () => false): Asked[] {
  const asked: Asked[] = [];
  let settings = SETTINGS;
  const usual: Answers = {
    app_start: () => START,
    update_check: () => null,
    still_open_seen: () => null,
    settings_set: ({ change }) => (settings = { ...settings, ...change }),
  };
  mockIPC((name, args) => {
    asked.push({ name, args });
    if (name.startsWith("plugin:window|") && !isAllowed(name)) throw new Error(`main.json에 권한이 없는 명령: ${name}`);
    if (name === "plugin:window|is_maximized") return isMaximized();
    if (name.startsWith("plugin:window|")) return null;
    const reply = ({ ...usual, ...answers } as Record<string, ((args: unknown) => unknown) | undefined>)[name];
    if (!reply) throw new Error(`답을 정하지 않은 명령: ${name}`);
    return reply(args);
  }, { shouldMockEvents: true });
  noteListeners();
  return asked;
}

export async function tell<Name extends keyof AppEvents>(name: Name, payload: AppEvents[Name]): Promise<void> {
  // 느린 컴퓨터에서는 화면이 그려진 뒤에야 듣기 시작한다. 그 전에 보내면 아무도 받지 못한다.
  await vi.waitFor(() => { if (!heard.has(name)) throw new Error(`아직 듣지 않는 이벤트: ${name}`); });
  await act(() => emit(name, payload));
}

interface Feed {
  /** answer에 넣는다. */
  answers: Answers;
  /** 그 서비스를 구독한 화면에 보낸다. 아직 구독하지 않았으면 기다린다. 번호를 주지 않으면 1부터 차례로 붙인다. */
  send: (serviceId: string, snapshot: HomeSnapshot, picture?: number, hasUnreadable?: boolean) => Promise<void>;
}

/** 홈을 구독한 창에 화면을 보내는 Rust. 진짜처럼 채널의 번호와 순서로 보낸다. */
export function homeFeed(): Feed {
  const channels = new Map<string, { id: number; index: number }>();
  let last = 0;
  const internals = () => (window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void } }).__TAURI_INTERNALS__;
  return {
    answers: {
      home_subscribe: ({ serviceId, updates }) => {
        channels.set(serviceId, { id: (updates as unknown as { id: number }).id, index: 0 });
        return null;
      },
    },
    send: async (serviceId, snapshot, picture = last + 1, hasUnreadable = false) => {
      last = picture;
      const { id, index } = await vi.waitFor(() => {
        const channel = channels.get(serviceId);
        if (!channel) throw new Error(`구독하지 않은 서비스: ${serviceId}`);
        return channel;
      });
      channels.set(serviceId, { id, index: index + 1 });
      act(() => internals().runCallback(id, { index, message: { picture, snapshot, hasUnreadable } }));
    },
  };
}

/** 답을 원할 때 보내려고 쓴다. */
export function later<Value>(): { promise: Promise<Value>; resolve: (value: Value) => void; reject: (error: unknown) => void } {
  return Promise.withResolvers<Value>();
}
