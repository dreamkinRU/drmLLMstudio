import React from "react";
import { createRoot, type Root } from "react-dom/client";
import { StudioApp } from "../src/StudioApp";
import { nativeChatServices } from "../src/adapters/native-services";

let root: Root | null = null;

export function mount(element: HTMLElement): void {
  root ??= createRoot(element);
  root.render(<StudioApp services={nativeChatServices} />);
}

export function unmount(): void {
  root?.unmount();
  root = null;
}
