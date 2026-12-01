// @ts-check
/**
 * 驗證 Display P3 匯出管線真實輸出測試：
 * 1. 透過 Vite Dev Server 載入真實的 ExportService / WebglLutRenderer / renderGeometryToCanvas
 * 2. 以 Headless Chrome / Edge 執行 sRGB 與 DisplayP3 匯出（含無裁切與有裁切/縮放兩種路徑）
 * 3. 將匯出結果透過 POST /__p3_report 回傳給 Node，解析實際產出的 PNG / JPEG 二進位檔案，
 *    檢查是否嵌入 Display P3 ICC Profile / cICP
 *
 * 執行：node ./tests/test-display-p3-export.mjs
 */

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import zlib from 'node:zlib';
import { createServer } from 'vite';

const BROWSER_CANDIDATES = [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
];

function findBrowser() {
  for (const p of BROWSER_CANDIDATES) {
    if (fs.existsSync(p)) return p;
  }
  return null;
}

/**
 * 解析 ICC Profile 二進位資料（讀取 rXYZ 紅色原色與文字描述）
 */
function parseIccProfile(icc) {
  const tagCount = icc.readUInt32BE(128);
  let rX = null;
  let rY = null;
  let rZ = null;
  for (let i = 0; i < tagCount; i++) {
    const off = 132 + i * 12;
    if (off + 12 > icc.length) break;
    const sig = icc.subarray(off, off + 4).toString('ascii');
    const tagOff = icc.readUInt32BE(off + 4);
    const tagLen = icc.readUInt32BE(off + 8);
    if (sig === 'rXYZ' && tagOff + 20 <= icc.length && tagLen >= 20) {
      rX = icc.readInt32BE(tagOff + 8) / 65536;
      rY = icc.readInt32BE(tagOff + 12) / 65536;
      rZ = icc.readInt32BE(tagOff + 16) / 65536;
    }
  }
  // Display P3 D50-adapted rXYZ.X ≈ 0.5151; sRGB rXYZ.X ≈ 0.4360
  const isDisplayP3Gamut = rX !== null && rX > 0.49 && rX < 0.54;
  const isSrgbGamut = rX !== null && rX > 0.41 && rX < 0.46;
  return {
    bytes: icc.length,
    rX: rX !== null ? Number(rX.toFixed(4)) : null,
    rY: rY !== null ? Number(rY.toFixed(4)) : null,
    rZ: rZ !== null ? Number(rZ.toFixed(4)) : null,
    isDisplayP3Gamut,
    isSrgbGamut,
  };
}

/**
 * 解析 PNG chunks（檢查 iCCP / sRGB / cICP）
 */
function inspectPngChunks(buf) {
  const sig = buf.subarray(0, 8);
  const expected = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  if (!sig.equals(expected)) {
    throw new Error('Not a valid PNG file');
  }
  const chunks = [];
  let offset = 8;
  while (offset + 8 <= buf.length) {
    const length = buf.readUInt32BE(offset);
    const type = buf.subarray(offset + 4, offset + 8).toString('ascii');
    const data = buf.subarray(offset + 8, offset + 8 + length);
    chunks.push({ type, length, data });
    offset += 12 + length;
    if (type === 'IEND') break;
  }
  const iccp = chunks.find((c) => c.type === 'iCCP');
  let iccpName = null;
  let iccInfo = null;
  if (iccp) {
    const nullIdx = iccp.data.indexOf(0);
    iccpName = iccp.data.subarray(0, nullIdx).toString('latin1');
    const compressed = iccp.data.subarray(nullIdx + 2); // skip 0x00 + compressionMethod(0x00)
    try {
      const rawIcc = zlib.inflateSync(compressed);
      iccInfo = parseIccProfile(rawIcc);
    } catch {}
  }
  const cicp = chunks.find((c) => c.type === 'cICP');
  const srgb = chunks.find((c) => c.type === 'sRGB');
  return {
    types: chunks.map((c) => c.type),
    iccpName,
    iccInfo,
    cicp: cicp ? Array.from(cicp.data) : null,
    hasSrgbChunk: Boolean(srgb),
  };
}

/**
 * 解析 JPEG APP2 ICC_PROFILE 區段
 */
function inspectJpegIcc(buf) {
  if (buf[0] !== 0xff || buf[1] !== 0xd8) {
    throw new Error('Not a valid JPEG file');
  }
  const iccParts = [];
  let offset = 2;
  while (offset + 4 <= buf.length) {
    if (buf[offset] !== 0xff) break;
    const marker = buf[offset + 1];
    if (marker === 0xda || marker === 0xd9) break; // SOS or EOI
    const segLen = buf.readUInt16BE(offset + 2);
    if (marker === 0xe2) {
      const header = buf.subarray(offset + 4, offset + 16).toString('ascii');
      if (header === 'ICC_PROFILE\0') {
        iccParts.push(buf.subarray(offset + 18, offset + 2 + segLen));
      }
    }
    offset += 2 + segLen;
  }
  if (iccParts.length === 0) return { hasIcc: false, iccInfo: null };
  const icc = Buffer.concat(iccParts);
  return {
    hasIcc: true,
    iccInfo: parseIccProfile(icc),
  };
}

async function run() {
  const browserPath = findBrowser();
  if (!browserPath) {
    console.error('❌ 找不到 Chrome 或 Edge，無法執行瀏覽器測試');
    process.exit(1);
  }
  console.log(`🌐 使用瀏覽器: ${browserPath}`);

  const testHtml = `<!doctype html>
<html>
<head><meta charset="utf-8"><title>Display P3 Export Test</title></head>
<body>
<script type="module">
  import { ExportService } from '/src/lib/services/exportService.ts';

  function makeTestImageDataUrl() {
    const c = document.createElement('canvas');
    c.width = 64;
    c.height = 64;
    let ctx = null;
    try { ctx = c.getContext('2d', { colorSpace: 'display-p3' }); } catch {}
    if (!ctx) ctx = c.getContext('2d');
    ctx.fillStyle = 'color(display-p3 1 0 0)';
    ctx.fillRect(0, 0, 32, 64);
    ctx.fillStyle = 'rgb(0, 128, 255)';
    ctx.fillRect(32, 0, 32, 64);
    return c.toDataURL('image/png');
  }

  async function blobToBase64(blob) {
    const buf = await blob.arrayBuffer();
    const bytes = new Uint8Array(buf);
    let bin = '';
    for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    return btoa(bin);
  }

  (async () => {
    try {
      const thumb = makeTestImageDataUrl();
      const glProbeCanvas = document.createElement('canvas');
      const gl = glProbeCanvas.getContext('webgl2');
      const supportsGlColorSpace = Boolean(gl && 'drawingBufferColorSpace' in gl);

      const cases = [
        { name: 'png_srgb_direct', format: 'png', quality: 1.0, colorSpace: 'sRGB', crop: undefined, maxLongEdge: null },
        { name: 'png_p3_direct', format: 'png', quality: 1.0, colorSpace: 'DisplayP3', crop: undefined, maxLongEdge: null },
        { name: 'png_p3_cropped', format: 'png', quality: 1.0, colorSpace: 'DisplayP3', crop: { x: 0.1, y: 0.1, width: 0.8, height: 0.8, rotation: 0 }, maxLongEdge: 48 },
        { name: 'jpeg_srgb_direct', format: 'jpeg', quality: 1.0, colorSpace: 'sRGB', crop: undefined, maxLongEdge: null },
        { name: 'jpeg_p3_direct', format: 'jpeg', quality: 1.0, colorSpace: 'DisplayP3', crop: undefined, maxLongEdge: null },
        { name: 'jpeg_p3_cropped', format: 'jpeg', quality: 1.0, colorSpace: 'DisplayP3', crop: { x: 0.1, y: 0.1, width: 0.8, height: 0.8, rotation: 0 }, maxLongEdge: 48 },
      ];

      const results = {};
      for (const tc of cases) {
        const blob = await ExportService.renderPhotoToBlob({
          photo: {
            id: tc.name,
            filename: tc.name + '.' + (tc.format === 'png' ? 'png' : 'jpg'),
            thumbnail: thumb,
            appliedProfile: 'Profile_00_StandardNatural',
            crop: tc.crop,
          },
          format: tc.format,
          quality: tc.quality,
          maxLongEdge: tc.maxLongEdge,
          colorSpace: tc.colorSpace,
        });
        results[tc.name] = blob ? await blobToBase64(blob) : null;
      }

      await fetch('/__p3_report', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ supportsGlColorSpace, results }),
      });
    } catch (err) {
      await fetch('/__p3_report', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ error: String(err) }),
      });
    }
  })();
</script>
</body>
</html>`;

  let resolveReport;
  const reportPromise = new Promise((resolve) => {
    resolveReport = resolve;
  });

  const vite = await createServer({
    server: { port: 0, host: '127.0.0.1' },
    logLevel: 'silent',
    plugins: [
      {
        name: 'p3-test-page',
        configureServer(server) {
          server.middlewares.use('/__p3_test.html', (_req, res) => {
            res.setHeader('Content-Type', 'text/html; charset=utf-8');
            res.end(testHtml);
          });
          server.middlewares.use('/__p3_report', (req, res) => {
            const chunks = [];
            req.on('data', (c) => chunks.push(c));
            req.on('end', () => {
              res.statusCode = 200;
              res.end('ok');
              resolveReport(JSON.parse(Buffer.concat(chunks).toString('utf8')));
            });
          });
        },
      },
    ],
  });
  await vite.listen();
  const address = vite.httpServer?.address();
  const port = typeof address === 'object' && address ? address.port : 5173;
  const testUrl = `http://127.0.0.1:${port}/__p3_test.html`;

  const userDataDir = fs.mkdtempSync('p3-chrome-');
  const chrome = spawn(
    browserPath,
    [
      '--headless=new',
      '--disable-gpu-sandbox',
      `--user-data-dir=${userDataDir}`,
      '--no-first-run',
      '--no-default-browser-check',
      testUrl,
    ],
    { stdio: 'ignore' },
  );

  try {
    const report = await Promise.race([
      reportPromise,
      new Promise((_, reject) =>
        setTimeout(() => reject(new Error('等待瀏覽器回報逾時 (20s)')), 20000),
      ),
    ]);

    if (report.error) {
      throw new Error(`Browser script error: ${report.error}`);
    }

    const { supportsGlColorSpace, results } = report;
    console.log(`\n🔎 WebGL2 drawingBufferColorSpace 支援: ${supportsGlColorSpace}`);

    let failed = 0;
    for (const [name, b64] of Object.entries(results)) {
      if (!b64) {
        console.error(`❌ ${name}: 匯出回傳 null`);
        failed++;
        continue;
      }
      const buf = Buffer.from(b64, 'base64');
      if (name.startsWith('png_')) {
        const info = inspectPngChunks(buf);
        const isP3 = name.includes('_p3_');
        const hasP3 =
          Boolean(info.iccInfo?.isDisplayP3Gamut) ||
          (info.cicp && info.cicp[0] === 12);
        const ok = isP3 ? hasP3 : !hasP3;
        const rXStr = info.iccInfo ? `rX=${info.iccInfo.rX}` : 'no-icc';
        console.log(
          `${ok ? '✅' : '❌'} ${name} (${buf.length} bytes) | chunks=${info.types.join(',')} | ${rXStr} | isP3=${hasP3}`,
        );
        if (!ok) failed++;
      } else {
        const info = inspectJpegIcc(buf);
        const isP3 = name.includes('_p3_');
        const hasP3 = Boolean(info.iccInfo?.isDisplayP3Gamut);
        const ok = isP3 ? hasP3 : !hasP3;
        const rXStr = info.iccInfo ? `rX=${info.iccInfo.rX}` : 'no-icc';
        console.log(
          `${ok ? '✅' : '❌'} ${name} (${buf.length} bytes) | hasIcc=${info.hasIcc} | ${rXStr} | isP3=${hasP3}`,
        );
        if (!ok) failed++;
      }
    }

    if (failed > 0) {
      console.error(`\n❌ 共 ${failed} 項測試未通過`);
      process.exitCode = 1;
    } else {
      console.log('\n🎉 全部 Display P3 / sRGB 匯出驗證通過！');
    }
  } finally {
    chrome.kill();
    await vite.close();
    try {
      fs.rmSync(userDataDir, { recursive: true, force: true });
    } catch {}
  }
}

run().catch((err) => {
  console.error('❌ 測試執行失敗:', err);
  process.exit(1);
});
