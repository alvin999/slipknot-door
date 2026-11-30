import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const buildDir = path.resolve('build');
const indexPath = path.join(buildDir, 'index.html');
const headersPath = path.join(buildDir, '_headers');

if (!fs.existsSync(indexPath) || !fs.existsSync(headersPath)) {
  console.error('[csp-hash] Missing build/index.html or build/_headers');
  process.exit(1);
}

const html = fs.readFileSync(indexPath, 'utf8');
const inlineScriptRegex = /<script(?![^>]*\bsrc\b)[^>]*>([\s\S]*?)<\/script>/gi;
const hashes = [];

for (const match of html.matchAll(inlineScriptRegex)) {
  const code = match[1];
  if (code && code.trim().length > 0) {
    const hash = crypto.createHash('sha256').update(code, 'utf8').digest('base64');
    hashes.push(`'sha256-${hash}'`);
  }
}

if (hashes.length === 0) {
  console.error('[csp-hash] No inline <script> found in build/index.html');
  process.exit(1);
}

const headers = fs.readFileSync(headersPath, 'utf8');
const target = "script-src 'self' 'unsafe-inline'";
if (!headers.includes(target)) {
  console.error(`[csp-hash] Expected "${target}" in build/_headers`);
  process.exit(1);
}

const replacement = `script-src 'self' ${hashes.join(' ')}`;
const updatedHeaders = headers.replace(target, replacement);
fs.writeFileSync(headersPath, updatedHeaders, 'utf8');
console.log(`[csp-hash] Replaced 'unsafe-inline' with ${hashes.join(' ')} in build/_headers`);
