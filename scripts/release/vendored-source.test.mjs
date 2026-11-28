import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, renameSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { vendoredSourceEvidence } from './vendored-source.mjs';

function fixture(run) {
  const root = mkdtempSync(join(tmpdir(), 'groot-vendor-source-'));
  const vendor = join(root, 'vendor');
  mkdirSync(vendor);
  writeFileSync(join(vendor, 'LICENSE'), 'Synthetic MIT license fixture\n');
  writeFileSync(join(vendor, 'source.rs'), 'pub fn synthetic() {}\n');
  try {
    run({ root, vendor });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test('vendored evidence binds actual source bytes, filenames, and retained license text', () =>
  fixture(({ root, vendor }) => {
    const first = vendoredSourceEvidence(vendor, root);
    assert.equal(first.fileCount, 2);
    assert.equal(first.path, 'vendor');
    assert.equal(first.format, 'path-size-sha256-json-v1');
    assert.match(first.licenseText, /Synthetic MIT license fixture/);
    assert.deepEqual(vendoredSourceEvidence(vendor, root), first);
    writeFileSync(join(vendor, 'source.rs'), 'pub fn synthetic() { panic!("fixture"); }\n');
    assert.notEqual(vendoredSourceEvidence(vendor, root).sha256, first.sha256);
    writeFileSync(join(vendor, 'source.rs'), 'pub fn synthetic() {}\n');
    renameSync(join(vendor, 'source.rs'), join(vendor, 'renamed.rs'));
    assert.notEqual(vendoredSourceEvidence(vendor, root).sha256, first.sha256);
  }));

test('checkout location and creation order do not change identical vendored evidence', () =>
  fixture(({ root, vendor }) =>
    fixture(({ root: secondRoot, vendor: secondVendor }) => {
      rmSync(join(secondVendor, 'LICENSE'));
      writeFileSync(join(secondVendor, 'LICENSE'), 'Synthetic MIT license fixture\n');
      assert.deepEqual(
        vendoredSourceEvidence(vendor, root),
        vendoredSourceEvidence(secondVendor, secondRoot)
      );
    })
  ));

test('source symlinks and external path dependencies fail closed', () =>
  fixture(({ root, vendor }) => {
    symlinkSync(join(vendor, 'source.rs'), join(vendor, 'alias.rs'));
    assert.throws(() => vendoredSourceEvidence(vendor, root), /symlinks/);
    assert.throws(() => vendoredSourceEvidence(root, vendor), /inside the repository/);
  }));

test('missing, empty and oversized license evidence cannot become an SBOM component', () =>
  fixture(({ root, vendor }) => {
    for (const text of ['', 'x'.repeat(128 * 1024 + 1)]) {
      writeFileSync(join(vendor, 'LICENSE'), text);
      assert.throws(() => vendoredSourceEvidence(vendor, root), /empty or oversized/);
    }
    rmSync(join(vendor, 'LICENSE'));
    assert.throws(() => vendoredSourceEvidence(vendor, root), /license evidence/);
  }));
