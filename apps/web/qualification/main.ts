import { generateFixture } from './fixture';
import { canEncodeAudio, canEncodeVideo } from 'mediabunny';
import type { DecodeResponse } from './protocol';
import './style.css';
import './preview-api';
import './m6-export-reference';

const root = document.getElementById('qualification');
if (!root) throw new Error('Missing qualification root.');
root.innerHTML = `<main><a href="/">← Back to editor</a><p class="eyebrow">ISOLATED ENGINEERING EXERCISE</p><h1>Browser media qualification</h1><p>This page tests real container parsing, WebCodecs decoding, worker composition, and resource release. It never imports into your editor project.</p><p>Use a local MP4/WebM, ≤10 MiB, ≤10 seconds, ≤1920×1080. Nothing is uploaded.</p><label class="file-label">Choose qualification video<input id="fixture-file" type="file" accept="video/mp4,video/webm,.mp4,.webm" /></label><div class="actions"><button id="generate" type="button">Generate VP8 test fixture</button><button id="avc" type="button">Try H.264 test fixture</button><button id="cancel" type="button" disabled>Cancel qualification</button><button id="clear" type="button">Clear frame</button></div><p id="status" role="status">Ready. Choose or generate a fixture.</p><canvas id="frame" width="160" height="90" aria-label="Decoded qualification frame"></canvas><dl id="metadata"></dl><pre id="report" aria-label="Qualification report"></pre></main>`;
function element<T extends HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(`Missing ${id}.`);
  return el as T;
}
const status = element('status');
const report = element('report');
const metadata = element('metadata');
const canvas = element<HTMLCanvasElement>('frame');
const cancel = element<HTMLButtonElement>('cancel');
const generate = element<HTMLButtonElement>('generate');
const avc = element<HTMLButtonElement>('avc');
const file = element<HTMLInputElement>('fixture-file');
const clear = element<HTMLButtonElement>('clear');
let active: Worker | null = null;
let timeout: ReturnType<typeof setTimeout> | undefined;
let generation = 0;
let generatedUrl: string | null = null;
function resetFrame() {
  canvas.getContext('2d')?.clearRect(0, 0, canvas.width, canvas.height);
  metadata.replaceChildren();
  report.textContent = '';
}
function stop() {
  active?.terminate();
  active = null;
  clearTimeout(timeout);
  cancel.disabled = true;
}
function busy(value: boolean) {
  generate.disabled = value;
  avc.disabled = value;
  file.disabled = value;
  clear.disabled = value;
}
function qualify(blob: File) {
  stop();
  resetFrame();
  busy(true);
  const token = ++generation;
  status.textContent = 'Reading metadata and decoding a real frame…';
  cancel.disabled = false;
  const worker = new Worker(new URL('./decode.worker.ts', import.meta.url), { type: 'module' });
  active = worker;
  function fail(message: string) {
    if (token !== generation) return;
    status.textContent = message;
    stop();
    busy(false);
  }
  timeout = setTimeout(
    () => fail('Qualification timed out after 15 seconds; worker terminated.'),
    15_000,
  );
  worker.onerror = () =>
    fail('The media worker failed. It has been terminated; try a supported fixture.');
  worker.onmessage = (event: MessageEvent<DecodeResponse>) => {
    const result = event.data;
    if (token !== generation) {
      if (result.ok) result.bitmap.close();
      return;
    }
    if (!result.ok) {
      fail(result.error);
      return;
    }
    try {
      canvas.width = result.report.width;
      canvas.height = result.report.height;
      const ctx = canvas.getContext('2d');
      if (!ctx) throw new Error('No display canvas context.');
      ctx.drawImage(result.bitmap, 0, 0);
      result.bitmap.close();
      stop();
      report.textContent = JSON.stringify(
        {
          ...result.report,
          bitmapClosed: true,
          workerTerminated: true,
          userAgent: navigator.userAgent,
        },
        null,
        2,
      );
      for (const [label, value] of Object.entries(result.report)) {
        const dt = document.createElement('dt');
        dt.textContent = label;
        const dd = document.createElement('dd');
        dd.textContent = String(value);
        metadata.append(dt, dd);
      }
      status.textContent =
        'Frame decoded and displayed. Sample, input, bitmap, and worker resources released.';
    } catch (error) {
      status.textContent = error instanceof Error ? error.message : 'Display failed.';
    } finally {
      result.bitmap.close();
      stop();
      busy(false);
    }
  };
  worker.postMessage({ file: blob });
}
file.addEventListener('change', () => {
  const chosen = file.files?.[0];
  file.value = ''; // selecting the same file again must allow retry after cancellation/failure
  if (chosen) qualify(chosen);
});
cancel.addEventListener('click', () => {
  ++generation;
  stop();
  busy(false);
  status.textContent = 'Qualification cancelled. Worker terminated; results discarded.';
});
clear.addEventListener('click', () => {
  ++generation;
  stop();
  busy(false);
  resetFrame();
  if (generatedUrl) URL.revokeObjectURL(generatedUrl);
  generatedUrl = null;
  document.querySelector('.fixture-download')?.remove();
  status.textContent = 'Frame cleared. No active media resources.';
});
async function create(codec: 'vp8' | 'avc') {
  const token = ++generation;
  busy(true);
  status.textContent = `Encoding a real one-second ${codec} fixture…`;
  try {
    const blob = await generateFixture(codec);
    if (token !== generation) {
      busy(false);
      return;
    }
    if (generatedUrl) URL.revokeObjectURL(generatedUrl);
    generatedUrl = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = generatedUrl;
    link.download = `clipcraft-${codec}-fixture.${codec === 'vp8' ? 'webm' : 'mp4'}`;
    link.textContent = 'Download generated fixture';
    document.querySelector('.fixture-download')?.remove();
    link.className = 'fixture-download';
    root?.querySelector('main')?.append(link);
    qualify(new File([blob], link.download, { type: blob.type }));
  } catch (error) {
    status.textContent = error instanceof Error ? error.message : 'Fixture generation failed.';
    busy(false);
  }
}
generate.addEventListener('click', () => {
  void create('vp8');
});
avc.addEventListener('click', () => {
  void create('avc');
});
window.addEventListener('pagehide', () => {
  ++generation;
  stop();
  if (generatedUrl) URL.revokeObjectURL(generatedUrl);
});
// Probe exact tiny fixture profiles independently; positive results are not output guarantees.
void Promise.all([
  canEncodeVideo('avc', { width: 160, height: 90, frameRate: 10, bitrate: 200_000 }),
  canEncodeAudio('aac', { sampleRate: 48_000, numberOfChannels: 2, bitrate: 128_000 }),
  canEncodeAudio('opus', { sampleRate: 48_000, numberOfChannels: 2, bitrate: 128_000 }),
])
  .then(([h264, aac, opus]) => {
    const p = document.createElement('p');
    p.id = 'encoder-probes';
    p.textContent = `Tiny-profile encoder probes: H.264=${h264}, AAC=${aac}, Opus=${opus}. Audio encoding is not exercised here.`;
    root.querySelector('main')?.append(p);
  })
  .catch(() => {
    /* codec errors do not prevent manual decode qualification */
  });
import './export-reference';
