import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ErrorBoundary } from "../ErrorBoundary.tsx";
import { Preview } from "./Preview.tsx";
import "virtual:tokens.css";
import "../styles/base.css";
import "../styles/components.css";
import "../styles/screens.css";
import "./preview.css";

const root = document.getElementById("root");
if (!root) throw new Error("preview.html에 #root가 없다");
createRoot(root).render(<StrictMode><ErrorBoundary><Preview /></ErrorBoundary></StrictMode>);
