// *******************************************************************************
// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache License Version 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0
//
// SPDX-License-Identifier: Apache-2.0
// *******************************************************************************
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const builder = fileURLToPath(new URL('../../bazel/rules/rules_score/examples/build_example_docs.sh', import.meta.url));
const targets = {
  minimal: 'my_element_doc',
  some_other_library: 'other_seooc_doc',
  seooc: 'safety_software_seooc_example_doc',
  integrator: 'integrator_seooc_doc',
};

function fixture(t) {
  const root = mkdtempSync(path.join(os.tmpdir(), 'example-docs-test-'));
  t.after(() => rmSync(root, { recursive: true }));
  const bin = path.join(root, 'bin');
  mkdirSync(bin);
  for (const [example, target] of Object.entries(targets)) {
    const html = path.join(root, 'bazel-bin', target, 'html');
    mkdirSync(html, { recursive: true });
    writeFileSync(path.join(html, 'index.html'), example);
  }
  writeFileSync(path.join(bin, 'bazel'), `#!/bin/bash
set -euo pipefail
echo "$(basename "$PWD") $*" >> "$FAKE_LOG"
case "$1" in
  build) exit "\${FAKE_BUILD_STATUS:-0}" ;;
  info) echo "$FAKE_BIN" ;;
  shutdown) exit 0 ;;
  *) exit 2 ;;
esac
`, { mode: 0o755 });
  return {
    root,
    out: path.join(root, 'output'),
    log: path.join(root, 'commands.log'),
    env: { ...process.env, PATH: `${bin}${path.delimiter}${process.env.PATH}`,
      FAKE_BIN: path.join(root, 'bazel-bin'), FAKE_LOG: path.join(root, 'commands.log') },
  };
}

test('the legacy invocation stages all four example sites and shuts down every server', (t) => {
  const f = fixture(t);
  const result = spawnSync('bash', [builder, f.out], { env: f.env, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(readdirSync(f.out).sort(), Object.keys(targets).sort());
  for (const example of Object.keys(targets)) {
    assert.equal(readFileSync(path.join(f.out, example, 'index.html'), 'utf8'), example);
    assert.match(readFileSync(f.log, 'utf8'), new RegExp(`${example} shutdown`));
  }
});

test('a matrix invocation builds only its selected example', (t) => {
  const f = fixture(t);
  const result = spawnSync('bash', [builder, f.out, 'seooc'], { env: f.env, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(readdirSync(f.out), ['seooc']);
  assert.match(readFileSync(f.log, 'utf8'), /seooc build \/\/:safety_software_seooc_example_doc/);
  assert.doesNotMatch(readFileSync(f.log, 'utf8'), /minimal|integrator|some_other_library/);
});

test('an unknown example fails before staging and build failures propagate', (t) => {
  const f = fixture(t);
  const unknown = spawnSync('bash', [builder, f.out, 'unknown'], { env: f.env, encoding: 'utf8' });
  assert.equal(unknown.status, 2);
  assert.match(unknown.stderr, /unknown example/);
  assert.equal(existsSync(f.out), false);
  const failed = spawnSync('bash', [builder, f.out, 'minimal'], {
    env: { ...f.env, FAKE_BUILD_STATUS: '1' }, encoding: 'utf8',
  });
  assert.equal(failed.status, 1);
  assert.equal(existsSync(path.join(f.out, 'minimal')), false);
});
