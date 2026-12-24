import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { ErrorBoundary } from "./ErrorBoundary.tsx";
import { hideWebMenu } from "./web-menu.ts";
import "virtual:tokens.css";
import "./styles/base.css";
import "./styles/components.css";
import "./styles/screens.css";

// 개발할 때는 "검사"를 쓸 수 있게 둔다.
if (!import.meta.env.DEV) addEventListener("contextmenu", hideWebMenu);

const root = document.getElementById("root");
if (!root) throw new Error("index.html에 #root가 없다");
createRoot(root).render(<StrictMode><ErrorBoundary><App /></ErrorBoundary></StrictMode>);
