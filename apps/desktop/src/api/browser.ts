const connection = import.meta.hot!;
export const scenario = window.localStorage.getItem("nte.mockScenario");

type Reply = { Ok: unknown } | { Err: string };
// A session handles the tab's commands serially, one JSON line per request and reply.
const pending: Array<(reply: Reply) => void> = [];
connection.on("nte:reply", (reply: Reply) => pending.shift()?.(reply));
let failure: string | undefined;
function disconnect(message: string) {
  failure = message;
  for (const receive of pending.splice(0)) receive({ Err: message });
}
connection.on("nte:failure", disconnect);
connection.on("vite:ws:disconnect", () => disconnect("Browser backend disconnected"));

export function invokeBrowser<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (failure) return Promise.reject(new Error(failure));
  const { profile, locale, ...params } = args;
  return new Promise((resolve, reject) => {
    pending.push((reply) => {
      if ("Err" in reply) reject(new Error(reply.Err));
      else resolve(reply.Ok as T);
    });
    connection.send("nte:invoke", { scenario, profile, locale, command: { [command]: params } });
  });
}

export function pickBrowserFile(extensions: string[]): Promise<string | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = extensions.map((extension) => `.${extension}`).join(",");
    input.oncancel = () => resolve(null);
    input.onchange = () => {
      const reader = new FileReader();
      reader.onload = () => resolve((reader.result as string).split(",")[1]);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(input.files![0]);
    };
    input.click();
  });
}
