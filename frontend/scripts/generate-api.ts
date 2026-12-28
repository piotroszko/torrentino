import { mkdir } from "node:fs/promises";
import { resolve } from "node:path";

const frontend = import.meta.dir.replace(/\/scripts$/, "");
const backend = resolve(frontend, "../backend");
const spec = resolve(frontend, "openapi.json");

const child = Bun.spawn(
  [
    "cargo",
    "run",
    "--quiet",
    "--manifest-path",
    resolve(backend, "Cargo.toml"),
    "-p",
    "torrentino-server",
    "--",
    "--openapi",
  ],
  {
    cwd: backend,
    stdout: "pipe",
    stderr: "inherit",
  },
);
const output = await new Response(child.stdout).text();
if ((await child.exited) !== 0) throw new Error("OpenAPI export failed");
await Bun.write(spec, output);
await mkdir(resolve(frontend, "src/api/generated"), { recursive: true });
const generator = Bun.spawn([resolve(frontend, "node_modules/.bin/openapi-ts")], {
  cwd: frontend,
  env: { ...process.env, OPENAPI_INPUT: spec, OPENAPI_OUTPUT: "src/api/generated/http" },
  stdout: "inherit",
  stderr: "inherit",
});
if ((await generator.exited) !== 0) throw new Error("TypeScript SDK generation failed");
