const fs = require('node:fs/promises');
const path = require('node:path');

// Transport is per record even though compilation is per owner. Continue after
// an individual upload fails so unrelated packages keep their artifacts.
//
// Artifact names are immutable within a run, so every upload is recorded in a
// local ledger (`publication-ledger.json` in `out`) before anything it covers
// is deleted, and nothing the ledger already holds is uploaded again. A process
// lost between a remote upload and its ledger write is an infrastructure
// failure: the retry fails on the existing name rather than overwriting it.
const LEDGER = 'publication-ledger.json';

async function readJson(file) {
  return JSON.parse(await fs.readFile(file, 'utf8'));
}

async function loadLedger(out) {
  try {
    const ledger = await readJson(path.join(out, LEDGER));
    return {records: ledger.records || {}, owner_measurement: ledger.owner_measurement === true};
  } catch (error) {
    if (error.code === 'ENOENT') return {records: {}, owner_measurement: false};
    throw error;
  }
}

// Temporary file plus rename in the same directory, so a reader sees either the
// previous ledger or the new one, never a torn write.
async function saveLedger(out, ledger) {
  const file = path.join(out, LEDGER);
  const temporary = `${file}.${process.pid}.tmp`;
  await fs.writeFile(temporary, JSON.stringify(ledger));
  await fs.rename(temporary, file);
}

async function mark(out, ledger, artifact, field) {
  ledger.records[artifact] = {...ledger.records[artifact], [field]: true};
  await saveLedger(out, ledger);
}

// Copied into `out/tools` once per entry point: every archive carries the
// verifier its consumer checks it with. A copy failure fails each successful
// record at the upload stage rather than the owner as a whole.
async function stageVerifier(out, verifier) {
  const tools = path.join(out, 'tools');
  await fs.mkdir(tools, {recursive: true});
  const tool = path.join(tools, path.basename(verifier));
  try { await fs.copyFile(verifier, tool); return {tool}; }
  catch (error) { return {tool, error}; }
}

function inside(root, target) {
  const relative = path.relative(root, target);
  return relative !== '' && !path.isAbsolute(relative) && relative.split(path.sep)[0] !== '..';
}

// Removes an uploaded payload only when it is what the producer wrote inside
// `out`: never a symlink, and never a path that resolves outside `out` through
// one of its parents. A missing path is already released.
async function removeOwned(out, target, kind) {
  if (!inside(out, target)) throw new Error(`refusing to delete ${target}: outside ${out}`);
  let stat;
  try { stat = await fs.lstat(target); }
  catch (error) { if (error.code === 'ENOENT') return; throw error; }
  if (stat.isSymbolicLink()) throw new Error(`refusing to delete ${target}: a symbolic link`);
  if (!inside(await fs.realpath(out), await fs.realpath(target))) {
    throw new Error(`refusing to delete ${target}: resolves outside ${out}`);
  }
  if (kind === 'directory' && stat.isDirectory()) await fs.rm(target, {recursive: true});
  else if (kind === 'file' && stat.isFile()) await fs.unlink(target);
  else throw new Error(`refusing to delete ${target}: not a ${kind}`);
}

function statusDir(out, {package: pkg, key}, producer) {
  return path.join(out, `build-status-${pkg}-${producer}-${key}`);
}

const STATUS_MEMBER = 'build-status.json';
// `ci_build_classification` version 1, `ci-build-archive.rs::BuildClassification`.
const CLASSIFICATION_MEMBER = 'build-classification.json';
const CLASSIFICATION_KIND = 'ci_build_classification';
const DIAGNOSTIC_MAX_BYTES = 4096;
const DIAGNOSTIC_MAX_LINES = 20;
const TRUNCATION_MARK = '[truncated]';

// `ci-build-archive.rs::sanitize_diagnostic`: terminal sequences and control
// characters other than newline and tab removed, line endings normalized, and
// at most 20 lines and 4096 bytes, never splitting a character; a cut excerpt
// ends with a truncation line whose room is taken from the bounds. Null when
// nothing printable remains.
function sanitizeDiagnostic(text) {
  const clean = String(text)
    .replace(/\x1b[\]P_^X][\s\S]*?(?:\x07|\x1b\\|$)/g, '')
    .replace(/\x1b\[[\x20-\x3f]*[\x40-\x7e]?/g, '')
    .replace(/\x1b[\s\S]?/g, '')
    .replace(/\r\n?/g, '\n')
    .replace(/[\x00-\x08\x0b-\x1f\x7f-\x9f]/g, '')
    .trimEnd()
    .replace(/^\n+/, '');
  if (clean.trim() === '') return null;
  const lines = clean.split('\n');
  if (Buffer.byteLength(clean) <= DIAGNOSTIC_MAX_BYTES && lines.length <= DIAGNOSTIC_MAX_LINES) return clean;
  const budget = DIAGNOSTIC_MAX_BYTES - Buffer.byteLength(TRUNCATION_MARK) - 1;
  let kept = '';
  for (const line of lines.slice(0, DIAGNOSTIC_MAX_LINES - 1)) {
    const separator = kept === '' ? '' : '\n';
    if (Buffer.byteLength(kept + separator + line) <= budget) { kept += separator + line; continue; }
    let cut = '';
    for (const character of line) {
      if (Buffer.byteLength(kept + separator + cut + character) > budget) break;
      cut += character;
    }
    if (cut !== '') kept += separator + cut;
    break;
  }
  kept = kept.trimEnd();
  return kept === '' ? TRUNCATION_MARK : `${kept}\n${TRUNCATION_MARK}`;
}

// The classification of a record the workflow, not the producer, accounts
// for: a key it never reached, or an archive it could not upload. Only the
// stages the producer's own classification proves complete are listed.
function infrastructure(record, producer, {stage, failureClass, detail, completed = []}) {
  return {kind: CLASSIFICATION_KIND, schema_version: 1, package: record.package, key: record.key, producer,
    artifact: record.artifact, outcome: 'infrastructure', stage, completed_stages: completed, archive: null,
    diagnostic: {failure_class: failureClass, compiler_code: null, text: sanitizeDiagnostic(detail)}};
}

async function readOptional(file) {
  try { return await readJson(file); }
  catch (error) { if (error.code === 'ENOENT') return undefined; throw error; }
}

// Publish one record: its archive (when the producer succeeded) and then its
// status with its classification (`build-classification.json`) beside it.
// `jobStatus` is required only to synthesize the status and classification of
// a record the producer never reached; without it such a record is left
// outstanding. A published archive adds `upload` to the classification's
// completed stages; an archive that cannot be uploaded turns a built record
// into an `upload` infrastructure failure, in the status and the
// classification alike. A producer classification that is absent is not
// invented: the status travels alone, and a reader treats the build as
// unclassified.
//
// `bind(name, dir, members)`, given only on a scoped `main` run, writes the
// status's `binding.json` into `dir` before each upload attempt: the status
// name carries no attempt, so the binding is what lets a rerun attempt tell a
// retained build job's status from a stale one. A binding failure fails the
// status upload, never the archive.
//
// Returns false when the record failed or anything it needed could not be
// published. The published status, once written, is what a later call retries:
// a status upload never causes an archive to be uploaded again.
async function publishRecord({record, producer, out, upload, ledger, verifierCopy, jobStatus, queueSeconds, bind}) {
  const {artifact, key, package: pkg, consumers} = record;
  const entry = ledger.records[artifact] || {};
  const dir = statusDir(out, record, producer);
  const file = path.join(dir, STATUS_MEMBER);
  const classificationFile = path.join(dir, CLASSIFICATION_MEMBER);
  if (entry.status) {
    try { return (await readJson(file)).result === 'success'; } catch { return false; }
  }
  let status;
  try { status = await readJson(file); }
  catch {
    let classification;
    try {
      status = await readJson(path.join(out, `${artifact}.status.json`));
      try { classification = await readOptional(path.join(out, `${artifact}.classification.json`)); }
      catch (error) { process.stderr.write(`${artifact}: unreadable classification: ${error}\n`); }
    } catch {
      if (jobStatus === undefined) return false;
      status = {schema_version: 1, key, package: pkg, producer, artifact, consumers,
        result: jobStatus === 'cancelled' ? 'cancelled' : 'failure', stage: 'produce',
        detail: `owner concluded ${jobStatus} before writing a status`};
      classification = infrastructure(record, producer, {stage: 'preflight',
        failureClass: jobStatus === 'cancelled' ? 'cancelled' : 'build-interrupted', detail: status.detail});
    }
    const start = Date.now();
    if (status.result === 'success' && !entry.archive) {
      let manifest;
      try {
        if (verifierCopy.error) throw verifierCopy.error;
        const manifestPath = path.join(out, `${artifact}.manifest.json`);
        manifest = await readJson(manifestPath);
        // A sidecar entry is `NamedFile` in `ci-build-archive.rs`: its `FileRecord`
        // is `#[serde(flatten)]`ed, so `file` sits beside `name`, not under `record`.
        const files = [manifestPath, path.join(out, manifest.archive.file), verifierCopy.tool,
          ...manifest.sidecars.map(s => path.join(out, s.file))];
        // The record's own counts only; the owner aggregate is final only once
        // every record has run, so `finalizeOwner` publishes it separately.
        if (manifest.compiler_work) {
          const counters = path.join(out, `${artifact}.compiler-work.json`);
          await fs.writeFile(counters, JSON.stringify({record: manifest.compiler_work}));
          files.push(counters);
        }
        await upload(artifact, files, out, {retentionDays: 1, compressionLevel: 0});
        await mark(out, ledger, artifact, 'archive');
        if (classification && classification.outcome === 'built') classification.completed_stages.push('upload');
      } catch (error) {
        manifest = undefined;
        status.result = 'failure'; status.stage = 'upload'; status.detail = String(error);
        classification = infrastructure(record, producer, {stage: 'upload', failureClass: 'upload-failed',
          detail: status.detail, completed: classification ? classification.completed_stages : []});
      }
      if (manifest) {
        // Storage is the reason for publishing per record, but a payload that
        // cannot be released leaves the published record intact.
        for (const [target, kind] of [[path.join(out, manifest.archive.file), 'file'],
          [path.join(out, `${artifact}-sidecars`), 'directory']]) {
          try { await removeOwned(out, target, kind); }
          catch (error) { process.stderr.write(`${error}\n`); }
        }
      }
    }
    // Whole seconds, like every other `*_seconds` field: the rollup reads
    // `ProducerStageSeconds` as integers and refused `1.472` for every area on
    // run 35412170320.
    status.stage_seconds = {upload_seconds: Math.round((Date.now() - start) / 1000)};
    if (Number.isFinite(queueSeconds)) status.stage_seconds.queue_seconds = queueSeconds;
    await fs.mkdir(dir, {recursive: true});
    if (classification) await fs.writeFile(classificationFile, JSON.stringify(classification));
    await fs.writeFile(file, JSON.stringify(status));
  }
  let ok = status.result === 'success';
  try {
    // A binding lists every JSON member of its artifact.
    const members = [STATUS_MEMBER];
    if (await readOptional(classificationFile) !== undefined) members.push(CLASSIFICATION_MEMBER);
    const files = members.map(member => path.join(dir, member));
    if (bind) {
      await bind(path.basename(dir), dir, members);
      files.push(path.join(dir, 'binding.json'));
    }
    await upload(path.basename(dir), files, dir, {retentionDays: 3});
    await mark(out, ledger, artifact, 'status');
  } catch (error) { ok = false; process.stderr.write(`${error}\n`); }
  return ok;
}

// The owner's compiler-work aggregate, from every retained manifest and the
// coordinator's `owner-timing.json`. Undefined when no record was measured.
async function ownerMeasurement(records, producer, out) {
  const owner = {producer, requested_records: records.length, measured_records: 0,
    compiler_invocations: 0, compiler_ms: 0};
  for (const record of records) {
    try {
      const manifest = await readJson(path.join(out, `${record.artifact}.manifest.json`));
      if (manifest.compiler_work) {
        owner.measured_records++;
        owner.compiler_invocations += manifest.compiler_work.compiler_invocations || 0;
        owner.compiler_ms += manifest.compiler_work.compiler_ms || 0;
      }
    } catch { /* Failed records have statuses but may have no manifest. */ }
  }
  if (owner.measured_records === 0) return undefined;
  try { Object.assign(owner, await readJson(path.join(out, 'owner-timing.json'))); }
  catch { /* A lost owner leaves no timing observation. */ }
  return owner;
}

// Publish whatever the owner has not: records never reached get a synthesized
// status, outstanding archives and statuses are uploaded, and the owner
// measurement artifact is published once. Safe to run after a complete
// coordinator, and more than once.
async function finalizeOwner({plan, producer, out, verifier, upload, jobStatus, queueSeconds, bind}) {
  const records = plan.builds.filter(r => r.producer === producer);
  await fs.mkdir(out, {recursive: true});
  const ledger = await loadLedger(out);
  const verifierCopy = await stageVerifier(out, verifier);
  let ok = true;
  for (const record of records) {
    if (!await publishRecord({record, producer, out, upload, ledger, verifierCopy, jobStatus, queueSeconds, bind})) ok = false;
  }
  const owner = await ownerMeasurement(records, producer, out);
  if (owner && !ledger.owner_measurement) {
    try {
      const file = path.join(out, 'owner-compiler-work.json');
      await fs.writeFile(file, JSON.stringify(owner));
      await upload(`compiler-work-owner-${producer}`, [file], out, {retentionDays: 1, compressionLevel: 0});
      ledger.owner_measurement = true;
      await saveLedger(out, ledger);
    } catch (error) { ok = false; process.stderr.write(`${error}\n`); }
  }
  return ok;
}

module.exports = {publish: finalizeOwner, finalizeOwner, publishRecord, loadLedger, stageVerifier, sanitizeDiagnostic,
  LEDGER, CLASSIFICATION_MEMBER};
