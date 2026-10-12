import { rational, mul, frameTime, compare } from './time';
import type { Rational } from './time';
import { validateText } from './validation';
export interface CaptionCue {
  startFrame: number;
  durationFrames: number;
  text: string;
}
function timestamp(value: string, vtt: boolean): Rational {
  const match = (
    vtt
      ? /^(?:(\d{2,6}):)?([0-5]\d):([0-5]\d)\.(\d{3})$/
      : /^(\d{2,6}):([0-5]\d):([0-5]\d),(\d{3})$/
  ).exec(value);
  if (!match) throw new Error(`Invalid caption timestamp: ${value}`);
  return rational(
    (BigInt(match[1] ?? '0') * 3600n + BigInt(match[2]!) * 60n + BigInt(match[3]!)) * 1000n +
      BigInt(match[4]!),
    1000,
  );
}
export function parseCaptions(text: string, format: 'srt' | 'vtt', fps: Rational) {
  if (new TextEncoder().encode(text).length > 1024 ** 2)
    throw new Error('Caption file exceeds 1 MiB.');
  let normalized = text.replace(/^\uFEFF/u, '').replace(/\r\n/g, '\n');
  if (normalized.includes('\r')) throw new Error('Use LF or CRLF caption line endings.');
  if (format === 'vtt') {
    if (!normalized.startsWith('WEBVTT\n\n'))
      throw new Error('Plain WebVTT must start with WEBVTT and a blank line.');
    normalized = normalized.slice(8);
  }
  const blocks = normalized.replace(/^\n+|\n+$/gu, '').split(/\n{2,}/u);
  if (!normalized.trim() || blocks.length > 500) throw new Error('Choose 1–500 caption cues.');
  const cues: CaptionCue[] = [];
  let quantized = 0;
  for (const [index, block] of blocks.entries()) {
    const lines = block.split('\n');
    if (!lines[0]?.includes('-->')) {
      const identifier = lines.shift();
      if (format === 'srt' && !/^\d+$/.test(identifier ?? ''))
        throw new Error(`Cue ${index + 1}: invalid SRT index.`);
      if (format === 'vtt' && /^(STYLE|REGION|NOTE)(\s|$)/u.test(identifier ?? ''))
        throw new Error(`Cue ${index + 1}: WebVTT blocks/settings are unsupported.`);
    }
    const timing = /^(\S+) --> (\S+)$/u.exec(lines.shift() ?? '');
    if (!timing) throw new Error(`Cue ${index + 1}: unsupported timing/settings.`);
    const start = timestamp(timing[1]!, format === 'vtt'),
      end = timestamp(timing[2]!, format === 'vtt');
    if (compare(start, end) >= 0 || compare(end, rational(86400)) > 0)
      throw new Error(`Cue ${index + 1}: invalid interval.`);
    const a = mul(start, fps),
      b = mul(end, fps);
    const startFrame = Number(BigInt(a.num) / BigInt(a.den));
    const endFrame = Number((BigInt(b.num) + BigInt(b.den) - 1n) / BigInt(b.den));
    if (BigInt(a.num) % BigInt(a.den) !== 0n || BigInt(b.num) % BigInt(b.den) !== 0n) quantized++;
    const value = lines.join('\n');
    validateText(value);
    if (/<\/?[a-z][^>]*>|--> /iu.test(value))
      throw new Error(`Cue ${index + 1}: rich subtitle markup is unsupported.`);
    if (cues.length && cues.at(-1)!.startFrame + cues.at(-1)!.durationFrames > startFrame)
      throw new Error(`Cue ${index + 1}: overlap after frame quantization; adjust timing.`);
    cues.push({ startFrame, durationFrames: endFrame - startFrame, text: value });
  }
  return { cues, quantized };
}
function roundedMilliseconds(frame: number, fps: Rational): bigint {
  const time = mul(frameTime(frame, fps), rational(1000));
  return (BigInt(time.num) * 2n + BigInt(time.den)) / (2n * BigInt(time.den));
}
function display(ms: bigint, format: 'srt' | 'vtt') {
  const pad = (n: bigint, length: number) => String(n).padStart(length, '0');
  return `${pad(ms / 3600000n, 2)}:${pad((ms / 60000n) % 60n, 2)}:${pad((ms / 1000n) % 60n, 2)}${format === 'srt' ? ',' : '.'}${pad(ms % 1000n, 3)}`;
}
export function serializeCaptions(
  cues: CaptionCue[],
  format: 'srt' | 'vtt',
  fps: Rational,
): string {
  if (!cues.length || cues.length > 500) throw new Error('Export needs 1–500 caption cues.');
  let previous = 0n;
  const blocks = cues
    .slice()
    .sort((a, b) => a.startFrame - b.startFrame)
    .map((cue, index) => {
      validateText(cue.text);
      if (
        !Number.isSafeInteger(cue.startFrame) ||
        cue.startFrame < 0 ||
        !Number.isSafeInteger(cue.durationFrames) ||
        cue.durationFrames < 1
      )
        throw new Error('Invalid caption frame interval.');
      const start = roundedMilliseconds(cue.startFrame, fps),
        end = roundedMilliseconds(cue.startFrame + cue.durationFrames, fps);
      if (end <= start || start < previous)
        throw new Error('Millisecond rounding collapses/overlaps captions; adjust timing.');
      if (cue.text.includes('\n\n') || /<\/?[a-z][^>]*>/iu.test(cue.text))
        throw new Error(
          'Plain caption export cannot represent blank paragraphs or markup; edit the cue.',
        );
      previous = end;
      return `${index + 1}\n${display(start, format)} --> ${display(end, format)}\n${cue.text}`;
    });
  const result = (format === 'vtt' ? 'WEBVTT\n\n' : '') + blocks.join('\n\n') + '\n';
  if (new TextEncoder().encode(result).length > 1024 ** 2)
    throw new Error('Caption sidecar exceeds 1 MiB; reduce cue text or split the document.');
  return result;
}
