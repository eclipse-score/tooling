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
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { externalIdentityHash, obsoleteCaches } from './cache_cleanup.mjs';

function cache(id, key, ref = 'refs/heads/main') {
  const timestamp = `2026-12-02T12:${String(id).padStart(2, '0')}:00Z`;
  return { id, key, ref, created_at: timestamp, last_accessed_at: timestamp };
}

test('cleanup retains the newest generation of each owned family, including failed-job fallbacks', () => {
  const disk = 'setup-bazel-cache/linux-x64/disk/key-docs/generation-';
  const cargo = 'setup-bazel-cache/linux-x64/cargo/generation-';
  const nested = 'setup-bazel-cache/linux-x64/workspace-abc/external-manifest/generation-';
  const caches = [
    cache(3, `${disk}3`), cache(1, `${disk}1`), cache(2, `${cargo}2`),
    cache(4, `${nested}4`), cache(5, `${nested}5`),
    cache(6, `${disk}6`, 'refs/pull/586/merge'),
    cache(7, 'another-action/generation-7'),
    cache(8, 'setup-bazel-cache/linux-x64/bazelisk/version-8.8.2'),
    cache(9, 'tl4-Linux-seooc_example/generation-9'),
    cache(10, 'setup-bazel-cache/linux-x64/repository-keyed/key-lint/generation-10'),
    cache(11, 'setup-bazel-cache/linux-x64/repository-keyed/key-lint/generation-11'),
  ];
  assert.deepEqual(obsoleteCaches(caches, new Set(), false).map((entry) => entry.id), [1, 4, 10]);
});

test('external cleanup preserves all active workspace identities and runs only after full success', () => {
  const prefix = 'setup-bazel-cache/linux-x64/external/llvm/content-';
  const caches = [
    cache(1, `${prefix}1111111111111111`),
    cache(2, `${prefix}2222222222222222`),
    cache(3, `${prefix}3333333333333333`),
    cache(4, `${prefix}3333333333333333`, 'refs/pull/586/merge'),
    { ...cache(5, `${prefix}4444444444444444`), last_accessed_at: '2026-12-03T13:01:00Z' },
  ];
  const hashes = new Set(['1111111111111111', '2222222222222222']);
  assert.deepEqual(obsoleteCaches(caches, hashes, false), []);
  assert.deepEqual(obsoleteCaches(caches, hashes, true, Date.parse('2026-12-03T13:00:00Z')).map((entry) => entry.id), [3]);
});

test('external identity uses the module without a lockfile, then tracks the lockfile instead', (t) => {
  const workspace = mkdtempSync(path.join(os.tmpdir(), 'cache-identity-test-'));
  t.after(() => rmSync(workspace, { recursive: true }));
  writeFileSync(path.join(workspace, '.bazelversion'), '8.8.2\n');
  writeFileSync(path.join(workspace, 'MODULE.bazel'), 'module(name = "one")\n');
  const moduleHash = externalIdentityHash(workspace);
  writeFileSync(path.join(workspace, 'MODULE.bazel'), 'module(name = "two")\n');
  const updatedModuleHash = externalIdentityHash(workspace);
  assert.notEqual(updatedModuleHash, moduleHash);
  writeFileSync(path.join(workspace, 'MODULE.bazel.lock'), '{"version":1}\n');
  const lockHash = externalIdentityHash(workspace);
  assert.notEqual(lockHash, updatedModuleHash);
  writeFileSync(path.join(workspace, 'MODULE.bazel'), 'module(name = "three")\n');
  assert.equal(externalIdentityHash(workspace), lockHash);
  writeFileSync(path.join(workspace, 'MODULE.bazel.lock'), '{"version":2}\n');
  assert.notEqual(externalIdentityHash(workspace), lockHash);
});
