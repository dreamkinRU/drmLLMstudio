import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const source = new URL("./native-services.ts", import.meta.url);
const compiled = await build({
  stdin: {
    contents: await readFile(source, "utf8"),
    resolveDir: fileURLToPath(new URL("./", import.meta.url)),
    sourcefile: "native-services.ts",
    loader: "ts",
  },
  bundle: true,
  format: "esm",
  platform: "node",
  write: false,
  plugins: [{
    name: "desktop-stub",
    setup(api) {
      api.onResolve({ filter: /src\/adapters\/native-services$/ }, () => ({ path: "desktop", namespace: "stub" }));
      api.onLoad({ filter: /.*/, namespace: "stub" }, () => ({
        contents: "export const nativeChatServices={core:'owned-core',isNativeHost:()=>true,checkPortableUpdate:()=>{throw Error('stable called')}};",
        loader: "js",
      }));
    },
  }],
});
const url = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString("base64")}`;
const { nativeChatServices } = await import(url);

test("native DEV сохраняет owned services и блокирует Stable operations", async () => {
  assert.equal(nativeChatServices.core, "owned-core");
  assert.equal(nativeChatServices.isNativeHost(), true);
  assert.deepEqual(await nativeChatServices.checkPortableUpdate(), {
    status: "disabled",
    message: "DEV · Stable updater отключён",
    version: null,
  });
  await assert.rejects(nativeChatServices.listPreviewReleases(), /недоступна в изолированном DEV/);
  await assert.rejects(nativeChatServices.updatePortable(), /недоступна в изолированном DEV/);
  await assert.rejects(nativeChatServices.saveTextFile(), /недоступна в изолированном DEV/);
});
