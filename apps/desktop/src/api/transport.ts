type FileOptions = {
  title: string;
  defaultPath?: string;
  filters: Array<{ name: string; extensions: string[] }>;
};

// A reloaded window can still receive replies from an earlier page.
let nextId = crypto.getRandomValues(new Uint32Array(1))[0];
type Callback = (ok: boolean, value: unknown) => void;
const pending = new Map<number, Callback>();

window.__NTE_REPLY__ = (data) => {
  const [id, ok, value]: [number, boolean, unknown] = JSON.parse(data);
  const callback = pending.get(id);
  if (!callback) return;
  pending.delete(id);
  callback(ok, value);
};
window.chrome?.webview?.addEventListener("message", ({ data }) => window.__NTE_REPLY__(data));

export function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const id = ++nextId;
  return new Promise((resolve, reject) => {
    const request = `${id}\n${command}\n${JSON.stringify(args)}`;
    pending.set(id, (ok, value) => ok ? resolve(value as T) : reject(value));
    window.ipc.postMessage(request);
  });
}

export function openFile(options: FileOptions) {
  return invoke<string | null>("open_file", options);
}

export function saveFile(options: FileOptions) {
  return invoke<string | null>("save_file", options);
}
