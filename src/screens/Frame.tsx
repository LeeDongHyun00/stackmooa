import type { ReactNode, Ref } from "react";
import { Wordmark } from "../design/Logo.tsx";
import type { Tone } from "../design/Mark.tsx";
import { hasOwnFrame } from "../ipc/window.ts";

interface FrameProps {
  /** 위쪽 전체를 물들이는 상태의 색 */
  tone: Tone;
  headline: string;
  detail: string;
  children?: ReactNode;
  aside?: ReactNode;
  /** 앱 머리의 오른쪽 */
  tools?: ReactNode;
  /** Without it the column goes down to the edge of the window. */
  shore?: ReactNode;
  mainRef?: Ref<HTMLElement>;
  /** In the middle of the head */
  way?: ReactNode;
  headlineId?: string | undefined;
}

/** 앱의 틀. 왼쪽 기둥이 말하고, 오른쪽에 물이 흐르고, 아래가 물가다. 머리를 잡고 끌면 창이 움직인다. */
export function Frame({ tone, headline, detail, children, aside, tools, shore, mainRef, way, headlineId }: FrameProps) {
  return (
    <div className="frame" data-tone={tone} data-shore={shore !== undefined}>
      <header className="appbar" data-own-frame={hasOwnFrame()} data-tauri-drag-region="deep"><Wordmark />{way}{tools}</header>
      <main className="lead" ref={mainRef} tabIndex={-1}>
        <h1 className="headline" id={headlineId}>{headline}</h1>
        <p className="headline-detail">{detail}</p>
        {children}
      </main>
      {aside}
      {shore !== undefined && <footer className="shore small soft">{shore}</footer>}
    </div>
  );
}
