// Test-only seam for scripts/distribution/test_npm_package.py, loaded with
// `node --require`; the published package never loads it. It replaces the
// host facts the hardened wrapper reads (os.type/arch/release), records every
// spawnSync, and answers https.request from a local directory, logging each
// call as one JSON line to NPM_SEAM_LOG. Plain http requests are refused, so a
// download that bypasses Node's https client fails the test.
const childProcess = require("child_process");
const fs = require("fs");
const http = require("http");
const https = require("https");
const os = require("os");
const path = require("path");
const { EventEmitter } = require("events");
const { PassThrough } = require("stream");

const env = process.env;
const log = (entry) => fs.appendFileSync(env.NPM_SEAM_LOG, JSON.stringify(entry) + "\n");

if (env.NPM_SEAM_OS_TYPE) os.type = () => env.NPM_SEAM_OS_TYPE;
if (env.NPM_SEAM_ARCH) os.arch = () => env.NPM_SEAM_ARCH;
if (env.NPM_SEAM_RELEASE !== undefined) os.release = () => env.NPM_SEAM_RELEASE;

const realSpawnSync = childProcess.spawnSync;
childProcess.spawnSync = (command, args, options) => {
  log({ spawn: path.basename(String(command)) });
  return realSpawnSync(command, args, options);
};

const request = (module) => (options, callback) => {
  log({ module, hostname: options.hostname, port: options.port, path: options.path, method: options.method });
  const req = new EventEmitter();
  req.end = () =>
    setImmediate(() => {
      if (module !== "https") {
        req.emit("error", new Error("the test seam refuses plain http"));
        return;
      }
      const res = new PassThrough();
      res.headers = {};
      const mode = env.NPM_SEAM_RESPONSE || "archive";
      if (mode.startsWith("status:")) {
        res.statusCode = Number(mode.slice("status:".length));
        callback(res);
        res.end();
        return;
      }
      const body = fs.readFileSync(path.join(env.NPM_SEAM_ARCHIVES, path.basename(options.path)));
      res.statusCode = 200;
      callback(res);
      if (mode === "abort") {
        res.write(body.subarray(0, body.length >> 1));
        setImmediate(() => res.destroy(new Error("connection reset by the test seam")));
      } else {
        res.end(body);
      }
    });
  return req;
};
https.request = request("https");
http.request = request("http");
