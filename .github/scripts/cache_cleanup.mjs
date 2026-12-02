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
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export function externalIdentityHash(workspace) {
  const files = [
    '.bazelversion',
    existsSync(path.join(workspace, 'MODULE.bazel.lock')) ? 'MODULE.bazel.lock' : 'MODULE.bazel',
    'WORKSPACE',
    'WORKSPACE.bazel',
    'WORKSPACE.bzlmod',
  ];
  const hash = createHash('sha256');
  let matched = false;
  for (const file of files) {
    const filename = path.join(workspace, file);
    if (!existsSync(filename)) continue;
    // setup-bazel-cache hashes the concatenated file digests, not their names.
    hash.update(createHash('sha256').update(readFileSync(filename)).digest());
    matched = true;
  }
  if (!matched) throw new Error(`No external-cache identity files in ${workspace}`);
  return hash.digest('hex').slice(0, 16);
}

export function obsoleteCaches(caches, identityHashes, cleanExternal, inactiveBefore = Date.now() - 24 * 60 * 60 * 1000) {
  const generations = new Map();
  const obsolete = [];
  for (const cache of caches) {
    if (cache.ref !== 'refs/heads/main') continue;
    const generation = /^(setup-bazel-cache\/linux-[^/]+\/.*|tl4-Linux-[^/]+)\/generation-\d+$/.test(cache.key);
    if (generation) {
      const family = cache.key.replace(/\d+$/, '');
      const previous = generations.get(family);
      if (!previous) {
        generations.set(family, cache);
      } else if (Date.parse(cache.created_at) > Date.parse(previous.created_at) ||
                 (cache.created_at === previous.created_at && cache.id > previous.id)) {
        obsolete.push(previous);
        generations.set(family, cache);
      } else {
        obsolete.push(cache);
      }
    }
    const external = /^setup-bazel-cache\/linux-[^/]+\/external\/[^/]+\/content-([0-9a-f]{16})$/.exec(cache.key);
    if (cleanExternal && external && !identityHashes.has(external[1]) &&
        Date.parse(cache.last_accessed_at) < inactiveBefore) {
      obsolete.push(cache);
    }
  }
  return obsolete;
}

function run() {
  const repository = process.env.GH_REPO;
  if (!repository) throw new Error('GH_REPO is required');
  const args = process.argv.slice(2);
  if (args.length > 1 || (args.length === 1 && args[0] !== '--dry-run')) {
    throw new Error('Usage: node cache_cleanup.mjs [--dry-run]');
  }
  const files = execFileSync('git', ['ls-files', '-z'], { encoding: 'utf8' })
    .split('\0').filter(Boolean);
  const modules = files.filter((file) => path.basename(file) === 'MODULE.bazel');
  const hashes = new Set(modules.map((module) => externalIdentityHash(path.dirname(module))));
  const pages = JSON.parse(execFileSync('gh', [
    'api', `repos/${repository}/actions/caches`, '--method', 'GET',
    '-f', 'ref=refs/heads/main', '-f', 'per_page=100', '--paginate', '--slurp',
  ], { encoding: 'utf8' }));
  if (!Array.isArray(pages) || pages.some((page) => !Array.isArray(page.actions_caches))) {
    throw new Error('Invalid GitHub cache inventory');
  }
  const cleanExternal = process.env.CLEAN_EXTERNAL === 'true';
  if (!cleanExternal) console.log('Retaining external payloads because external pruning is disabled.');
  for (const cache of obsoleteCaches(pages.flatMap((page) => page.actions_caches), hashes, cleanExternal)) {
    console.log(`${args[0] === '--dry-run' ? 'Would delete' : 'Deleting'} ${cache.id} ${cache.key}`);
    if (args[0] !== '--dry-run') {
      execFileSync('gh', ['cache', 'delete', String(cache.id), '--repo', repository], { stdio: 'inherit' });
    }
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) run();
