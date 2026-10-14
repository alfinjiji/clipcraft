# M6 Ubuntu hardware-GPU qualification — Intel UHD 630 throughput failure

Later owner-approved direction: [adaptive software preview/full-quality export](MILESTONE_6_ADAPTIVE_ARCHITECTURE.md). Its [cloud study](MILESTONE_6_ADAPTIVE_STATUS.md) passes native but fails mandatory Docker changing-media capacity, so full M6 remains stopped. NVIDIA inspection below is optional for this earlier hardware investigation and is not a prerequisite for the accepted software path.

**Full M6 implementation remains stopped at the mandatory initial feasibility gate.** The owner ran the unchanged prototype at commit `578ee5cb137e343cc78471e077d003af917f9fd6` and supplied the requested archive. All four profiles complete with `FAIL_INITIAL_GATE` and exit 1, solely for throughput. The active hardware renderer is Intel UHD Graphics 630. An NVIDIA GeForce GTX 1050 3 GB Max-Q is enumerated by PCI, but was not the renderer exercised in this run.

The next step is read-only NVIDIA driver/offload diagnosis, then qualification of the **same approved WebGL2 renderer** on that GPU if supported. Preserve the Intel result as a failed profile. This is an execution-environment selection, not approval for a different backend, reduced quality, relaxed threshold or full implementation. No automatic merge or M7.

## Provenance and review

- Uploaded archive SHA-256: `242c2817698d6a1c96c34d4a33ad099a29c3f636a0824ef2c810a80b29cc5c0b`.
- [Unchanged uploaded results JSON](MILESTONE_6_WEBGL_UBUNTU_INTEL.json), SHA-256: `af856c7dc16bd5208142af3a3d9bbc83fecbf4ed6c234844d2d6c23d67bd03de`.
- Archive includes `results.json`, `run.log`, `exit-code.txt` and `system.txt`. Original attachment is preserved; review copies remain outside Git. No attached instructions were executed.
- Recorded report start: 13 October 2026, 08:45:25 IST (`2026-10-13T03:15:25.718Z`). Ubuntu 24.04.5 LTS, Linux 6.8.0-142-generic, Intel Core i5-9300H, eight logical CPUs, 7.59 GiB reported RAM; no cgroup CPU quota reported.
- Installed headed Chrome **154.0.8037.97**, Node **24.13.1**, npm **11.8.0**. FFmpeg version, power/thermal state, GPU clock/utilization, competing workloads, swap and desktop visibility were not recorded.
- Browser CDP renderer: **ANGLE (Intel, Mesa Intel(R) UHD Graphics 630 (CFL GT2), OpenGL 4.6 (Core Profile) Mesa 25.2.8-0ubuntu0.24.04.2)**. All probe and main worker contexts also identify Intel UHD 630. Hardware graphics features are enabled; this is not SwiftShader. Video encoding is reported as software; the timed throughput loop excludes the encoder.
- PCI also identifies NVIDIA GP107M/GTX 1050 3 GB Max-Q. PCI presence does not establish which NVIDIA kernel driver is loaded, successful offload or qualified effects performance.

Review recomputed aggregate FPS, median/P95 latency and worker-ping P95 from all raw samples; checked the twenty-sample/seven-mode/four-profile counts, all references, ledger limits, deterministic digests, export metadata/results and owned-resource counters. The values are consistent with the report and screenshot. This is review of an owner-executed study, not a rerun on this cloud executor. Actual encoded files were intentionally excluded from the archive, so the recorded FFmpeg checks were reviewed rather than decoded again here.

## Measured capacity

Five warmups followed by twenty measured serial frames per mode, seven modes and four profiles: **560 measured frames**. Original pixels remain frozen at two decoded source positions; no changing-media decode/audio/concurrent export is included. Keep >28.5 sustained FPS as the necessary capacity threshold for the 30 FPS/<5% drop target; service rates are not observed playback-drop counts.

| Profile | Color FPS | Max-blur video FPS | Blurred pair FPS | All-layer blur FPS | Pair median / P95 |
| --- | --- | --- | --- | --- | --- |
| 1280×720 | 14.66 | 11.02 | 8.39 | 5.40 | 96.3 / 206.0 ms |
| 720×1280 | 24.94 | 13.05 | 10.61 | 5.01 | 82.9 / 145.7 ms |
| 1920×1080 | 8.59 | 6.34 | 4.84 | 2.21 | 181.2 / 272.3 ms |
| 1080×1920 | 9.17 | 6.63 | 4.77 | 2.40 | 189.5 / 322.1 ms |

Even the canonical neutral GPU diagnostic sustains only 21.71–25.63 FPS at 720p and 10.48–11.59 FPS at 1080p. This is the lab's serial GPU composition cost; existing no-effect editor projects keep the unchanged Canvas rendering path.

At landscape 1080p, blurred-pair median command submission is **12.0 ms**, while submission plus completed-fence observation is **180.3 ms**, and total presentation/RPC is **181.2 ms**. The interval after command submission dominates. This includes GPU/driver execution and fence polling/scheduling rather than an isolated GPU timer measurement. Raster/upload/shader/driver costs cannot be attributed individually from these samples. Larger queues cannot repair this measured service-rate deficit. The all-layer diagnostic recomputes static effects; caching may improve that case but does not remove the separately measured video-pair deficit.

## Passed initial checks and limitations

Each profile reports actual worker WebGL2, OffscreenCanvas, `EXT_color_buffer_float`, shader/FBO checks and maximum texture size 16384. Twenty small-grid CPU/analytical references, Canvas alpha upload and three canonical-grid references pass with maximum channel difference **1/255**. Bitmap transfer is byte-exact; repeated output digests match.

Four actual nine-frame VP9 video-only exports at 30 FPS/0.3 seconds have the requested dimensions and validated metadata/encoder counts. Independent FFmpeg checks at frames 0/4/8 report maximum mean RGB-channel difference **1.88288/255**, below unchanged <=8. No audio or full effect-bearing editing/timeline parity qualification is claimed.

Nominal scratch is **40.15 MiB at 720p /89.23 MiB at 1080p**; owned inputs are **17.69/39.66 MiB**, below 96/128 MiB. Worker ping P95 is **14.6–20.1 ms**, below 50 ms; heartbeat excess P95 is about 0.4 ms. These are diagnostics, not measured editor interaction or A/V offsets. Sampled aggregate Chrome RSS peaks at **1452.72 MiB** across 534 samples, including CPU reference/readback/encoder instrumentation and shared-page double counting. Driver/VRAM/private/native attribution and production memory/leak qualification remain unproven.

Each profile closes **177/177 output bitmaps**, **6/6 source clones**, **4/4 textures**, **3/3 framebuffers**, **5/5 programs**, **6/6 shaders** and **189/189 fences**. Probe objects also balance; decoder/static caches/font faces return to zero. Deliberate context loss rejects rendering and disposes resources. This is four tracked teardown checks, not ten complete editing/playback/export/cancel/switch cycles.

## Next authorized qualification step

On the owner desktop, collect:

```sh
nvidia-smi
lspci -nnk -s 01:00.0
```

Determine the installed NVIDIA driver and normal supported PRIME/offload route before choosing per-process GPU selection. Do not blindly install/switch drivers, change the global GPU mode, bypass Chrome's GPU blocklist or force an unqualified graphics backend. If a supported offload route exists, run the unchanged study once as a separately recorded NVIDIA profile; confirm the actual browser **and worker** renderer report NVIDIA before attributing results to it. Keep the Intel report, source recipes, canonical sizes, radius, sample cohort and every correctness/resource/timing threshold.

If NVIDIA also fails, preserve the measurements and propose a separately reviewable profiling/optimization plan before changes. Candidates within the existing shared renderer include finer raster/upload/shader/fence timing, bounded static-result caching and avoiding redundant neutral passes, each subject to independent pixel parity and the honest allocation ledger. No such optimization or new architecture is implemented here. Full M6 features, original changing-media/audio/export/lifecycle qualification and merge readiness remain blocked.
