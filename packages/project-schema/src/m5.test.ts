import { it, expect } from 'vitest';
import {
  createProject,
  sequenceOf,
  makeTextClip,
  defaultTextStyle,
  validateProject,
  parseProject,
  serializeProject,
  rational,
  parseCaptions,
  serializeCaptions,
} from './index';
import { createProject as createLegacy } from './legacy-model';
const date = '2026-10-11T00:00:00.000Z';
it('validates v1 before migration and preserves identifiers, revisions and exact media content', () => {
  const old = createLegacy('old', 'seq', date);
  old.revision = 9;
  const current = parseProject(JSON.stringify(old));
  expect(current.schemaVersion).toBe(3);
  expect(current.revision).toBe(9);
  const { captionStyles, transitions, ...seq } = sequenceOf(current);
  expect(captionStyles).toEqual([]);
  expect(transitions).toEqual([]);
  expect(seq).toEqual(old.sequences[0]);
  expect(parseProject(serializeProject(current))).toEqual(current);
  expect(() => validateProject({ ...old, extra: 'unknown' })).toThrow('unknown');
  expect(() => validateProject({ ...old, schemaVersion: 99 })).toThrow();
});
it('static text contains no fabricated media reference/source time and validates its font/style', () => {
  const p = createProject('p', 's', date),
    s = sequenceOf(p),
    style = defaultTextStyle();
  s.tracks = [
    {
      id: 't',
      name: 'Titles',
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: ['title'],
    },
  ];
  s.trackOrder = ['t'];
  s.clips = [makeTextClip('title', 't', 0, 90, 'Café\nHello', style)];
  expect(validateProject(p)).toBe(p);
  expect(() =>
    validateProject({ ...p, sequences: [{ ...s, clips: [{ ...s.clips[0], assetId: 'fake' }] }] }),
  ).toThrow('no media');
  expect(() =>
    validateProject({ ...p, sequences: [{ ...s, clips: [{ ...s.clips[0], text: 'bad\u0000' }] }] }),
  ).toThrow('controls');
  expect(() =>
    validateProject({
      ...p,
      sequences: [
        { ...s, clips: [{ ...s.clips[0], style: { ...style, fontHash: '0'.repeat(64) } }] },
      ],
    }),
  ).toThrow('font');
});
it('caption parsing uses exact floor/ceil and rejects markup, settings, overlap and partial imports', () => {
  const result = parseCaptions(
    '1\n00:00:00,015 --> 00:00:01,015\nCafé\n\n2\n00:00:01,100 --> 00:00:02,000\nNext\n',
    'srt',
    rational(30),
  );
  expect(result).toEqual({
    quantized: 1,
    cues: [
      { startFrame: 0, durationFrames: 31, text: 'Café' },
      { startFrame: 33, durationFrames: 27, text: 'Next' },
    ],
  });
  for (const text of [
    '1\n00:00:00,000 --> 00:00:01,000\n<b>Hi</b>',
    '1\n00:00:00,000 --> 00:00:00,000\nHi',
    '1\n00:00:00,000 --> 00:00:01,001\nHi\n\n2\n00:00:01,015 --> 00:00:02,000\nBye',
  ])
    expect(() => parseCaptions(text, 'srt', rational(30))).toThrow();
  expect(() =>
    parseCaptions('WEBVTT\n\n00:00.000 --> 00:01.000 align:start\nHi', 'vtt', rational(30)),
  ).toThrow('settings');
  expect(() => parseCaptions('WEBVTT\n\nSTYLE\n::cue {color:red}', 'vtt', rational(30))).toThrow();
});
it('plain VTT/SRT roundtrips Unicode and millisecond normalization at rational FPS', () => {
  const cues = [{ startFrame: 30, durationFrames: 60, text: 'Café\nSecond line' }],
    fps = rational(30000, 1001);
  for (const format of ['srt', 'vtt'] as const) {
    const text = serializeCaptions(cues, format, fps);
    const read = parseCaptions(text, format, fps);
    expect(read.cues).toEqual(cues);
  }
  expect(() =>
    serializeCaptions(
      [
        { startFrame: 0, durationFrames: 30, text: 'a' },
        { startFrame: 1, durationFrames: 1, text: 'b' },
      ],
      'srt',
      rational(30),
    ),
  ).toThrow('overlaps');
  expect(() => parseCaptions('x'.repeat(1024 ** 2 + 1), 'srt', fps)).toThrow('1 MiB');
});

it('caption interchange preserves text spaces and bounds hostile timestamps and output bytes', () => {
  const text = '1\n00:00:00,000 --> 00:00:01,000\n  Owned café  \n';
  expect(parseCaptions(text, 'srt', rational(30)).cues[0]!.text).toBe('  Owned café  ');
  expect(() =>
    parseCaptions(`1\n${'9'.repeat(10000)}:00:00,000 --> 00:00:01,000\nHi`, 'srt', rational(30)),
  ).toThrow('timestamp');
  const cues = Array.from({ length: 500 }, (_, i) => ({
    startFrame: i * 30,
    durationFrames: 30,
    text: 'é'.repeat(2000),
  }));
  expect(() => serializeCaptions(cues, 'srt', rational(30))).toThrow('1 MiB');
});
