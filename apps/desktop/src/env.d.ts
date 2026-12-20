/// <reference types="vite/client" />

declare global {
  const __NTE_APP_VERSION__: string;

  interface Window {
    ipc: { postMessage(message: string): void };
    __NTE_REPLY__: (response: string) => void;
    chrome?: {
      webview?: {
        addEventListener(type: "message", receive: (event: MessageEvent) => void): void;
      };
    };
  }
}

export {};
