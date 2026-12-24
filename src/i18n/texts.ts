// 화면의 문장. 시안, 트레이와 같은 문구 파일을 같은 규칙으로 읽는다.

import { createContext, use } from "react";
import en from "../../docs/stage1/locales/en.json";
import ko from "../../docs/stage1/locales/ko.json";
import type { Message, MessageParam } from "../../docs/stage1/contracts/common.ts";
import type { Locale } from "../../docs/stage1/contracts/ipc.ts";
import { formatMessage, type Texts } from "../../scripts/stage1/lib/format.ts";

/** 두 언어에 모두 있는 키. 없는 키를 쓰면 타입 검사에서 떨어진다. */
export type TextKey = keyof typeof ko & keyof typeof en;

export interface Speech {
  locale: Locale;
  /** 화면이 스스로 하는 말 */
  t: (key: TextKey, params?: Record<string, MessageParam>) => string;
  /** Rust가 보낸 말. 모르는 키여도 화면이 멈추지 않게 키를 그대로 보인다. */
  say: (message: Message) => string;
}

const TEXTS: Record<Locale, Texts> = { ko, en };

export function speechFor(locale: Locale): Speech {
  const format = (message: Message): string => formatMessage(message, { locale, texts: TEXTS[locale], nodeName: (id) => id });
  return {
    locale,
    t: (key, params = {}) => format({ key, params }),
    say: (message) => (message.key in TEXTS[locale] ? format(message) : message.key),
  };
}

/** 저장된 언어를 읽기 전에 쓴다. settings.rs의 locale_from과 같은 규칙이다. */
export const guessLocale = (language: string): Locale => (language.split("-")[0]?.toLowerCase() === "ko" ? "ko" : "en");

export const SpeechContext = createContext<Speech>(speechFor("ko"));
export const useSpeech = (): Speech => use(SpeechContext);
