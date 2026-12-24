// 화면의 문장. 시안, 트레이와 같은 문구 파일을 같은 규칙으로 읽는다.

import { createContext, use } from "react";
import en from "../../docs/stage1/locales/en.json";
import ko from "../../docs/stage1/locales/ko.json";
import type { Label, Message, MessageParam } from "../../docs/stage1/contracts/common.ts";
import type { Locale } from "../../docs/stage1/contracts/ipc.ts";
import { formatMessage, formatParam, type Texts } from "../../scripts/stage1/lib/format.ts";

/** 두 언어에 모두 있는 키. 없는 키를 쓰면 타입 검사에서 떨어진다. */
export type TextKey = keyof typeof ko & keyof typeof en;

export interface Speech {
  locale: Locale;
  /** 화면이 스스로 하는 말 */
  t: (key: TextKey, params?: Record<string, MessageParam>) => string;
  /** Rust가 보낸 말. 모르는 키여도 화면이 멈추지 않게 키를 그대로 보인다. */
  say: (message: Message) => string;
  /** 문장 밖에 따로 보이는 값 하나 */
  show: (param: MessageParam) => string;
  /** 돌과 묶음의 이름. 홈 밖에서는 이름을 몰라 ID를 그대로 보인다. */
  nameOf: (id: string) => string;
}

interface Named {
  id: string;
  label: Label;
}

const TEXTS: Record<Locale, Texts> = { ko, en };

function makeSpeech(locale: Locale, nameOf: (id: string) => string): Speech {
  const texts = TEXTS[locale];
  const context = { locale, texts, nodeName: nameOf };
  return {
    locale,
    t: (key, params = {}) => formatMessage({ key, params }, context),
    say: (message) => (message.key in texts ? formatMessage(message, context) : message.key),
    show: (param) => formatParam(param, context),
    nameOf,
  };
}

export const speechFor = (locale: Locale): Speech => makeSpeech(locale, (id) => id);

/** 문장 속의 노드 ID를 이 화면에 있는 돌과 묶음의 이름으로 바꾼다. */
export function withNames({ locale, say }: Speech, named: Named[]): Speech {
  const names = new Map(named.map(({ id, label }) => [id, "text" in label ? label.text : say({ key: label.key })]));
  return makeSpeech(locale, (id) => names.get(id) ?? id);
}

/** 저장된 언어를 읽기 전에 쓴다. settings.rs의 locale_from과 같은 규칙이다. */
export const guessLocale = (language: string): Locale => (language.split("-")[0]?.toLowerCase() === "ko" ? "ko" : "en");

export const SpeechContext = createContext<Speech>(speechFor("ko"));
export const useSpeech = (): Speech => use(SpeechContext);
