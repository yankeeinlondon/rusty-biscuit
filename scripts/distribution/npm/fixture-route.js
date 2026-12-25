// Dry-run route for scripts/distribution/verify_registry_install.py's
// `--mode fixture`, loaded with NODE_OPTIONS=--require; the published package
// never contains or loads it, and `--mode public` never sets it.
//
// It answers exactly one request, the hardened wrapper's https GET of
// FIXTURE_ROUTE_URL (the canonical Release archive URL), with the bytes of
// FIXTURE_ROUTE_FILE (the bundle's archive), and appends one JSON line per
// answered request to FIXTURE_ROUTE_LOG. Every other request, including npm's
// own registry reads in the same process tree, goes to Node unchanged.
const fs = require("fs");
const https = require("https");
const { EventEmitter } = require("events");
const { PassThrough } = require("stream");

const { FIXTURE_ROUTE_URL, FIXTURE_ROUTE_FILE, FIXTURE_ROUTE_LOG } = process.env;
if (!FIXTURE_ROUTE_URL || !FIXTURE_ROUTE_FILE || !FIXTURE_ROUTE_LOG) {
  throw new Error("fixture-route.js needs FIXTURE_ROUTE_URL, FIXTURE_ROUTE_FILE, and FIXTURE_ROUTE_LOG");
}
const route = new URL(FIXTURE_ROUTE_URL);
if (route.protocol !== "https:" || route.port !== "" || route.search !== "" || route.hash !== "") {
  throw new Error(`fixture-route.js routes only a plain https URL, not ${FIXTURE_ROUTE_URL}`);
}

// The wrapper calls https.request(options, callback) with these exact fields
// (dist 0.34.0's `download`); a request in any other shape is not the archive.
const isRoute = (options) =>
  options !== null &&
  typeof options === "object" &&
  !(options instanceof URL) &&
  options.hostname === route.hostname &&
  Number(options.port) === 443 &&
  options.path === route.pathname &&
  (options.method || "GET") === "GET";

const passThrough = https.request;
https.request = function (options, callback, ...rest) {
  if (!isRoute(options) || typeof callback !== "function" || rest.length !== 0) {
    return passThrough.call(this, options, callback, ...rest);
  }
  const req = new EventEmitter();
  req.end = () =>
    setImmediate(() => {
      let body;
      try {
        body = fs.readFileSync(FIXTURE_ROUTE_FILE);
      } catch (err) {
        req.emit("error", err);
        return;
      }
      fs.appendFileSync(FIXTURE_ROUTE_LOG, JSON.stringify({ url: FIXTURE_ROUTE_URL, bytes: body.length }) + "\n");
      const res = new PassThrough();
      res.statusCode = 200;
      res.headers = {};
      callback(res);
      res.end(body);
    });
  return req;
};
